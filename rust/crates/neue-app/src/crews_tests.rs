//! The panel, the tools and the crews as the window holds them together, over a model of the test's own on this machine: a
//! message that starts an agent, a swarm the person starts, and what a crew asks of them.
#![allow(clippy::disallowed_types)] // The server is the test's own.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::chat::AiSession;
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskState};
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_review::{KEPT, UNDONE};
use neue_core::ai::crew::run_profile::{CLOCK, FREE_HAND};
use neue_core::json::{self, Element};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::ai::crews::Engine;
use neue_pages::ai::{AiState, hands};
use neue_pages::desk::Input;
use neue_profile::{DataRoot, Scratch};
use neue_store::secrets::Secrets;

use super::Runs;
use crate::talk;

/// What a model says: words, or calls of tools in one round, each with its input.
pub enum Says {
    Words(&'static str),
    Calls(&'static str, &'static str),
    Both([(&'static str, &'static str); 2]),
}

/// A call as a server streams it, the `at`th of its round.
fn called(at: usize, long: usize, (name, input): (&str, &str)) -> String {
    let input = json::to_text(&Element::string(input));
    format!(r#"{{"index":{at},"id":"c{at}-{long}","function":{{"name":"{name}","arguments":{input}}}}}"#)
}

type Mind = Arc<dyn Fn(&str) -> Says + Send + Sync>;

/// A model of the test's own: each request's body is thought over by `mind`, at once with the others.
fn model(mind: Mind) -> (String, Arc<Mutex<Vec<String>>>) {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}/v1", door.local_addr().expect("its address"));
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let heard = asked.clone();
    thread::spawn(move || {
        for who in door.incoming() {
            let (Ok(mut who), mind, heard) = (who, mind.clone(), heard.clone()) else { return };
            thread::spawn(move || {
                let (mut said, mut chunk) = (Vec::new(), [0; 4096]);
                let body = loop {
                    let text = String::from_utf8_lossy(&said).into_owned();
                    let low = text.to_ascii_lowercase();
                    let long = low.split("content-length: ").nth(1).and_then(|l| l.split("\r\n").next()?.parse().ok());
                    if let Some(end) = low.find("\r\n\r\n")
                        && said.len() >= end + 4 + long.unwrap_or(0usize)
                    {
                        break text[end + 4..].to_string();
                    }
                    match who.read(&mut chunk) {
                        Ok(n) if n > 0 => said.extend_from_slice(&chunk[..n]),
                        _ => return,
                    }
                };
                let delta = match mind(&body) {
                    Says::Words(words) => format!(r#"{{"content":"{words}"}}"#),
                    Says::Calls(name, input) => {
                        format!(r#"{{"tool_calls":[{}]}}"#, called(0, body.len(), (name, input)))
                    }
                    Says::Both([one, two]) => {
                        let (one, two) = (called(0, body.len(), one), called(1, body.len(), two));
                        format!(r#"{{"tool_calls":[{one},{two}]}}"#)
                    }
                };
                heard.lock().expect("held").push(body);
                let ends = r#"{"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":10,"completion_tokens":5}}"#;
                let said = format!("data: {{\"choices\":[{{\"delta\":{delta}}}]}}\n\ndata: {ends}\n\ndata: [DONE]\n\n");
                let answer = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
                let _ = who.write_all(format!("{answer}{said}").as_bytes());
            });
        }
    });
    (at, asked)
}

/// The window, with nothing shown: what it is told is done on its ticks.
pub struct Room {
    pub host: Host,
    runs: Arc<Runs>,
    pub root: DataRoot,
    _folder: Scratch,
}

impl Room {
    pub fn new(mind: impl Fn(&str) -> Says + Send + Sync + 'static) -> (Self, Arc<Mutex<Vec<String>>>) {
        let (at, asked) = model(Arc::new(mind));
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        host.set_window(1400, 900, 1.0);
        let connection: AiConnection = kotlinx::constant(&format!(
            r#"{{"id":"c","provider":"custom","label":"Paper Lamp","model":"lamp","baseUrl":"{at}"}}"#
        ));
        host.app.update_settings(|s| {
            s.ai.enabled = true;
            s.ai.panel_open = true;
            s.ai.fact_check = false;
            s.ai.active = Some("c".into());
            s.ai.connections = vec![connection];
        });
        let runs = talk::answers(&mut host.app, root.clone(), Secrets::new(root.clone(), None));
        (Room { host, runs, root, _folder: folder }, asked)
    }

    /// Ticks until `has` says what it waited for.
    pub fn until<T>(&mut self, what: &str, mut has: impl FnMut(&mut Self) -> Option<T>) -> T {
        let over = Instant::now() + Duration::from_secs(30);
        while Instant::now() < over {
            self.host.dispatch(Input::Tick);
            if let Some(found) = has(self) {
                return found;
            }
            thread::sleep(Duration::from_millis(3));
        }
        panic!("never: {what}; it said {:?}", self.talk().map(|s| s.turns));
    }

    pub fn talk(&self) -> Option<AiSession> {
        self.host.app.held::<AiState>()?.session().cloned()
    }

    pub fn says(&mut self, words: &str) {
        hands::say(&mut self.host.app, words);
        self.host.dispatch(Input::Tick);
    }

    /// Until the answer landed.
    pub fn answered(&mut self) -> AiSession {
        self.until("an answer", |room| {
            let ai = room.host.app.held::<AiState>()?;
            let last = ai.session()?.turns.last()?;
            (!ai.running() && !last.text().is_empty()).then(|| ai.session().cloned())?
        })
    }

    fn crew(&self, of: &str) -> CrewSnapshot {
        self.runs.crews().settle();
        self.runs.crews().shown(of).expect("a crew")
    }
}

/// A message whose answer starts an agent: the agent's own call is answered by the window in its name, its report comes back
/// to the conversation, and both are the window's to show.
#[test]
fn a_conversation_starts_an_agent_and_answers_with_its_report() {
    let (mut room, asked) = Room::new(|body| {
        if body.contains("You are a helper") {
            let looked = body.contains("\"role\":\"tool\"");
            return if looked { Says::Words("There are three.") } else { Says::Calls("get_deck", "{}") };
        }
        match body.matches("\"role\":\"tool\"").count() {
            0 => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"The job is lanterns"}"#),
            1 => Says::Calls("agent_wait", r#"{"seconds":20}"#),
            _ => Says::Words("The scout found three."),
        }
    });
    room.says("How many lanterns?");
    let talk = room.answered();
    assert_eq!(talk.turns.last().expect("a turn").text(), "The scout found three.", "{:?}", asked.lock());
    let crew = room.crew(&talk.id);
    assert_eq!(crew.tasks.len(), 1);
    assert_eq!((crew.tasks[0].state, crew.tasks[0].report.as_str()), (TaskState::Done, "There are three."));
    let bodies = asked.lock().expect("held").clone();
    let agent = bodies.iter().find(|b| b.contains("There are") || b.contains("get_deck")).expect("the agent's");
    assert!(!agent.is_empty());
}

fn form(brief: &str) -> Fields {
    Fields {
        brief: brief.into(),
        preset: FREE_HAND.into(),
        kind: CLOCK.into(),
        minutes: "30".into(),
        dollars: String::new(),
        deck: None,
        deck_web: None,
        write_effects: "ask".into(),
        effects_cards: String::new(),
        inside_only: false,
    }
}

/// A swarm the person starts: a conversation of its own under its profile, its brief told as theirs, what its root wrote kept
/// for the review, and each write kept or taken back by them alone.
#[test]
fn a_swarm_begins_under_its_profile_and_its_writes_wait_for_the_person() {
    let (mut room, _) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
        1 => Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"Paper burns."}"#),
        _ => Says::Words("Written."),
    });
    let runs = room.runs.clone();
    let start = thread::spawn(move || runs.start(&form("Learn the lanterns")));
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    assert!(talk.turns[0].text().starts_with("Learn the lanterns\n\n(A swarm run the person started, under '"));
    assert!(runs_profile(&room, &talk.id), "its crew stands under a profile");
    let writes = room.until("two writes", |room| {
        let writes = room.runs.writes(&talk.id);
        (writes.len() == 2).then_some(writes)
    });
    assert!(writes.iter().all(|w| w.pending() && w.task == "root"), "{writes:?}");
    room.runs.undo(&talk.id, 2).expect("taken back");
    room.runs.keep(&talk.id, 1).expect("kept");
    let states: Vec<String> = room.runs.writes(&talk.id).into_iter().map(|w| w.state).collect();
    assert_eq!(states, [KEPT, UNDONE]);
    let notes = String::from_utf8(room.root.read("ai/MEMORY.md").expect("kept")).expect("text");
    assert!(notes.contains("Lanterns hang in threes.") && !notes.contains("Paper burns."), "{notes}");
    assert_eq!(room.runs.undo(&talk.id, 2).err().as_deref(), Some("That write is decided already."));
}

fn runs_profile(room: &Room, id: &str) -> bool {
    room.runs.crews().profile_of(id).is_some()
}

/// A swarm is not begun over an answer under way, and its brief is not lost: why is said.
#[test]
fn a_swarm_waits_for_no_answer_under_way() {
    let (mut room, _) = Room::new(|body| {
        if body.contains("slowly") {
            thread::sleep(Duration::from_millis(1500));
        }
        Says::Words("So.")
    });
    room.says("Answer slowly");
    room.until("an answer under way", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    let first = room.talk().expect("a conversation").id;
    let runs = room.runs.clone();
    let start = thread::spawn(move || runs.start(&form("Learn the lanterns")));
    room.until("a refusal", |_| start.is_finished().then_some(()));
    assert_eq!(start.join().expect("ended"), Err("Wait for the answer under way.".to_string()));
    assert_eq!(room.answered().id, first, "and the panel stays where it was");
}
