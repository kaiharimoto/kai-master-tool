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
use neue_core::ai::swarm::campaign::RouteStep;
use neue_core::ai::swarm::swarm_paths;
use neue_core::json::{self, Element};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::ai::crews::{self, Engine};
use neue_pages::ai::setup::secret_name;
use neue_pages::ai::{AiState, hands};
use neue_pages::desk::{Button, Input};
use neue_profile::{DataRoot, Scratch};
use neue_store::secrets::Secrets;

use super::Runs;
use crate::talk;

/// The connection's key, planted: it is in none of what is kept, said or told of the rest.
const KEY: &str = "sk-planted-7f3a91c2";

/// What a model says: words, or a call of a tool with its input.
enum Says {
    Words(&'static str),
    Calls(&'static str, &'static str),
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
                        let input = json::to_text(&Element::string(input));
                        format!(
                            r#"{{"tool_calls":[{{"index":0,"id":"c{}","function":{{"name":"{name}","arguments":{input}}}}}]}}"#,
                            body.len()
                        )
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
struct Room {
    host: Host,
    runs: Arc<Runs>,
    root: DataRoot,
    _folder: Scratch,
}

impl Room {
    fn new(mind: impl Fn(&str) -> Says + Send + Sync + 'static) -> (Self, Arc<Mutex<Vec<String>>>) {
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
        let secrets = Secrets::new(root.clone(), None);
        secrets.put(&secret_name("c"), KEY).expect("kept");
        let runs = talk::answers(&mut host.app, root.clone(), secrets);
        (Room { host, runs, root, _folder: folder }, asked)
    }

    /// Ticks until `has` says what it waited for.
    fn until<T>(&mut self, what: &str, mut has: impl FnMut(&mut Self) -> Option<T>) -> T {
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

    fn talk(&self) -> Option<AiSession> {
        self.host.app.held::<AiState>()?.session().cloned()
    }

    /// What is called `name` pressed, as the pointer presses it.
    fn press(&mut self, name: &str) {
        let r = self.until(name, |room| room.host.lay_out()?.placed.press_at(name));
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.host.dispatch(Input::Moved(x, y));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
    }

    fn says(&mut self, words: &str) {
        hands::say(&mut self.host.app, words);
        self.host.dispatch(Input::Tick);
    }

    /// Until the answer landed.
    fn answered(&mut self) -> AiSession {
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

/// A tool that asks a model of its own is behind the window: a video with no key to watch it by asks for one, under the answer.
#[test]
fn a_video_nobody_has_a_key_for_leaves_a_box_for_one_under_the_answer() {
    let (mut room, asked) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls("watch_video", r#"{"url":"https://youtu.be/abcdefghijk"}"#),
        _ => Says::Words("It needs a key first."),
    });
    assert!(room.host.app.models.is_some(), "Shootout asks there too");
    room.says("Watch this for me.");
    room.answered();
    let last = asked.lock().expect("held").last().cloned().expect("asked");
    assert!(last.contains("Watching a video needs a Gemini API key"), "{last}");
    room.press("ai:video:key");
    room.press("ai:video:later");
    room.host.dispatch(Input::Tick);
    let laid = room.host.lay_out().expect("a page");
    assert!(laid.placed.press_at("ai:video:key").is_none());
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

/// A schedule Ai asks for stands in the panel until the person says yes, on its whole card; it runs here then, and is paused
/// and deleted by them.
#[test]
fn a_schedule_is_the_persons_yes_and_nobody_elses() {
    let (mut room, asked) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls(
            "schedule_run",
            r#"{"brief":"Count the lanterns","preset":"look-only","minutes":20,"every":"daily"}"#,
        ),
        _ => Says::Words("It is set."),
    });
    room.says("Count them every day");
    room.until("the question", |room| room.host.lay_out()?.placed.press_at("ai:yes"));
    assert!(room.runs.schedules().is_empty(), "nothing is kept before the yes");
    room.press("ai:yes");
    room.answered();
    let all = room.runs.schedules();
    assert_eq!(all.len(), 1, "{:?}", asked.lock());
    assert!(all[0].here && all[0].runs && all[0].schedule.brief == "Count the lanterns", "{all:?}");
    let id = all[0].schedule.id.clone();
    room.runs.pause(&id, true).expect("paused");
    assert!(room.runs.schedules()[0].schedule.paused);
    room.runs.delete(&id).expect("deleted");
    assert!(room.runs.schedules().is_empty());
}

/// The person's No is an answer: nothing is kept, and Ai is told.
#[test]
fn a_schedule_said_no_to_is_not_kept() {
    let (mut room, asked) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls("schedule_run", r#"{"brief":"Count the lanterns","every":"daily"}"#),
        _ => Says::Words("As you like."),
    });
    room.says("Count them every day");
    room.press("ai:no");
    room.answered();
    assert!(room.runs.schedules().is_empty(), "{:?}", asked.lock());
}

/// Stop ends the answer and the agent it waited for, though its model has not answered.
#[test]
fn stop_reaches_an_agent_at_work() {
    let (mut room, _) = Room::new(|body| {
        if body.contains("You are a helper") {
            thread::sleep(Duration::from_secs(8));
            return Says::Words("Too late.");
        }
        match body.matches("\"role\":\"tool\"").count() {
            0 => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"The job is lanterns"}"#),
            1 => Says::Calls("agent_wait", r#"{"seconds":60}"#),
            _ => Says::Words("Never."),
        }
    });
    room.says("How many lanterns?");
    let id = room.until("an agent at work", |room| {
        let id = room.talk()?.id;
        room.runs.shown(&id).is_some_and(|crew| crew.active().count() == 1).then_some(id)
    });
    let waits = [format!("swarm {id}: 1 task at work")];
    assert_eq!(crews::at_work(&room.host.app), waits, "the app is not to be started again now");
    let begun = Instant::now();
    room.press("ai:crew:stop");
    room.until("it stopped", |room| (room.crew(&id).active().count() == 0).then_some(()));
    hands::stops(&mut room.host.app);
    room.until("the answer ended", |room| (!room.host.app.held::<AiState>()?.running()).then_some(()));
    assert!(begun.elapsed() < Duration::from_secs(7), "it waited for the model: {:?}", begun.elapsed());
    assert_eq!(room.crew(&id).tasks[0].state, TaskState::Cancelled);
    assert!(crews::at_work(&room.host.app).is_empty());
}

/// What Settings does to a campaign, given its id.
type Does = fn(&dyn crews::Campaigns, &str) -> Result<(), String>;

/// A campaign as Settings runs it: begun on a deck, paused, gone on with and stopped, each written in its log.
#[test]
fn a_campaign_lives_as_the_person_says() {
    let (mut room, _) = Room::new(|_| Says::Words("I found nothing."));
    room.host.app.update_settings(|s| s.ai.heavy_swarm = true);
    room.host.dispatch(Input::Tick);
    let swarm = crews::swarm(&room.host.app).expect("it runs here");
    let steps = || vec![RouteStep::new("c", "")];
    let (to, from) = std::sync::mpsc::channel();
    let own = swarm.clone();
    thread::spawn(move || {
        let _ = to.send(own.start("deck-1", "Lanterns", steps(), steps()));
    });
    room.until("it began", |_| from.try_recv().ok()).expect("begun");
    let kept = room.root.clone();
    let logs = move || -> Vec<(String, String)> {
        let ids = kept.list(&format!("ai/{}", swarm_paths::ROOT)).unwrap_or_default();
        let read = |id: &String| kept.read(&format!("ai/{}", swarm_paths::log(id))).ok();
        ids.iter().filter_map(|id| Some((id.clone(), String::from_utf8(read(id)?).ok()?))).collect()
    };
    let id = logs().first().expect("a campaign").0.clone();
    let ways: [(Does, &str); 3] =
        [(|s, id| s.pause(id), "paused"), (|s, id| s.go_on(id), "resumed"), (|s, id| s.stop(id), "stopped")];
    for (does, kind) in ways {
        let (own, of) = (swarm.clone(), id.clone());
        let done = thread::spawn(move || does(&*own, &of));
        room.until(kind, |_| done.is_finished().then_some(()));
        done.join().expect("ended").expect("done");
        let said = logs().remove(0).1;
        assert!(said.contains(&format!("\"kind\":\"{kind}\"")), "{kind}: {said}");
    }
    room.until("nothing of it is at work", |_| (swarm.at_work() == 0).then_some(()));
}

/// The key is where keys are, and nowhere else: not in a request's words, an agent's log, a review, a trace or the settings.
#[test]
fn a_key_is_in_nothing_a_crew_leaves() {
    let (mut room, asked) = Room::new(|body| {
        if body.contains("You are a helper") {
            return Says::Words("There are three.");
        }
        match body.matches("\"role\":\"tool\"").count() {
            0 => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"The job is lanterns"}"#),
            1 => Says::Calls("agent_wait", r#"{"seconds":20}"#),
            2 => Says::Calls("get_settings", "{}"),
            3 => Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
            _ => Says::Words("Done."),
        }
    });
    room.says("How many lanterns?");
    room.answered();
    room.runs.crews().settle();
    room.host.closing();
    let said = asked.lock().expect("held").clone();
    assert!(said.len() >= 6 && said.iter().all(|body| !body.contains(KEY)), "{}", said.len());
    let mut folders = vec![std::path::PathBuf::from(room.root.describe())];
    let mut looked = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            looked += 1;
            let holds = String::from_utf8_lossy(&std::fs::read(&path).expect("read")).contains(KEY);
            let own = path.parent().is_some_and(|of| of.ends_with("secrets"));
            assert!(!holds || own, "{} holds the key", path.display());
        }
    }
    assert!(looked > 5, "{looked}");
}
