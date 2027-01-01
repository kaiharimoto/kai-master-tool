//! The panel, the tools and the crews as the window holds them together, over a model of the test's own on this machine: a
//! message that starts an agent, a swarm the person starts, and what a crew asks of them.
#![allow(clippy::disallowed_types)] // The server is the test's own.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::crews::asked::Ask;
use neue_ai::crews::reviews::Follows;
use neue_ai::remote::desk;
use neue_core::ai::chat::{AiSession, ChatTurn, SESSION_JSON, Usage};
use neue_core::ai::code::code_package::{self, CodePackage};
use neue_core::ai::code::code_tools;
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::crew_carry_on;
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskState};
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_review::{BOOK, CrewWrite, KEPT, UNDONE};
use neue_core::ai::crew::run_profile::{self, CLOCK, FREE_HAND, RunBudget, RunProfile};
use neue_core::ai::crew::schedules;
use neue_core::ai::evidence::ledger::{self, Status};
use neue_core::ai::held;
use neue_core::ai::playbook::playbook;
use neue_core::ai::providers::providers::{Os, Provider};
use neue_core::ai::report::night::report as night;
use neue_core::ai::swarm::campaign::RouteStep;
use neue_core::ai::swarm::keep::keep_journal::JournalOutcome;
use neue_core::ai::swarm::swarm_paths;
use neue_core::ai::wire::unreachable::NoList;
use neue_core::ai::{operator_words, tool_tiers};
use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::MatchSeat;
use neue_core::duel::search::ladder::bench;
use neue_core::json::{self, Element, Object};

use crate::quick::quick;
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_net::live::Stop;
use neue_operator::desk::CrewRuns;
use neue_pages::ai::crews::{self, Engine};
use neue_pages::ai::exams::Exams;
use neue_pages::ai::setup::{Ran, Ways, secret_name};
use neue_pages::ai::{AiState, hands};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::library;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::matches::{self, MatchChoice};
use neue_pages::study::halt::Halt;
use neue_pages::tools::Until;
use neue_pages::tools::crews::Waits;
use neue_profile::{DataRoot, Scratch};
use neue_store::decks::{self, StoredDeck};
use neue_store::secrets::Secrets;

use super::Runs;
use crate::desk_crews::AtDesk;
use crate::table_tests::cards;
use crate::talk;
use crate::whole_tests::door;

/// The connection's key, planted: it is in none of what is kept, said or told of the rest.
pub const KEY: &str = "sk-planted-7f3a91c2";

/// What a model says: words, or calls of tools in one round, each with its input.
pub enum Says {
    Words(&'static str),
    Calls(&'static str, &'static str),
    Both([(&'static str, &'static str); 2]),
    /// The request is refused, and the answer fails.
    Refused,
}

/// A call as a server streams it, the `at`th of its round.
fn called(at: usize, long: usize, (name, input): (&str, &str)) -> String {
    let input = json::to_text(&Element::string(input));
    format!(r#"{{"index":{at},"id":"c{at}-{long}","function":{{"name":"{name}","arguments":{input}}}}}"#)
}

/// A thread of the test's own.
pub fn begun<T: Send + 'static>(does: impl FnOnce() -> T + Send + 'static) -> thread::JoinHandle<T> {
    thread::Builder::new().name("a test's".into()).spawn(does).expect("a thread")
}

type Mind = Arc<dyn Fn(&str) -> Says + Send + Sync>;

/// A model of the test's own: each request's body is thought over by `mind`, at once with the others.
fn model(mind: Mind) -> (String, Arc<Mutex<Vec<String>>>) {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}/v1", door.local_addr().expect("its address"));
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let heard = asked.clone();
    begun(move || {
        for who in door.incoming() {
            let (Ok(mut who), mind, heard) = (who, mind.clone(), heard.clone()) else { return };
            begun(move || {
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
                    Says::Refused => {
                        let no = "HTTP/1.1 400 Bad Request\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
                        let _ = who.write_all(no.as_bytes());
                        return heard.lock().expect("held").push(body);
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
    pub runs: Arc<Runs>,
    pub root: DataRoot,
    _folder: Scratch,
}

impl Room {
    pub fn new(mind: impl Fn(&str) -> Says + Send + Sync + 'static) -> (Self, Arc<Mutex<Vec<String>>>) {
        Self::on(None, mind)
    }

    /// On a phone: its screen, and the system it is kept alive by.
    pub fn on(
        phone: Option<crate::HoldsAwake>,
        mind: impl Fn(&str) -> Says + Send + Sync + 'static,
    ) -> (Self, Arc<Mutex<Vec<String>>>) {
        let (at, asked) = model(Arc::new(mind));
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        if phone.is_some() {
            host.app.android = true;
            host.app.builder.form = Form::Phone { tall: true };
            host.set_window(1080, 2400, 2.625);
        } else {
            host.set_window(1400, 900, 1.0);
        }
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
        let place = match phone {
            Some(_) => crate::Place { ways: Arc::new(NoPrograms), awake: phone, login: None },
            None => crate::Place::desk(),
        };
        let runs = talk::answers(&mut host.app, root.clone(), secrets, &place);
        (Room { host, runs, root, _folder: folder }, asked)
    }

    /// The app ended by force as it stands, and another opened over what was on the disk at that moment. The first goes on where
    /// nobody sees it, over a folder that is no longer the person's.
    pub fn cut(&self) -> Self {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root().clone();
        for of in ["ai", "duel", "logs", "operator"] {
            for file in self.root.files(of).unwrap_or_default() {
                // One that was there a moment ago may be gone.
                let Ok(kept) = self.root.read(&file) else { continue };
                if let Some((at, _)) = file.rsplit_once('/') {
                    root.create_dir(at).expect("made");
                }
                root.write(&file, &kept).expect("kept");
            }
        }
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        host.set_window(1400, 900, 1.0);
        let settings = self.host.app.settings().clone();
        host.app.update_settings(|s| *s = settings);
        let secrets = Secrets::new(root.clone(), None);
        secrets.put(&secret_name("c"), KEY).expect("kept");
        let runs = talk::answers(&mut host.app, root.clone(), secrets, &crate::Place::desk());
        runs.launch(host.app.settings().ai.heavy_swarm);
        Self { host, runs, root, _folder: folder }
    }

    /// Ticks until `has` says what it waited for.
    pub fn until<T>(&mut self, what: &str, mut has: impl FnMut(&mut Self) -> Option<T>) -> T {
        let over = Instant::now() + Duration::from_mins(3);
        while Instant::now() < over {
            self.host.dispatch(Input::Tick);
            if let Some(found) = has(self) {
                return found;
            }
            thread::sleep(Duration::from_millis(3));
        }
        panic!("never: {what}; it said {:?}", self.talk().map(|s| s.turns));
    }

    /// So many ticks of the window.
    pub fn ticks(&mut self, n: usize) {
        for _ in 0..n {
            self.host.dispatch(Input::Tick);
        }
    }

    pub fn talk(&self) -> Option<AiSession> {
        self.host.app.held::<AiState>()?.session().cloned()
    }

    /// What is called `name` pressed, as the pointer presses it.
    pub fn press(&mut self, name: &str) {
        let r = self.until(name, |room| room.host.lay_out()?.placed.press_at(name));
        self.click(r);
    }

    /// A press in the middle of `r`.
    pub fn click(&mut self, r: [f32; 4]) {
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.host.dispatch(Input::Moved(x, y));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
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

/// A match between two of Ai's on the desk (B1462): each cue is a task of the match's own crew, which its Stop ends; no agent,
/// no profile, and nothing of it for another device.
#[test]
fn a_matchs_seats_are_seen_and_stopped_as_its_crews() {
    let (thinks, may) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)));
    let (began, answers) = (thinks.clone(), may.clone());
    let (mut room, _) = Room::new(move |_| {
        began.fetch_add(1, Ordering::SeqCst);
        let since = Instant::now();
        while !answers.load(Ordering::SeqCst) && since.elapsed() < Duration::from_mins(1) {
            thread::sleep(Duration::from_millis(2));
        }
        Says::Words("I pass.")
    });
    let app = &mut room.host.app;
    app.builder.renew_pool(CardIndex::build(cards()));
    crate::seats::sit(app, room.root.clone(), Secrets::new(room.root.clone(), None), true);
    let main: Vec<i32> = cards().iter().take(8).flat_map(|card| [card.id.0; 5]).collect();
    let seat = |name: &str| MatchSeat {
        name: name.into(),
        deck_name: name.into(),
        main: main.clone(),
        connection: "Paper Lamp".into(),
        model: "lamp".into(),
        ..MatchSeat::default()
    };
    let connection = app.settings().ai.connections[0].clone();
    let choice = MatchChoice {
        seats: [seat("Lamp"), seat("Tin")],
        connections: [connection.clone(), connection],
        seed: Some(21),
        rules: MatchRules { turn_cap: 4, pace_ms: 0, ..MatchRules::default() },
        series: None,
    };
    assert_eq!(matches::start(app, &choice), None);
    room.until("a seat asked", |_| (thinks.load(Ordering::SeqCst) == 1).then_some(()));
    let working = Engine::working(&*room.runs);
    let [(crew, 1)] = working.as_slice() else { panic!("one crew at work: {working:?}") };
    assert!(crew.starts_with(agent_role::MATCH_CREW), "{crew}");
    assert!(!runs_profile(&room, crew));
    Engine::stop(&*room.runs, crew);
    // The match is still there, and asks again.
    room.until("a seat asked once more", |_| (thinks.load(Ordering::SeqCst) == 2).then_some(()));
    may.store(true, Ordering::SeqCst);
    room.until("its end", |room| (!room.host.app.held::<Duels>()?.matches.running()).then_some(()));
    let tasks = room.crew(crew).tasks;
    assert!(tasks.len() > 2 && tasks.iter().all(|t| t.role == agent_role::SEAT), "{tasks:?}");
    assert_eq!(tasks[0].state, TaskState::Cancelled);
    assert!(tasks[1..].iter().all(|t| t.state == TaskState::Done), "{tasks:?}");
    let results = &room.host.app.held::<Duels>().expect("the table").records.results;
    assert_eq!(results.len(), 1, "a match all the same");
    let history = room.root.files("ai").expect("read").into_iter().filter(|file| file.contains("history"));
    assert_eq!(history.count(), 0, "and never history to sync");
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

/// A package of Ai's code taken back by a review: what it proved is marked so in the deck's ledger.
#[test]
fn a_package_taken_back_leaves_its_numbers_stale() {
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    let proven =
        r#"{"entry":"A lantern opens 33% of hands.","proofs":[{"tool":"code_run","input":"{}","code":"odds@1#abc"}]}"#;
    let path = format!("ai/{}", ledger::path("made-up"));
    room.root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
    let kept = ledger::write(&[kotlinx::constant(proven)]).expect("written");
    room.root.write(&path, kept.as_bytes()).expect("kept");
    let write = r#"{"n":1,"task":"t1","role":"worker","tool":"code_propose","resource":"brain:made-up","words":"","at":1,"path":"","kind":"file"}"#;
    room.runs.window().undone(&kotlinx::constant::<CrewWrite>(write));
    room.until("its numbers stale", |room| {
        let text = String::from_utf8(room.root.read(&path).ok()?).ok()?;
        (ledger::read(Some(&text))[0].status == Status::Stale).then_some(())
    });
}

pub fn form(brief: &str) -> Fields {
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
    let start = begun(move || runs.start(&form("Learn the lanterns")));
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    assert!(talk.turns[0].text().starts_with("Learn the lanterns\n\n(A swarm run the person started, under '"));
    assert!(runs_profile(&room, &talk.id), "its crew stands under a profile");
    let outside = |room: &Room| room.runs.crews().reviews().outside().unknown_of(&talk.id);
    assert!(outside(&room).is_empty(), "it was begun on this desk: {:?}", outside(&room));
    let minutes = desk::last_minutes(&*room.runs.files());
    assert_eq!(minutes.0, [(FREE_HAND.to_string(), 30)], "a phone is offered what they chose last");
    let writes = room.until("two writes", |room| {
        let writes = room.runs.writes(&talk.id);
        (writes.len() == 2).then_some(writes)
    });
    assert!(writes.iter().all(|w| w.pending() && w.task == "root" && w.role == "root"), "{writes:?}");
    room.runs.undo(&talk.id, 2).expect("taken back");
    room.runs.keep(&talk.id, 1).expect("kept");
    let states: Vec<String> = room.runs.writes(&talk.id).into_iter().map(|w| w.state).collect();
    assert_eq!(states, [KEPT, UNDONE]);
    let notes = String::from_utf8(room.root.read("ai/MEMORY.md").expect("kept")).expect("text");
    assert!(notes.contains("Lanterns hang in threes.") && !notes.contains("Paper burns."), "{notes}");
    assert_eq!(room.runs.undo(&talk.id, 2).err().as_deref(), Some("That write is decided already."));
}

/// The same begun by Claude at the desk for the person: its brief is Claude's words and never theirs, and it says who began it.
#[test]
fn a_swarm_claude_begins_is_said_to_be_claudes() {
    let (mut room, _) = Room::new(|_| Says::Words("Looked."));
    let desk = AtDesk(room.runs.clone());
    let profile = run_profile::preset(run_profile::LOOK_ONLY, tool_tiers::ASK, None, None);
    let start = begun(move || desk.start("Look at the lanterns", &profile, operator_words::BY));
    let talk = room.answered();
    assert_eq!(start.join().expect("ended").expect("begun"), talk.id);
    let (first, desk) = (&talk.turns[0], AtDesk(room.runs.clone()));
    assert!(first.text().contains("(A swarm run Claude started for the person (operator:claude), under 'look-only'"));
    assert!(first.by == operator_words::BY && first.person_words().is_empty());
    assert!(runs_profile(&room, &talk.id) && desk.has(&talk.id) && desk.working().is_empty());
    assert!(desk.answer("no such row", true).is_none());
    assert_eq!(desk.reverse(("no-such", 1), JournalOutcome::Kept, "", &|| None), "No entry 1.");
}

fn runs_profile(room: &Room, id: &str) -> bool {
    room.runs.crews().profile_of(id).is_some()
}

/// What the model of [`parts`] is sent last.
fn last_of(body: &str) -> &str {
    &body[body.rfind("\"role\":\"user\"").unwrap_or(0)..]
}

/// A swarm of two parts, its root answering what is sent last by `says`; one it says nothing to marks both done as it is cued.
/// It may only look, so it is over once both are marked done (B1399). The answer that writes the first part comes once the last of what
/// is handed back is set.
fn parts(says: impl Fn(&str) -> Option<Says> + Send + Sync + 'static) -> (Room, String, Arc<AtomicBool>) {
    let (first, waits) = door();
    let (mut room, _) = Room::new(move |body| {
        let last = last_of(body);
        let done = last.contains("\"role\":\"tool\"");
        says(last).unwrap_or(match (done, last.contains("Not done yet")) {
            (true, _) => Says::Words("Both are written."),
            (_, true) => Says::Calls("todo_write", r#"{"items":["[x] Part one","[x] Part two"]}"#),
            _ => {
                waits();
                Says::Words("I wrote part one.")
            }
        })
    });
    let profile = RunProfile {
        parts: vec!["Part one".into(), "Part two".into()],
        ..run_profile::preset(run_profile::LOOK_ONLY, "ask", None, None)
    };
    let runs = room.runs.clone();
    let start = begun(move || runs.starts("Write the two parts.", &profile, operator_words::BY));
    room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    let id = room.talk().expect("it").id;
    room.until("it is begun", |_| start.is_finished().then_some(()));
    assert_eq!(start.join().expect("ended").as_ref(), Ok(&id));
    (room, id, first)
}

fn said(room: &Room, words: &str) -> bool {
    room.talk().is_some_and(|t| t.turns.iter().any(|t| t.text() == words))
}

fn over(room: &Room, id: &str) -> bool {
    room.runs.crews().budgeted(id).is_none()
}

fn cues(room: &Room) -> usize {
    room.talk().map_or(0, |t| t.turns.iter().filter(|t| t.by == crew_carry_on::BY).count())
}

/// What was told of the nights, and the files it is in.
fn nights(room: &Room) -> Vec<String> {
    room.root.files("ai/nights").unwrap_or_default()
}

/// A swarm that ends has one report, made without anybody asking, and the window says that it is there and opens it; none is made while it
/// works, nor a second as the app is opened again.
#[test]
fn a_swarm_that_ends_has_a_report_to_read() {
    let (mut room, id, first) = parts(|_| None);
    first.store(true, Ordering::SeqCst);
    room.runs.launch(false);
    room.until("its parts are done", |room| {
        let done = over(room, &id);
        assert!(done || nights(room).is_empty(), "{:?}", nights(room));
        done.then_some(())
    });
    let made = room.until("its report", |room| Some(nights(room)).filter(|made| !made.is_empty()));
    room.press("ai:nights");
    room.until("the page", |room| room.host.lay_out()?.placed.press_at("nights:close"));
    // Once what is newest is read it is shown, and the person has seen it.
    room.until("it is seen", |room| room.root.read("ai/run/nights-seen.json").ok());
    // Away from the window, which is asked for the library.
    let runs = room.runs.clone();
    let reads = begun(move || runs.nights());
    room.until("it is read", |_| reads.is_finished().then_some(()));
    let read = reads.join().expect("ended").expect("read");
    let (.., report) = &read.reports[0];
    assert_eq!((read.reports.len(), read.unread, report.runs.len()), (1, 0, 1));
    let desk = AtDesk(room.runs.clone());
    let reads = begun(move || (desk.report(0), desk.report(1)));
    room.until("Claude read it", |_| reads.is_finished().then_some(()));
    let (first, none) = reads.join().expect("ended");
    assert!(first.expect("a page").contains("Nothing was changed, and nothing waits for you.") && none.is_err());
    assert_eq!((report.runs[0].from.of.as_str(), report.runs[0].how.as_str()), (id.as_str(), night::OVER));
    assert!(read.seen.expect("read").unseen(&[read.reports[0].0.clone()]).is_empty());
    room.until("some looks more", |room| {
        thread::sleep(Duration::from_millis(500));
        (nights(room) == made).then_some(())
    });
    let again = room.cut();
    thread::sleep(Duration::from_secs(1));
    assert_eq!(nights(&again), made);
}

/// A morning is six o'clock where the person is.
#[test]
fn a_morning_begins_at_six_here() {
    let hour = 3_600_000;
    let day = 24 * hour;
    let at = |now: i64, ahead: i64| super::morning(now, ahead);
    assert_eq!(at(5 * hour, 0), 6 * hour - day);
    assert_eq!(at(6 * hour, 0), 6 * hour);
    assert_eq!(at(day + 5 * hour, 0), 6 * hour);
    assert_eq!((at(5 * hour, hour), at(4 * hour, hour)), (5 * hour, 5 * hour - day));
    assert_eq!(at(9 * hour, -3 * hour), 9 * hour);
}

/// The person writes to a swarm's root as it stops short of its parts: the root answers them first, for less or for longer than
/// the supervisor waits, and the swarm goes on after that, its budget counted all the while, cued once (B1301).
#[test]
fn a_swarm_whose_root_is_written_to_as_it_stops_goes_on_after_the_answer() {
    for long in [200, 2_500] {
        let (mut room, id, first) = parts(move |last| {
            last.contains("How are the sails?").then(|| {
                thread::sleep(Duration::from_millis(long));
                Says::Words("They are up.")
            })
        });
        room.says("How are the sails?");
        first.store(true, Ordering::SeqCst);
        room.until("they are answered", |room| {
            assert!(!over(room, &id), "its run is over while its root answers");
            said(room, "They are up.").then_some(())
        });
        room.until("its parts are done", |room| (said(room, "Both are written.") && over(room, &id)).then_some(()));
        assert_eq!(cues(&room), 1);
    }
}

/// The same as the root has done its last part: the answer to the person is still the run's, and the run is over after it (B1302).
#[test]
fn a_swarm_that_is_done_answers_what_was_written_to_it_before_it_is_over() {
    let last_asked = Arc::new(AtomicBool::new(false));
    let asked = last_asked.clone();
    let answered = Arc::new(AtomicBool::new(false));
    let up = answered.clone();
    let (written, waits) = door();
    let (mut room, id, first) = parts(move |last| {
        if last.contains("How are the sails?") {
            thread::sleep(Duration::from_millis(2_500));
            up.store(true, Ordering::SeqCst);
            return Some(Says::Words("They are up."));
        }
        last.contains("\"role\":\"tool\"").then(|| {
            asked.store(true, Ordering::SeqCst);
            waits();
            Says::Words("Both are written.")
        })
    });
    first.store(true, Ordering::SeqCst);
    room.until("its last answer is asked for", |_| last_asked.load(Ordering::SeqCst).then_some(()));
    room.says("How are the sails?");
    written.store(true, Ordering::SeqCst);
    room.until("they are answered", |room| {
        // Looked at first: it is over before the window hears the answer.
        let run_over = over(room, &id);
        assert!(!run_over || answered.load(Ordering::SeqCst), "its run is over while its root answers");
        said(room, "They are up.").then_some(())
    });
    room.until("over", |room| over(room, &id).then_some(()));
    assert!(said(&room, "Both are written."));
    assert_eq!(cues(&room), 1);
}

/// A swarm is not begun over an answer under way, and its brief is not lost: why is said.
#[test]
fn a_swarm_waits_for_no_answer_under_way() {
    let (refused, waits) = door();
    let (mut room, _) = Room::new(move |body| {
        if body.contains("slowly") {
            waits();
        }
        Says::Words("So.")
    });
    room.says("Answer slowly");
    room.until("an answer under way", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    let first = room.talk().expect("a conversation").id;
    let runs = room.runs.clone();
    let start = begun(move || runs.start(&form("Learn the lanterns")));
    room.until("a refusal", |_| start.is_finished().then_some(()));
    assert_eq!(start.join().expect("ended"), Err("Wait for the answer under way.".to_string()));
    refused.store(true, Ordering::SeqCst);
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

/// A scheduled run's report lands in its conversation where the person has it open, beside what they said there, on the screen and
/// on the disk; and what they do there after does not write over it.
#[test]
fn a_scheduled_report_lands_in_the_conversation_that_is_open() {
    let held = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let waits = held.clone();
    let (mut room, _) = Room::new(move |body| {
        if body.contains("You are a helper") {
            while waits.load(std::sync::atomic::Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(5));
            }
            return Says::Words("There were three.");
        }
        if body.contains("Count them every day") && !body.contains("\"role\":\"tool\"") {
            return Says::Calls("schedule_run", r#"{"brief":"Count the lanterns","every":"daily"}"#);
        }
        Says::Words("Not yet.")
    });
    room.says("Count them every day");
    room.press("ai:yes");
    room.answered();
    let crews = room.runs.crews().clone();
    crews.tick_schedules(room.runs.schedules()[0].schedule.next_at());
    let run = crews.schedules().read()[0].last_conversation.clone();
    let talks = room.runs.window.talks.clone();
    // On the panel's own connection, so that what is said there is answered there.
    let on = Some(room.host.app.settings().ai.connections[0].id.clone());
    room.host.app.with(|ai: &mut AiState, _| ai.show(talks.stored(&run).map(|s| AiSession { connection: on, ..s })));
    room.says("Well?");
    let said = room.answered();
    assert_eq!((said.id.as_str(), said.turns.len()), (run.as_str(), 3), "{:?}", said.turns);
    held.store(false, std::sync::atomic::Ordering::SeqCst);
    let words = |s: &AiSession| s.turns.iter().map(neue_core::ai::chat::ChatTurn::text).collect::<Vec<_>>();
    let whole = room.until("the report", |room| room.talk().filter(|s| s.turns.len() == 4));
    assert_eq!(words(&whole)[1..], ["There were three.", "Well?", "Not yet."]);
    talks.settle();
    assert_eq!(talks.stored(&run).expect("kept").turns.len(), 4, "on the disk, though nothing is said after it");
    room.says("Thanks");
    room.until("answered again", |room| room.talk().filter(|s| s.turns.len() == 6));
    talks.settle();
    assert_eq!(words(&talks.stored(&run).expect("kept"))[1], "There were three.");
}

/// What the person says to a scheduled run's report is answered there, by who has read the report (B477): its words are an agent's, read
/// anywhere, so what Ai writes down after it waits for the person's Keep, also once the app was opened again. Before the report there is
/// nothing to go on with, and what they say begins a conversation of its own.
#[test]
fn a_scheduled_report_is_answered_in_its_own_conversation() {
    let held = Arc::new(std::sync::atomic::AtomicBool::new(true));
    let waits = held.clone();
    let (mut room, asked) = Room::new(move |body| {
        if body.contains("You are a helper") {
            while waits.load(std::sync::atomic::Ordering::SeqCst) {
                thread::sleep(Duration::from_millis(5));
            }
            return Says::Words("There were three.");
        }
        if body.contains("Count them every day") && !body.contains("\"role\":\"tool\"") {
            return Says::Calls("schedule_run", r#"{"brief":"Count the lanterns","every":"daily"}"#);
        }
        // Whatever was said last is answered by a write, and the write by a word.
        let last = &body[body.rfind("\"role\":\"").unwrap_or(0)..];
        if last.contains("Show the marks") {
            return Says::Calls("set_setting", r#"{"key":"limitMarks","value":true}"#);
        }
        match (last.contains("Write that down"), last.contains("And the bells")) {
            (true, _) => {
                Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"There are three lanterns."}"#)
            }
            (_, true) => Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"No bell rang all night."}"#),
            _ => Says::Words("Yes."),
        }
    });
    // Read whole: a small window has the beginning summed up.
    room.host.app.update_settings(|s| s.ai.connections[0].window = Some(200_000));
    room.says("Count them every day");
    room.press("ai:yes");
    room.answered();
    let crews = room.runs.crews().clone();
    crews.tick_schedules(room.runs.schedules()[0].schedule.next_at());
    let run = crews.schedules().read()[0].last_conversation.clone();
    let talks = room.runs.window.talks.clone();
    let shows = |room: &mut Room| room.host.app.with(|ai: &mut AiState, _| ai.show(talks.stored(&run)));
    shows(&mut room);
    room.says("Well?");
    let other = room.answered();
    assert!(other.id != run && other.turns.len() == 2, "nothing is there to answer yet: {:?}", other.turns);
    assert!(
        room.host.app.held::<AiState>().and_then(AiState::notice).is_some_and(|n| n.contains("has not reported yet"))
    );

    held.store(false, std::sync::atomic::Ordering::SeqCst);
    room.until("the report", |_| talks.stored(&run).filter(|s| s.turns.len() == 2));
    shows(&mut room);
    room.says("How many were there?");
    let on = room.answered();
    assert_eq!((on.id.as_str(), on.turns.len()), (run.as_str(), 4), "{:?}", on.turns);
    let bodies = asked.lock().expect("held").clone();
    let its = |body: &&String| body.contains("How many were there?") && body.contains("There were three.");
    let first = bodies.iter().find(its).expect("the report is given to whoever answers");
    assert!(first.contains("not words of yours"), "and said to be none of its own");
    room.says("Write that down");
    let on = room.answered();
    assert_eq!(on.id, run);
    let wrote = room.runs.crews().reviews().of(&run);
    assert!(wrote.len() == 1 && wrote[0].pending() && wrote[0].tainted(), "{wrote:?}");
    let bodies = asked.lock().expect("held").clone();
    let last = bodies.iter().rfind(|body| body.contains("Write that down")).expect("it was asked");
    assert_eq!(last.matches("not words of yours").count(), 1, "said once, as it was first gone on with");
    // And what can neither wait nor be taken back is not done at all.
    assert!(!room.host.app.settings().limit_marks);
    room.says("Show the marks");
    let on = room.answered();
    assert!(!room.host.app.settings().limit_marks, "changed after a report: {:?}", on.turns);
    let bodies = asked.lock().expect("held").clone();
    assert!(bodies.iter().any(|body| body.contains("can neither wait for the person's Keep nor be taken back")));
    // The app opened again: the run's profile is long over, and what was read there is not.
    talks.settle();
    let mut room = room.cut();
    room.host.app.with(|ai: &mut AiState, _| ai.show(talks.stored(&run)));
    room.says("And the bells");
    assert_eq!(room.answered().id, run);
    let wrote = room.runs.crews().reviews().of(&run);
    assert!(wrote.len() == 2 && wrote.iter().all(|w| w.pending() && w.tainted()), "{wrote:?}");
}

/// Carried on from on another device: what is on record of the report there came by no sync, and what is written waits all the same.
#[test]
fn a_scheduled_report_carried_from_a_synced_conversation_has_its_writes_wait() {
    let said = AtomicUsize::new(0);
    let (mut room, _) = Room::new(move |body| {
        let last = &body[body.rfind("\"role\":\"").unwrap_or(0)..];
        if last.contains("Write that down") {
            // Another word each time: what is known already is not written again.
            let texts = [
                r#"{"action":"add","scope":"agent","text":"There are three lanterns."}"#,
                r#"{"action":"add","scope":"agent","text":"No bell rang all night."}"#,
                r#"{"action":"add","scope":"agent","text":"The gate was painted green."}"#,
            ];
            return Says::Calls("memory", texts[said.fetch_add(1, Ordering::SeqCst)]);
        }
        Says::Words("Yes.")
    });
    let talks = room.runs.window.talks.clone();
    let on = Some(room.host.app.settings().ai.connections[0].id.clone());
    let user = |words: &str, by: &str| ChatTurn { by: by.to_string(), ..ChatTurn::user(words, None, 0, Vec::new()) };
    let run = AiSession { turns: vec![user("Count the lanterns", schedules::BY)], ..AiSession::new("run") };
    let plain = AiSession { turns: vec![user("Count the lanterns", "")], ..AiSession::new("plain") };
    // One that carries it from the one that does.
    let next = AiSession { carried_from: Some("run".into()), summary: "Three.".into(), ..AiSession::new("next") };
    room.root.create_dir("ai/sessions").expect("a folder");
    for one in [&run, &plain, &next] {
        let text = kotlinx::encode(one, &SESSION_JSON).expect("written");
        room.root.write(&format!("ai/sessions/{}.json", one.id), text.as_bytes()).expect("written");
    }
    for (from, waits) in [("plain", false), ("next", true), ("run", true)] {
        let id = format!("on-{from}");
        let it = AiSession {
            carried_from: Some(from.into()),
            summary: "Three.".into(),
            connection: on.clone(),
            ..AiSession::new(&id)
        };
        room.host.app.with(|ai: &mut AiState, _| ai.show(Some(it)));
        room.says("Write that down");
        assert_eq!(room.answered().id, id);
        let wrote = room.runs.crews().reviews().of(&id);
        assert_eq!(wrote.iter().filter(|w| w.pending() && w.tainted()).count(), usize::from(waits), "{id}: {wrote:?}");
    }
    talks.settle();
}

/// The same while Ai answers there: the run alone may change it then, and its end does not write over the report.
#[test]
fn a_scheduled_report_lands_under_an_answer() {
    let (told, answers) = (Arc::new(Stop::new()), Arc::new(Stop::new()));
    let (agent, panel) = (told.clone(), answers.clone());
    let (mut room, _) = Room::new(move |body| {
        let hold = |stop: &Stop| while !stop.wait(Duration::from_millis(5)) && !stop.stopped() {};
        if body.contains("You are a helper") {
            hold(&agent);
            return Says::Words("There were three.");
        }
        if body.contains("Count them every day") && !body.contains("\"role\":\"tool\"") {
            return Says::Calls("schedule_run", r#"{"brief":"Count the lanterns","every":"daily"}"#);
        }
        if body.contains("Well?") {
            hold(&panel);
        }
        Says::Words("Not yet.")
    });
    room.says("Count them every day");
    room.press("ai:yes");
    room.answered();
    let crews = room.runs.crews().clone();
    crews.tick_schedules(room.runs.schedules()[0].schedule.next_at());
    let run = crews.schedules().read()[0].last_conversation.clone();
    let talks = room.runs.window.talks.clone();
    let on = Some(room.host.app.settings().ai.connections[0].id.clone());
    room.host.app.with(|ai: &mut AiState, _| ai.show(talks.stored(&run).map(|s| AiSession { connection: on, ..s })));
    room.says("Well?");
    told.stop();
    room.until("the report", |room| room.talk().filter(|s| s.turns.len() == 3));
    assert!(room.host.app.held::<AiState>().is_some_and(AiState::running), "it answers still");
    answers.stop();
    let whole = room.until("the answer", |room| room.talk().filter(|s| s.turns.len() == 4));
    let words = |s: &AiSession| s.turns.iter().map(neue_core::ai::chat::ChatTurn::text).collect::<Vec<_>>();
    assert_eq!(words(&whole)[1..], ["There were three.", "Well?", "Not yet."]);
    talks.settle();
    assert_eq!(words(&talks.stored(&run).expect("kept"))[1], "There were three.");
}

/// Stop ends the answer and the agent it waited for, though its model has not answered.
#[test]
fn stop_reaches_an_agent_at_work() {
    let (_never, waits) = door();
    let (mut room, _) = Room::new(move |body| {
        if body.contains("You are a helper") {
            waits();
            return Says::Words("Too late.");
        }
        match body.matches("\"role\":\"tool\"").count() {
            0 => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"The job is lanterns"}"#),
            1 => Says::Calls("agent_wait", r#"{"seconds":60}"#),
            _ => {
                waits();
                Says::Words("Never.")
            }
        }
    });
    room.says("How many lanterns?");
    let id = room.until("an agent at work", |room| {
        let id = room.talk()?.id;
        room.runs.shown(&id).is_some_and(|crew| crew.active().count() == 1).then_some(id)
    });
    let waits = [format!("swarm {id}: 1 task at work")];
    assert_eq!(crews::at_work(&room.host.app), waits, "the app is not to be started again now");
    let pressed = Instant::now();
    room.until("what it stops", |room| {
        room.host.lay_out()?.placed.readings().iter().any(|r| r.value == "Stop Ai and the agents").then_some(())
    });
    // The one press ends both: the agents alone stopped, the answer would go on and start others.
    room.press("ai:crew:stop");
    room.until("it stopped", |room| (room.crew(&id).active().count() == 0).then_some(()));
    room.until("the answer ended", |room| (!room.host.app.held::<AiState>()?.running()).then_some(()));
    assert!(pressed.elapsed() < Duration::from_secs(7), "it waited for the model: {:?}", pressed.elapsed());
    assert_eq!(room.crew(&id).tasks[0].state, TaskState::Cancelled);
    assert!(crews::at_work(&room.host.app).is_empty());
}

/// Ai turned off, or its connection removed, while an agent works in a conversation nobody looks at: its model is asked nothing
/// more, and it says why (B1335).
#[test]
fn an_agent_in_another_conversation_is_asked_nothing_more_once_ai_is_off() {
    for (removed, why) in [(false, held::AI_OFF), (true, held::REMOVED)] {
        let rounds = Arc::new(AtomicUsize::new(0));
        let of = rounds.clone();
        let (mut room, _) = Room::new(move |body| {
            if !body.contains("You are a helper") {
                return Says::Words("Begun.");
            }
            of.fetch_add(1, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(60));
            // Never the same three times running: that ends it too.
            if of.load(Ordering::SeqCst).is_multiple_of(2) {
                Says::Calls("calculate", r#"{"expression":"1+1"}"#)
            } else {
                Says::Calls("calculate", r#"{"expression":"1+2"}"#)
            }
        });
        let crews = room.runs.crews().clone();
        let profile = run_profile::preset(FREE_HAND, "ask", None, None);
        crews.begin("elsewhere", &profile).expect("begun");
        let scout = agent_role::scout();
        let spawned = begun(move || crews.spawn(&Ask::new("elsewhere", Some(&scout), "count")).refused);
        room.until("it is begun", |_| spawned.is_finished().then_some(()));
        assert_eq!(spawned.join().expect("ended"), None);
        room.until("it is at work", |_| (rounds.load(Ordering::SeqCst) > 1).then_some(()));
        room.host.app.update_settings(|s| if removed { s.ai.connections.clear() } else { s.ai.enabled = false });
        let asked = rounds.load(Ordering::SeqCst);
        room.until("it ended", |room| (room.runs.shown("elsewhere")?.active().count() == 0).then_some(()));
        let task = room.crew("elsewhere").tasks.remove(0);
        // Ai off stops it, unless its model was refused a moment before.
        let stopped = !removed && task.state == TaskState::Cancelled;
        assert!(stopped || (task.state, task.why.as_str()) == (TaskState::Failed, why), "{task:?}");
        let said = room.host.app.notes.said().is_some_and(|n| n.words().ends_with(" is off, which stopped an agent."));
        assert_eq!(said, !removed);
        assert!(rounds.load(Ordering::SeqCst) <= asked + 1, "one under way, and no more");
    }
}

/// Turned off by whichever way, Ai's own answer ends too: the switch is not the only one.
#[test]
fn an_answer_ends_as_ai_is_turned_off_by_whichever_way() {
    quick(Duration::from_secs(4), ended_as_it_is_turned_off);
}

/// How long it went on; the model is never waited for.
fn ended_as_it_is_turned_off() -> Duration {
    let (mut room, _) = Room::new(|_| {
        thread::sleep(Duration::from_secs(6));
        Says::Words("Too late.")
    });
    room.says("How many lanterns?");
    room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    let at = Instant::now();
    room.host.app.update_settings(|s| s.ai.enabled = false);
    room.until("it ended", |room| (!room.host.app.held::<AiState>()?.running()).then_some(()));
    at.elapsed()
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
    begun(move || {
        let _ = to.send(own.start(("deck-1", "Lanterns"), steps(), steps(), None));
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
        let done = begun(move || does(&*own, &of));
        room.until(kind, |_| done.is_finished().then_some(()));
        done.join().expect("ended").expect("done");
        let said = logs().remove(0).1;
        assert!(said.contains(&format!("\"kind\":\"{kind}\"")), "{kind}: {said}");
    }
    room.until("nothing of it is at work", |_| (swarm.at_work() == 0).then_some(()));
}

/// A campaign's unit writes and searches through the app's own tools: into its draft, which it then reads back, and never into the
/// playbook. It names no deck, and the one it studies is meant: none is open here.
#[test]
fn a_campaigns_unit_drafts_through_the_tools() {
    const LINE: &str = r#"{"op":"add","entries":[{"kind":"principle","title":"Keep the lantern lit",
        "body":"Hold the lantern back until the other player has nothing left to answer it with.","sources":[{"ref":"get_deck"}]}]}"#;
    let (mut room, asked) = Room::new(|body| {
        if !body.contains("Study one deck's lines") {
            return Says::Words("Nothing more.");
        }
        match body.matches("\"role\":\"tool\"").count() {
            0 => Says::Calls("playbook_write", LINE),
            1 => Says::Calls("playbook_search", r#"{"query":"lantern"}"#),
            2 => Says::Calls("playbook_write", r#"{"op":"remove","id":"principle-1"}"#),
            3 => Says::Calls("playbook_search", r#"{"deck_id":"deck-2"}"#),
            _ => Says::Words("Written."),
        }
    });
    // No unit is begun while the app has no cards.
    room.host.app.builder.renew_pool(CardIndex::build(cards()));
    room.host.app.update_settings(|s| s.ai.heavy_swarm = true);
    room.host.dispatch(Input::Tick);
    let swarm = crews::swarm(&room.host.app).expect("it runs here");
    swarm.study_line("deck-1");
    room.until("the unit reported", |_| {
        asked.lock().expect("held").iter().any(|b| b.matches("\"role\":\"tool\"").count() == 4).then_some(())
    });
    let said = asked.lock().expect("held").iter().max_by_key(|body| body.len()).cloned().expect("asked");
    for words in [
        "A draft for the advisor's Keep",
        "Matches 1\u{2013}1 of 1",
        "merging and removing are left to the person and Sleep",
        "alone.",
    ] {
        assert!(said.contains(words), "{words}: {said}");
    }
    assert!(!said.contains("is not running here"), "{said}");
    let drafts = "ai/swarm/desk-deck-1/drafts";
    room.until("its draft is kept", |room| {
        let kept = room.root.list(drafts).unwrap_or_default();
        let text = kept.first().and_then(|name| room.root.read(&format!("{drafts}/{name}")).ok())?;
        String::from_utf8(text).ok()?.contains("Keep the lantern lit").then_some(())
    });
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

/// A root that may only look, and only inside the app: it is offered nothing of the web, and what it calls all the same does
/// nothing.
#[test]
fn a_look_only_root_reaches_nothing_else() {
    let (mut room, asked) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
        1 => Says::Calls("web_fetch", r#"{"url":"https://lantern.example/"}"#),
        2 => Says::Calls("web_search", r#"{"query":"lanterns"}"#),
        3 => Says::Calls("set_setting", r#"{"key":"name","value":"Lamp"}"#),
        4 => Says::Calls("rulings", r#"{"card":"A Made-up Lantern"}"#),
        _ => Says::Words("Looked."),
    });
    let runs = room.runs.clone();
    let mut look = form("Look at the lanterns");
    look.preset = "look-only".into();
    look.inside_only = true;
    let start = begun(move || runs.start(&look));
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    let bodies = asked.lock().expect("held").clone();
    let offered = |name: &str| bodies.iter().any(|b| b.contains(&format!("\"name\":\"{name}\",\"description\"")));
    for tool in ["web_fetch", "web_search", "rulings"] {
        assert!(!offered(tool), "{tool} is offered");
    }
    assert!(offered("get_deck"));
    assert!(room.root.read("ai/MEMORY.md").is_err());
    assert!(room.runs.writes(&talk.id).is_empty());
    let results: Vec<_> = talk.turns.iter().flat_map(neue_core::ai::chat::ChatTurn::tool_results).collect();
    assert_eq!(results.len(), 5);
    assert!(results.iter().all(|r| r.is_error), "{results:#?}");
}

/// What a root read from outside stays with it, goes with its summary, and is on what it writes after.
#[test]
fn what_was_read_outside_follows_the_root() {
    use neue_pages::tools::crews::{Crews as _, Read};
    let (mut room, _) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
        _ => Says::Words("Written."),
    });
    let mut policy = crate::crew_tools::Policy::new(room.runs.clone());
    policy.read("before", "root", &Read::Outside("web_fetch lantern.example".into())).expect("kept");
    assert_eq!(policy.outside_of(&room.host.app, "before", "root").len(), 1);
    let unknown = |room: &Room, of: &str| room.runs.crews().reviews().outside().unknown_of(of).len();
    assert_eq!((unknown(&room, "after"), unknown(&room, "new")), (1, 1), "neither was begun here yet");
    // Of one that was not begun here nothing is known in what carries it on either.
    room.runs.carries("before", "elsewhere");
    assert_eq!(unknown(&room, "elsewhere"), 1);
    room.runs.begun_here("before");
    room.runs.carries("before", "after");
    room.runs.begun_here("new");
    assert_eq!((unknown(&room, "after"), unknown(&room, "new")), (0, 0), "known at once, before it is on the disk");
    assert_eq!(policy.outside_of(&room.host.app, "after", "root").len(), 1, "a fresh start carries it");
    let runs = room.runs.clone();
    let start = begun(move || runs.start(&form("Learn the lanterns")));
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    assert!(policy.outside_of(&room.host.app, &talk.id, "root").is_empty(), "nothing of another's is on it");
}

fn waited<T>(room: &mut Room, what: &str, mut asks: Waits<T>) -> T {
    room.until(what, |room| match asks(&mut room.host.app) {
        Poll::Ready(found) => Some(found),
        Poll::Pending => None,
    })
}

/// What an agent asks the person is no unless the person said yes: assumed no where nobody is there to ask, and theirs to
/// answer in the tray where its crew waits for them.
#[test]
fn an_agents_question_is_no_until_the_person_says_yes() {
    use neue_pages::tools::crews::{Agent, Crews as _};
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    let mut policy = crate::crew_tools::Policy::new(room.runs.clone());
    for (asks, yes) in [(run_profile::ASSUME, false), (run_profile::WAIT, false), (run_profile::WAIT, true)] {
        let crew = format!("{asks}-{yes}");
        let profile =
            RunProfile { asks: asks.into(), ..run_profile::preset(run_profile::FREE_HAND, "ask", None, None) };
        room.runs.crews().begin(&crew, &profile).expect("begun");
        let agent = Agent {
            crew: crew.clone(),
            task: "t1".into(),
            role: agent_role::worker(),
            mode: "chat".into(),
            connection: None,
            turns: Vec::new(),
            unit: None,
        };
        let mut asked = policy.ask(&agent, "delete_deck", "Delete \u{201c}Tide\u{201d}?", "For good.");
        if asks == run_profile::WAIT {
            let row = room.until("its question", |room| {
                assert!(asked(&mut room.host.app).is_pending(), "it waits for them");
                room.runs.tray().into_iter().next()
            });
            assert_eq!(
                (row.conversation.as_str(), row.title.as_str()),
                (crew.as_str(), "Delete \u{201c}Tide\u{201d}?")
            );
            room.runs.reply(&row.id, yes);
        }
        let said = waited(&mut room, "an answer", asked);
        assert_eq!(said.is_none(), yes, "{asks}: {said:?}");
    }
    // Let go of before it was answered, it asks nobody any more.
    let crew = format!("{}-true", run_profile::WAIT);
    let agent = Agent {
        crew,
        task: "t2".into(),
        role: agent_role::worker(),
        mode: "chat".into(),
        connection: None,
        turns: Vec::new(),
        unit: None,
    };
    let left = policy.ask(&agent, "delete_deck", "Delete \u{201c}Ebb\u{201d}?", "For good.");
    room.until("its question", |room| (!room.runs.tray().is_empty()).then_some(()));
    drop(left);
    room.until("no question", |room| room.runs.tray().is_empty().then_some(()));
}

/// Once its budget is spent a crew's root reaches for no tool more, and is told why.
#[test]
fn a_spent_budget_stops_the_root_before_its_next_tool() {
    use neue_pages::tools::crews::Crews as _;
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    let mut policy = crate::crew_tools::Policy::new(room.runs.clone());
    let profile = RunProfile {
        budget: RunBudget::of_dollars(1.0),
        ..run_profile::preset(run_profile::FREE_HAND, "ask", None, None)
    };
    room.runs.crews().begin("root", &profile).expect("begun");
    let before = policy.before_root_tool("root");
    assert_eq!(waited(&mut room, "the way", before), None);
    let on = room.host.app.settings().ai.connections[0].clone();
    let spent = Usage { cost_usd: Some(5.0), ..Usage::default() };
    room.runs.crews().root_spent("root", &spent, &on, &Stop::new()).expect("counted");
    let after = policy.before_root_tool("root");
    let why = waited(&mut room, "why not", after).expect("refused");
    assert!(why.contains("budget of $1 is spent"), "{why}");
    let none = policy.before_root_tool("another");
    assert_eq!(waited(&mut room, "the way", none), None, "a conversation under no budget goes on");
}

/// An agent Ai wrote for the deck: its recipe, put to this device's gates and the critic as it is started, is the role; one
/// refused, or of another kind, or with no saved deck open, starts nobody.
#[test]
fn an_agent_of_ais_own_code_starts_as_its_recipe_says() {
    const MAIN: &str = "function pick(n) { return n > 1 ? 'Count the lanterns twice.' : 'Count the lanterns.'; }\n\
        function main(args, ygo) { return { answer: { instructions: pick(ygo.comb(2, 1)), tools: ['get_deck'], steps: 3 } }; }";
    const TESTS: &str = "ygo.test.case('its job', function () { ygo.test.eq(main({}, ygo).answer, \
        { instructions: 'Count the lanterns twice.', tools: ['get_deck'], steps: 3 }); ygo.test.eq(pick(2), 'Count the lanterns twice.'); \
        ygo.test.eq(pick(1), 'Count the lanterns.'); ygo.test.eq(ygo.comb(2, 1), 2); });";
    let (mut room, asked) = Room::new(|body| {
        if body.contains("## Your role: agent:counter") {
            return Says::Words("There are three.");
        }
        if !body.contains("agent_spawn") {
            return Says::Calls("critic_verdict", r#"{"verdict":"pass","why":"It only counts."}"#);
        }
        match body.matches("\"role\":\"tool\"").count() {
            0 => Says::Calls("agent_spawn", r#"{"role":"agent:odds","brief":"The job is lanterns"}"#),
            1 => Says::Calls("agent_spawn", r#"{"role":" agent:counter ","brief":"The job is lanterns"}"#),
            2 => Says::Calls("agent_wait", r#"{"seconds":20}"#),
            _ => Says::Words("The counter found three."),
        }
    });
    room.host.app.builder.deck_id = Some("made-up".into());
    let mut manifest = code_package::read_manifest(None).expect("an empty one");
    for (name, kind) in [("counter", "agent"), ("odds", "instrument")] {
        let p: CodePackage = {
            let mut o = Object::default();
            for (key, words) in
                [("name", name), ("kind", kind), ("summary", "Counts lanterns"), ("main", MAIN), ("tests", TESTS)]
            {
                o.put(key, Element::string(words));
            }
            o.put("version", Element::Primitive { content: "1".into(), is_string: false });
            kotlinx::constant(&json::to_text(&Element::Object(o)))
        };
        let path = format!("ai/{}", code_package::version("made-up", name, 1));
        room.root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        room.root.write(&path, code_package::write(&p).expect("it writes").as_bytes()).expect("kept");
        manifest.in_use.0.push((name.into(), 1));
    }
    let path = format!("ai/{}", code_package::manifest("made-up"));
    room.root.write(&path, code_package::write_manifest(&manifest).as_bytes()).expect("kept");
    room.says("How many lanterns?");
    let talk = room.answered();
    assert_eq!(talk.turns.last().expect("a turn").text(), "The counter found three.", "{:?}", asked.lock());
    let crew = room.crew(&talk.id);
    let of: Vec<_> = crew.tasks.iter().map(|t| (t.role.as_str(), t.state, t.report.as_str())).collect();
    assert_eq!(of, [("agent:counter", TaskState::Done, "There are three.")]);
    let bodies = asked.lock().expect("held").join("\n");
    assert!(bodies.contains("Not started: odds is a instrument, not an agent."), "{bodies}");
    let its = bodies.lines().find(|b| b.contains("## Your role: agent:counter")).expect("the agent's own");
    assert!(
        its.contains("Count the lanterns twice.")
            && its.contains("get_deck")
            && !its.contains(r#""name":"search_cards""#)
    );
    // Admitted on this device by its file, by the critic's word.
    let kept = room.root.read(&format!("ai/{}", code_tools::admitted_path("made-up"))).expect("the record");
    assert!(code_tools::read_admitted(Some(&String::from_utf8(kept).expect("text"))).0.iter().all(|(_, a)| a.passed()));
}

/// A phone, as the setup sees it: the network alone.
struct NoPrograms;

impl Ways for NoPrograms {
    fn runs_apps(&self) -> bool {
        false
    }
    fn os(&self) -> Os {
        Os::Android
    }
    fn env(&self, _: &str) -> Option<String> {
        None
    }
    fn which(&self, _: &str, _: Option<&str>) -> Option<String> {
        None
    }
    fn run(&self, _: &[&str], _: u64) -> Ran {
        Ran { exit: -1, ..Ran::default() }
    }
    fn open_terminal(&self, _: &str) -> bool {
        false
    }
    fn models(&self, _: &'static Provider, _: &str, _: Option<&str>) -> Result<Vec<String>, NoList> {
        Err(NoList { status: None, message: "Nobody asks.".into(), kind: None })
    }
    fn calls_tools(&self, _: &'static Provider, _: &str, _: &str, _: &str) -> Result<bool, NoList> {
        Ok(true)
    }
    fn watches(&self, _: &str) -> Result<String, String> {
        Err("Nobody asks.".into())
    }
}

/// A phone answers over the network with the tools a phone has: a helper is one more request of its own, and what starts
/// agents is neither offered nor, called all the same, done.
#[test]
fn a_phone_answers_with_a_helper_and_without_agents() {
    let (mut room, asked) = Room::on(Some(|_, _| ()), |body| {
        if body.contains("You are a helper") {
            return Says::Words("There are three.");
        }
        match body.matches("\"role\":\"tool\"").count() {
            0 => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"The job is lanterns"}"#),
            1 => Says::Calls("schedule_run", "{}"),
            2 => Says::Calls("delegate", r#"{"task":"Count the lanterns"}"#),
            _ => Says::Words("The helper found three."),
        }
    });
    room.says("How many lanterns?");
    let talk = room.answered();
    assert_eq!(talk.turns.last().expect("a turn").text(), "The helper found three.");
    assert!(room.runs.crews().shown(&talk.id).is_none(), "no crew was begun");
    let bodies = asked.lock().expect("held").clone();
    let (first, last) = (&bodies[0], bodies.last().expect("asked"));
    assert!(first.contains("\"name\":\"delegate\"") && !first.contains("\"name\":\"agent_spawn\""), "{first}");
    assert!(first.contains("phone"), "its instructions say where it is");
    for said in ["There is no tool agent_spawn", "There is no tool schedule_run", "There are three."] {
        assert!(last.contains(said), "{said}: {last}");
    }
}

/// A plan's command-line app, brought to a phone by a sync, says where it runs.
#[test]
fn a_plans_app_does_not_answer_on_a_phone() {
    let (mut room, asked) = Room::on(Some(|_, _| ()), |_| Says::Words("Never."));
    room.host.app.update_settings(|s| {
        s.ai.connections =
            vec![kotlinx::constant(r#"{"id":"c","provider":"claude-code","label":"A plan","program":"/opt/plan"}"#)];
    });
    room.says("How many lanterns?");
    room.until("the reason", |room| {
        room.host
            .lay_out()?
            .placed
            .readings()
            .iter()
            .any(|r| r.value.contains("runs on the desktop app only."))
            .then_some(())
    });
    assert!(asked.lock().expect("held").is_empty());
}

/// The window closed under a thread that waits for it, as an activity is destroyed under a Sleep: it hears so at once, and so
/// does whoever asks after. Its queue is as much the waiting thread's as the window's.
#[test]
fn nobody_waits_for_a_window_that_has_closed() {
    let (mut room, _) = Room::on(Some(|_, _| ()), |_| Says::Words("Never."));
    let wishes = room.host.app.with(|crews: &mut neue_pages::ai::crews::Crews, _| crews.wishes.clone());
    let (tell, told) = std::sync::mpsc::channel();
    let asks = || {
        let (tell, wishes) = (tell.clone(), wishes.clone());
        std::thread::Builder::new()
            .spawn(move || tell.send(wishes.does(|app| app.builder.name.clone())))
            .expect("a thread");
    };
    asks();
    // It waits: nothing has ticked since.
    assert!(told.recv_timeout(Duration::from_millis(100)).is_err());
    drop(room);
    assert_eq!(told.recv_timeout(Duration::from_secs(5)), Ok(None), "asked before it closed");
    asks();
    assert_eq!(told.recv_timeout(Duration::from_secs(5)), Ok(None), "and after");
}

/// What a page asks a model by is all handed over with the panel's run, on a desk and on a phone alike: Shootout, a writing pass
/// and the tools ask by one way, Test scores and Sleep by their own.
#[test]
fn a_window_that_answers_hands_over_every_way_to_a_model() {
    for phone in [None, Some((|_, _| ()) as crate::HoldsAwake)] {
        let on = if phone.is_some() { "a phone" } else { "a desk" };
        let (room, _) = Room::on(phone, |_| Says::Words("So."));
        let app = &room.host.app;
        assert!(app.models.is_some(), "{on}");
        assert!(app.held::<Exams>().is_some_and(Exams::asks), "{on}");
        assert!(crews::sleeps(app).is_some(), "{on}");
        assert!(app.held::<AiState>().is_some_and(AiState::answers), "{on}");
    }
}

/// Both windows have it answer as they open their data folder: what says that nothing here reaches a model is said only where
/// that folder could not be used.
#[test]
fn both_windows_have_ai_answer_wherever_there_is_a_folder() {
    let desk = include_str!("../../neue-app/src/main.rs");
    let begun = desk.split("let runs = app.folder.clone().zip(secrets).map(|(root, secrets)| {").nth(1);
    let begun = begun.and_then(|rest| rest.split("\n    });").next()).expect("the desk's");
    assert!(begun.contains("neue_runs::talk::answers(app, root.clone(), secrets.clone(), &here)"), "{begun}");
    let sits = "if let Some((root, secrets)) = app.folder.clone().zip(secrets) {\n        neue_runs::seats::sit(";
    assert!(desk.contains(sits));
    assert!(desk.contains("let secrets = host.app.folder.clone().map("), "a folder has its keys");
    let phone = include_str!("../../neue-android/src/shell.rs");
    let begun = phone.split("\n    if let Some(root) = root {").nth(1).and_then(|rest| rest.split("\n    }\n").next());
    let begun = begun.expect("the phone's");
    for hands in ["neue_runs::talk::answers(&mut host.app,", "neue_runs::seats::sit(&mut host.app,"] {
        assert!(begun.contains(hands), "{hands}");
    }
}

/// A sleep's brain closed between the press and the sleep's own thread: it finds its Stop there as it begins, writes nothing and
/// asks nobody (B1218). Begun by nobody's Stop, the same one asks.
#[test]
fn a_sleep_stopped_before_its_thread_began_asks_nothing() {
    for stopped in [true, false] {
        let (mut room, asked) = Room::new(|_| Says::Words("So."));
        // No sleep is made while the app has no cards.
        room.host.app.builder.renew_pool(CardIndex::build(cards()));
        room.host.dispatch(Input::Tick);
        let entry = |n: i32, title: &str| {
            format!(
                r#"{{"id":"principle-{n}","kind":"PRINCIPLE","title":"{title}","cards":["Made-up Lantern"],"updatedAt":{n}}}"#
            )
        };
        let (a, b) = (entry(1, "Save the lantern for going second"), entry(2, "Save the lantern going second"));
        room.root.create_dir("ai/playbooks").expect("made");
        room.root
            .write("ai/playbooks/d1.json", format!(r#"{{"deckId":"d1","entries":[{a},{b}]}}"#).as_bytes())
            .expect("kept");
        let sleeps = crews::sleeps(&room.host.app).expect("Sleep");
        let halt = Halt::default();
        if stopped {
            halt.stop();
        }
        let until: Until = Box::new(move |ends| Box::new(halt.also(ends)));
        let (says, said) = std::sync::mpsc::channel();
        thread::spawn(move || drop(says.send(sleeps.with_ai("d1", 10, &until))));
        let done = room.until("its end", |_| said.try_recv().ok());
        let asked = asked.lock().expect("asked").len();
        assert_eq!((done.is_err(), asked == 0), (stopped, stopped), "{done:?}, asked {asked}");
        assert_eq!(room.root.files("ai/brain/d1").is_ok_and(|f| !f.is_empty()), !stopped);
    }
}

/// The ladder's first deck open and kept, with the effects of its cards written, for lines to be run on.
fn on_the_bench(room: &mut Room) {
    let folder = std::path::PathBuf::from(room.root.describe()).join("effects");
    std::fs::create_dir_all(&folder).expect("a folder");
    for script in &fx_ref::all_scripts() {
        std::fs::write(folder.join(format!("{}.json", script.card)), FxCodec::encode(script)).expect("written");
    }
    let bench = &bench::decks()[0];
    let ids = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
    let deck = Deck { main: ids(&bench.main), extra: ids(&bench.extra), side: Vec::new() };
    let app = &mut room.host.app;
    app.builder.renew_pool(CardIndex::build(fx_ref::cards()));
    let (id, name) = ("example-scouts".to_string(), "Example Scouts".to_string());
    let entry = DeckEntry { id: id.clone(), name, deck, created_at: 1, updated_at: 1, notes: String::new() };
    decks::put(app.library.as_deref().expect("a library"), &StoredDeck { entry, extended: None }).expect("kept");
    assert!(library::load(app, &id));
}

const SCOUTS: &str = "ai/playbooks/example-scouts.json";

/// The person writes in the playbook while an agent's line is run on the engine (B1446): the agent's write in the review is its check alone,
/// and undone it leaves every entry of theirs.
#[test]
fn what_the_person_writes_during_a_check_is_not_the_agents() {
    const LINE: &str = r#"{"deckId":"example-scouts","entries":[{"id":"line-1","kind":"LINE","title":"The scout alone",
        "needs":["Example Scout","Example Snare"],"steps":[{"card":"Example Scout","action":"Normal Summon"},{"card":"Example Snare","action":"Set"}],
        "endBoard":"Example Scout on the field; set Example Snare","sources":[{"ref":"a made-up study"}]}]}"#;
    let calls = Arc::new(AtomicBool::new(false));
    let called = calls.clone();
    let (mut room, _) = Room::new(move |body| {
        let heard = body.matches("\"role\":\"tool\"").count();
        match (body.contains("## Your role: worker"), heard) {
            (true, 0) => {
                called.store(true, Ordering::SeqCst);
                Says::Calls("playbook_check", r#"{"ids":["line-1"]}"#)
            }
            (false, 0) => Says::Calls(
                "agent_spawn",
                r#"{"role":"worker","brief":"Check the line","claims":["write playbook:example-scouts"]}"#,
            ),
            (false, 1) => Says::Calls("agent_wait", r#"{"seconds":60}"#),
            _ => Says::Words("Checked."),
        }
    });
    on_the_bench(&mut room);
    room.root.create_dir("ai/playbooks").expect("made");
    room.root.write(SCOUTS, LINE.as_bytes()).expect("written");
    let read = |room: &Room| {
        let text = String::from_utf8(room.root.read(SCOUTS).expect("there")).expect("text");
        playbook::read(Some(&text), "example-scouts").expect("it reads")
    };
    room.says("Check the scout's line.");
    // An entry of theirs at every wake of the window from the call on, so some of them while the engine runs.
    let mut theirs = Vec::new();
    room.until("the check", |room| {
        let mut book = read(room);
        if book.entry("line-1").expect("the line").checked() {
            return Some(());
        }
        if calls.load(Ordering::SeqCst) {
            let id = format!("principle-{}", theirs.len() + 1);
            let kept = format!(
                r#"{{"deckId":"d","entries":[{{"id":"{id}","kind":"PRINCIPLE","title":"Theirs","body":"Wait for them."}}]}}"#
            );
            book.entries.extend(playbook::read(Some(&kept), "example-scouts").expect("it reads").entries);
            room.root.write(SCOUTS, playbook::write(&book).expect("written").as_bytes()).expect("written");
            theirs.push(id);
        }
        None
    });
    let talk = room.answered();
    room.runs.crews().settle();
    assert!(!theirs.is_empty());
    let all = room.runs.crews().reviews().of(&talk.id);
    let [one] = all.as_slice() else { panic!("{all:?}") };
    let changed: Vec<&str> = one.entries.iter().map(|e| e.id.as_str()).collect();
    assert_eq!((one.tool.as_str(), changed), ("playbook_check", vec!["line-1"]), "what the person wrote is no agent's");
    let runs = room.runs.clone();
    let (of, n) = (talk.id.clone(), one.n);
    let undone = begun(move || Engine::undo(&*runs, &of, n));
    room.until("undone", |_| undone.is_finished().then_some(()));
    undone.join().expect("ended").expect("undone");
    let book = read(&room);
    let left: Vec<&str> = book.entries.iter().map(|p| p.id.as_str()).filter(|id| *id != "line-1").collect();
    assert_eq!(left, theirs);
    assert!(!book.entry("line-1").expect("the line").checked());
}

/// The person writes an entry while a line of a crew's root is run: the root's write in the review is its line alone, and undone it leaves
/// theirs. A line that stood is checked by the same way.
#[test]
fn what_the_person_writes_during_a_run_is_not_the_crews() {
    const LINE: &str = r#"{"op":"add","run":true,"entries":[{"kind":"line","title":"The scout alone","needs":["Example Scout","Example Snare"],
        "steps":[{"card":"Example Scout","action":"Normal Summon"},{"card":"Example Snare","action":"Set"}],
        "end_board":"Example Scout on the field; set Example Snare","sources":[{"ref":"a made-up study"}]}]}"#;
    const THEIRS: &str = r#"{"deckId":"example-scouts","entries":[{"id":"principle-1","kind":"PRINCIPLE","title":"Theirs","body":"Wait for them."}]}"#;
    let (mut room, _) = Room::new(|body| match body.matches("\"role\":\"tool\"").count() {
        0 => Says::Calls("playbook_write", LINE),
        _ => Says::Words("Written."),
    });
    on_the_bench(&mut room);
    let runs = room.runs.clone();
    let start = begun(move || runs.start(&form("Write the scout's line")));
    // The window is this test's to wake: what the run found is written at a later one.
    room.until("the run under way", |room| {
        let tools = room.host.app.held::<neue_pages::tools::Host>()?;
        (tools.talk.tool.as_deref() == Some("playbook_write")).then_some(())
    });
    assert!(room.root.read(SCOUTS).is_err(), "it was over within one wake of the window");
    room.root.create_dir("ai/playbooks").expect("made");
    room.root.write(SCOUTS, THEIRS.as_bytes()).expect("written");
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    let book = |room: &Room| {
        let text = String::from_utf8(room.root.read(SCOUTS).expect("there")).expect("text");
        let book = playbook::read(Some(&text), "example-scouts").expect("it reads");
        book.entries.iter().map(|p| p.title.clone()).collect::<Vec<_>>()
    };
    assert_eq!(book(&room), ["Theirs", "The scout alone"], "{:?}", talk.turns);
    let reviews = room.runs.crews().reviews();
    room.runs.crews().settle();
    let all = reviews.of(&talk.id);
    let [one] = all.as_slice() else { panic!("{all:?}") };
    assert!(one.entries.len() == 1 && one.entries[0].id.starts_with("line-"), "{one:?}");
    let runs = room.runs.clone();
    let (of, n) = (talk.id.clone(), one.n);
    let undone = begun(move || Engine::undo(&*runs, &of, n));
    room.until("undone", |_| undone.is_finished().then_some(()));
    undone.join().expect("ended").expect("undone");
    assert_eq!(book(&room), ["Theirs"]);
}

/// What the engine asks the person is no until they say yes: where what asked it was stopped, and where the window closed over the question.
#[test]
fn a_question_nobody_answers_is_no() {
    use neue_ai::crews::running::App as _;
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    // A question stands under what was said.
    room.says("Hello.");
    room.answered();
    let asks = |room: &Room, stop: &Stop| {
        let (window, stop) = (room.runs.window().clone(), stop.clone());
        begun(move || window.confirm("Run it?", "Each Monday, for the lanterns.", "Run it", &stop))
    };
    let stop = Stop::new();
    let one = asks(&room, &stop);
    let shown = |room: &mut Room| room.host.lay_out()?.placed.press_at("ai:yes");
    room.until("the question", shown);
    stop.stop();
    room.until("its end", |_| one.is_finished().then_some(()));
    assert!(!one.join().expect("ended"));
    room.until("nothing to answer", |room| shown(room).is_none().then_some(()));
    let yes = asks(&room, &Stop::new());
    room.press("ai:yes");
    room.until("their answer", |_| yes.is_finished().then_some(()));
    assert!(yes.join().expect("ended"));
    let left = asks(&room, &Stop::new());
    room.until("the question", shown);
    drop(room);
    assert!(!left.join().expect("ended"));
}

/// Every crew stopped at once, wherever its conversation is; and a conversation deleted is gone with its crew, though a save of it was on its way.
#[test]
fn all_that_works_is_stopped_at_once_and_what_is_deleted_stays_so() {
    let (_never, waits) = door();
    let (mut room, _) = Room::new(move |_| {
        waits();
        Says::Words("Too late.")
    });
    let profile = run_profile::preset(FREE_HAND, "ask", None, None);
    for of in ["one", "two"] {
        let crews = room.runs.crews().clone();
        crews.begin(of, &profile).expect("begun");
        let spawned = begun(move || crews.spawn(&Ask::new(of, Some(&agent_role::scout()), "count")).refused);
        room.until("it is begun", |_| spawned.is_finished().then_some(()));
        assert_eq!(spawned.join().expect("ended"), None);
    }
    let at_work = |room: &Room| ["one", "two"].map(|of| room.crew(of).active().count());
    room.until("both work", |room| (at_work(room) == [1, 1]).then_some(()));
    let claude = AtDesk(room.runs.clone());
    let known = || {
        let (mut working, running) = (claude.working(), claude.running());
        working.sort_unstable();
        (working, running.len())
    };
    assert_eq!(known(), (vec!["one".to_string(), "two".to_string()], 2));
    let one = claude.0.clone();
    let stopped = begun(move || AtDesk(one).stop("one"));
    room.until("the one Claude stopped", |room| (stopped.is_finished() && at_work(room) == [0, 1]).then_some(()));
    room.runs.stop_all();
    room.until("both stopped", |room| (at_work(room) == [0, 0]).then_some(()));
    assert_eq!(known(), (Vec::new(), 0));

    let talks = &room.runs.window().talks;
    let words = |id: &str| -> AiSession { kotlinx::constant(&format!(r#"{{"id":"{id}","title":"Made up"}}"#)) };
    for of in ["one", "two"] {
        talks.save(&words(of));
    }
    talks.settle();
    talks.save(&words("one"));
    room.runs.gone("one").expect("deleted");
    talks.settle();
    assert!(talks.stored("one").is_none() && talks.stored("two").is_some());
    let left = |of: &str| room.root.files("ai").unwrap_or_default().iter().filter(|file| file.contains(of)).count();
    assert_eq!(left("/one"), 0, "{:?}", room.root.files("ai"));
    assert!(left("/two") > 0);
}

/// `delegate` and `consult` are one agent each, waited for: what it came back with is what the one who asked is told, and a question that says
/// nothing asks nobody.
#[test]
fn a_helper_and_an_advisor_answer_the_one_who_asked() {
    let (mut room, asked) = Room::new(|body| {
        if !body.contains("Ask them both") {
            return Says::Words(if body.contains("Is it dark there?") {
                "It is dark there."
            } else {
                "Nine of them hang."
            });
        }
        match body.matches("\"role\":\"tool\"").count() {
            0 => Says::Calls("delegate", r#"{"task":"How many lanterns hang?"}"#),
            1 => Says::Calls("consult", r#"{"question":"  "}"#),
            2 => Says::Calls("consult", r#"{"question":"Is it dark there?"}"#),
            _ => Says::Words("Nine, in the dark."),
        }
    });
    room.says("Ask them both.");
    let talk = room.answered();
    assert_eq!(talk.turns.last().expect("a turn").text(), "Nine, in the dark.");
    let bodies = asked.lock().expect("held").clone();
    let last = bodies.last().expect("asked");
    for told in ["Nine of them hang.", "Say the question in full.", "It is dark there."] {
        assert!(last.contains(told), "{told}: {last}");
    }
    assert_eq!(
        bodies.iter().filter(|body| !body.contains("Ask them both")).count(),
        2,
        "one agent for each, and none for nothing"
    );
}

/// An agent's report that rests on what was read outside: whoever reads it has read that too.
#[test]
fn what_an_agent_read_outside_is_its_readers_too() {
    use neue_pages::tools::crews::{Crews as _, Read};
    let (mut room, _) = Room::new(|_| Says::Words("There are three."));
    let mut policy = crate::crew_tools::Policy::new(room.runs.clone());
    let crews = room.runs.crews().clone();
    crews.begin("one", &run_profile::preset(FREE_HAND, "ask", None, None)).expect("begun");
    let spawned = begun(move || crews.spawn(&Ask::new("one", Some(&agent_role::scout()), "count")).refused);
    room.until("it is begun", |_| spawned.is_finished().then_some(()));
    let task = room.crew("one").tasks[0].id.clone();
    policy.read("one", &task, &Read::Outside("web_fetch lantern.example".into())).expect("kept");
    assert!(policy.outside_of(&room.host.app, "one", "root").is_empty());
    policy.read("one", "root", &Read::Reports).expect("read");
    assert_eq!(policy.outside_of(&room.host.app, "one", "root").len(), 1);
}

/// What the engine says to the person is a note of the window's; and a guide that a review took back is read again by whoever shows it.
#[test]
fn what_the_engine_says_and_takes_back_reaches_the_window() {
    use neue_ai::crews::running::App as _;
    use neue_pages::reader::shelf::Books;
    let (mut room, _) = Room::new(|_| Says::Words("So."));
    room.runs.window().note("A made-up swarm is over.");
    room.until("the note", |room| {
        room.host.app.notes.said().is_some_and(|note| note.words() == "A made-up swarm is over.").then_some(())
    });
    let version = |room: &Room| room.host.app.held::<Books>().map_or(0, |books| books.version);
    let before = version(&room);
    let write = |kind: &str| -> CrewWrite {
        kotlinx::constant(&format!(
            r#"{{"n":1,"task":"t1","role":"worker","tool":"reader_guide","resource":"guide:made-up","words":"","at":1,"path":"","kind":"{kind}"}}"#
        ))
    };
    room.runs.window().undone(&write("memory"));
    room.host.dispatch(Input::Tick);
    assert_eq!(version(&room), before);
    room.runs.window().undone(&write(BOOK));
    room.until("the guide read again", |room| (version(room) == before + 1).then_some(()));
}

/// A scheduled run's report whose conversation does not read is put in as soon as it does, and else it is said where it stands. One deleted wants none.
#[test]
fn a_report_waits_for_a_conversation_that_does_not_read() {
    use neue_ai::crews::running::App;
    use neue_core::ai::chat::ChatTurn;
    use neue_core::ai::crew::schedules;
    const RUN: &str = "sched-9a-7";
    const FILE: &str = "ai/sessions/sched-9a-7.json";
    let kept = |room: &Room| room.root.read(FILE).ok().map(|b| String::from_utf8(b).expect("text"));
    let mut brief = ChatTurn::user("Count the lanterns", None, 0, Vec::new());
    brief.by = schedules::BY.to_string();
    let run = AiSession { turns: vec![brief], ..AiSession::new(RUN) };
    let run = kotlinx::encode(&run, &neue_core::ai::chat::SESSION_JSON).expect("written");
    let reports = |room: &Room| {
        room.root.create_dir("ai/sessions").expect("a folder");
        room.runs.window().report(RUN, "The scout counted three.", 9);
    };
    // Held for a moment: put in once it reads.
    let (mut room, _) = Room::new(|_| Says::Words("done"));
    room.root.create_dir("ai/sessions").expect("a folder");
    room.root.write(FILE, b"{").expect("written");
    reports(&room);
    room.ticks(20);
    assert_eq!(kept(&room).as_deref(), Some("{"), "nothing is written over");
    room.root.write(FILE, run.as_bytes()).expect("written");
    room.until("it is put in", |room| kept(room)?.contains("The scout counted three.").then_some(()));
    assert!(room.host.app.notes.said().is_none());
    // For good: said once, with its place, and the file is as it was.
    let (mut room, _) = Room::new(|_| Says::Words("done"));
    reports(&room);
    room.ticks(20);
    assert!(kept(&room).is_none() && room.host.app.notes.said().is_none(), "one that is gone wants none");
    room.root.write(FILE, b"{").expect("written");
    reports(&room);
    let note = room.until("a note", |room| room.host.app.notes.said().map(|n| n.words().to_string()));
    assert!(note.contains("The report is in ai/crews/sched-9a-7, in the app's folder."), "{note}");
    assert_eq!(kept(&room).as_deref(), Some("{"));
    // Turned off before the last try, nothing of Ai speaks.
    let (mut room, _) = Room::new(|_| Says::Words("done"));
    room.root.create_dir("ai/sessions").expect("a folder");
    room.root.write(FILE, b"{").expect("written");
    reports(&room);
    room.ticks(20);
    room.host.app.update_settings(|s| s.ai.enabled = false);
    let over = Instant::now() + Duration::from_secs(8);
    while Instant::now() < over {
        room.ticks(1);
        thread::sleep(Duration::from_millis(5));
    }
    let said = room.host.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
    assert!(!said.contains("scheduled run"), "{said}");
}
