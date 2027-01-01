//! Whole crews, as Kotlin's app ran them (`fixtures/crews/`, written by `CrewFixtureTest`): the same made-up briefs and the same
//! made-up models, and each model sent the same, the crew's log and what it folds to the same, the person asked the same, and
//! the same files left.
//!
//! What agents at work at once do between them has no order, so requests are told by who is asked and the log by whose line it
//! is; its numbers and its moments are left out.
//!
//! `NEUE_ANSWERS_WRITE=1` writes the scenes that go otherwise anew once Kotlin does so no more (`answers.rs`), without what is left out by name.
#![allow(clippy::disallowed_types)] // The server is the test's own.

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::crews::agent::CrewRun;
use neue_ai::crews::asked::Studied;
use neue_ai::crews::cut_calls::RECKONED;
use neue_ai::talks::Talks;
use neue_core::ai::asked::Asked;
use neue_core::ai::chat::{MODE_STUDY, MODE_WRITE, Usage};
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskState};
use neue_core::ai::crew::crew_log::{self, ALIVE, CrewEntry, ROOT_IDLE, ROOT_WAITING, ROOT_WOKE};
use neue_core::ai::crew::crew_rules::CrewBounds;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::crew::study_claims;
use neue_core::ai::goal::record as goals;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_net::live::Stop;
use neue_pages::ai::AiState;
use neue_pages::ai::crews::Engine;
use neue_pages::ai::hands;
use neue_pages::ai::setup::secret_name;
use neue_pages::desk::{Button, Input};
use neue_pages::library::{self, day};
use neue_pages::shootout::Shootouts;
use neue_profile::{DataRoot, Scratch};
use neue_store::decks::{self, StoredDeck};
use neue_store::secrets::Secrets;
use serde_json::{Value, json};

use crate::crews::Runs;
use crate::{Place, talk};

#[allow(dead_code)] // The tools' own fixtures read more of it.
#[path = "../../neue-pages/tests/common/said.rs"]
mod said;

#[path = "../../neue-ai/tests/common/only_here.rs"]
mod only_here;

#[allow(dead_code)] // The pages' own fixtures need more of it.
#[path = "../../neue-pages/tests/common/answers.rs"]
mod answers;

use neue_ai::remote::on_desk::Begins;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/crews");
/// A model with a price of its own, for a budget in dollars.
const PRICED: &str = "o3";

// What this app has that Kotlin never had, and so never wrote down: the question tray. It is left out of what is compared,
// each thing by its name, and nothing else is. What the tray does with a crew is `proving_tests`'.

/// The files the tray leaves, by the scene that leaves them, and the lesson each of three was still in as it ended, which is
/// kept here for the next app to review.
const LEFT_HERE: [(&str, &str); 10] = [
    ("a write after reading outside waits for the person", "ai/questions/_general.json"),
    ("a write after reading outside waits for the person", "ai/questions/lantern-deck.json"),
    ("a write after reading outside waits for the person", "ai/run/desk-id"),
    ("a self-study as a crew waits beside a worker of the same deck", "ai/questions/lantern-deck.json"),
    ("a self-study as a crew waits beside a worker of the same deck", "ai/run/desk-id"),
    ("a self-study goes on beside a worker of the same deck", "ai/questions/lantern-deck.json"),
    ("a self-study goes on beside a worker of the same deck", "ai/run/desk-id"),
    ("a self-study as a crew waits beside a worker of the same deck", "ai/run/lesson.json"),
    ("a self-study goes on beside a worker of the same deck", "ai/run/lesson.json"),
    ("the writing pass beside a worker of the guide", "ai/run/lesson.json"),
];

/// The scenes whose run comes to its end as the app looks for it, and so has a morning report (IMPROVEMENTS 129), which Kotlin never had.
const REPORTED: [&str; 2] = [
    "cut off in the night, its conversation opened at once",
    "cut off in the night, its conversation opened after its agents ended",
];
/// What it leaves: itself, how far it told, and the name of the desk it is of.
const REPORT_LEAVES: [&str; 3] = ["ai/nights/_general/", "ai/run/nights.json", "ai/run/desk-id"];

/// A request without what only this app says in it.
fn without_the_tray(told: &mut serde_json::Map<String, Value>, left_out: &mut BTreeSet<String>) {
    for message in told["messages"].as_array_mut().into_iter().flatten().filter(|m| m["role"] == "system") {
        let Some(said) = message["content"].as_str() else { continue };
        let (said, here) = only_here::as_kotlin_says(said);
        left_out.extend(here.into_iter().map(str::to_string));
        message["content"] = json!(said);
    }
    if let Some(tools) = told.get_mut("tools").and_then(Value::as_array_mut) {
        for name in only_here::TOOLS {
            if let Some(at) = tools.iter().position(|tool| *tool == name) {
                tools.remove(at);
                left_out.insert(name.to_string());
            }
        }
    }
}

fn word<'a>(of: &'a Value, key: &str) -> &'a str {
    of[key].as_str().unwrap_or_default()
}

fn list<'a>(of: &'a Value, key: &str) -> &'a [Value] {
    of[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// `root:3`: a rule, and how often it was asked by then.
fn counted(of: &Value) -> Option<(String, usize)> {
    let (who, n) = of.as_str()?.split_once(':')?;
    Some((who.to_string(), n.parse().expect("a number")))
}

/// What is known of a scene from any thread of it.
struct Scene {
    given: Value,
    /// The day it began on, which is said as today where midnight comes before it is read.
    day: String,
    /// What each model was asked, by its rule's name.
    asked: Mutex<BTreeMap<String, Vec<Value>>>,
    crew: Mutex<String>,
    /// The conversations begun beside the crew's, in their order: their ids have none.
    beside: Mutex<Vec<String>>,
    /// How much of what stands beside the crew has been begun.
    begun: AtomicUsize,
    /// Whether the crew's own conversation has waited for its agents, as its log says.
    waited: AtomicBool,
    cut: AtomicBool,
    over: AtomicBool,
    /// What of this app's alone was left out of what is compared.
    left_out: Mutex<BTreeSet<String>>,
}

impl Scene {
    fn text(&self, raw: &str) -> Value {
        said::plain(&mut said::Same::new(day(library::now()), Vec::new()), &Value::String(self.named(raw)))
    }

    /// The conversations' own ids said the same whenever this runs.
    fn named(&self, raw: &str) -> String {
        let crew = self.crew.lock().unwrap().clone();
        let mut raw = if crew.is_empty() { raw.to_string() } else { raw.replace(&crew, "<crew>") };
        let today = day(library::now());
        if self.day != today {
            raw = raw.replace(&self.day, &today);
        }
        let beside = self.beside.lock().unwrap();
        beside.iter().zip(1..).fold(raw, |raw, (id, n)| raw.replace(id, &format!("<beside {n}>")))
    }

    fn plain(&self, value: &Value) -> Value {
        match value {
            Value::String(s) => self.text(s),
            Value::Array(all) => all.iter().map(|v| self.plain(v)).collect(),
            Value::Object(all) => Value::Object(all.iter().map(|(k, v)| (k.clone(), self.plain(v))).collect()),
            other => other.clone(),
        }
    }

    fn times(&self, who: &str) -> usize {
        self.asked.lock().unwrap().get(who).map_or(0, Vec::len)
    }

    /// Whether the crew's own conversation is told to wait for its agents the `n`th time it is asked.
    fn root_waits_at(&self, n: usize) -> bool {
        let root = list(&self.given, "rules").iter().find(|r| word(r, "name") == "root");
        let says = root.and_then(|r| list(r, "rounds").get(n - 1));
        says.is_some_and(|says| list(says, "calls").iter().any(|call| call["name"] == "agent_wait"))
    }

    fn waits(&self, until: impl Fn() -> bool) {
        while !until() && !self.over.load(Ordering::Acquire) {
            thread::sleep(Duration::from_millis(3));
        }
    }

    /// What a request is answered, whole as a server sends it; none when it never is.
    fn answer(&self, body: &str) -> Option<String> {
        let body: Value = serde_json::from_str(body).expect("JSON");
        let messages = list(&body, "messages");
        let words = |m: &Value| match &m["content"] {
            Value::String(s) => s.clone(),
            Value::Array(all) => all.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
            _ => String::new(),
        };
        let brief = words(messages.iter().find(|m| m["role"] == "user").expect("a brief"));
        let round = messages.iter().filter(|m| m["role"] == "assistant").count();
        let rule = list(&self.given, "rules").iter().find(|r| brief.contains(word(r, "when")));
        let who = rule.map_or("nobody", |r| word(r, "name"));
        self.waits(|| !self.crew.lock().unwrap().is_empty());
        let mut told = body.as_object().expect("an object").clone();
        let described = told.remove("tools").unwrap_or(Value::Array(Vec::new()));
        let named: Vec<&Value> = described.as_array().expect("tools").iter().map(|t| &t["function"]["name"]).collect();
        told.insert("round".into(), json!(round));
        // The first time all of it, and then what is new.
        if round == 0 {
            told.insert("tools".into(), json!(named));
            told.insert("described".into(), json!(!named.is_empty()));
        } else {
            let last = messages.iter().rposition(|m| m["role"] == "assistant").expect("a round");
            told.insert("messages".into(), json!(&messages[last..]));
        }
        without_the_tray(&mut told, &mut self.left_out.lock().unwrap());
        let told = self.plain(&Value::Object(told));
        let mine = {
            let mut asked = self.asked.lock().unwrap();
            let mine = asked.entry(who.to_string()).or_default();
            mine.push(told);
            mine.len()
        };
        if counted(&self.given["cut"]).is_some_and(|cut| cut == (who.to_string(), mine)) {
            self.cut.store(true, Ordering::Release);
            self.waits(|| false);
            return None;
        }
        let nothing = json!({ "say": "Nothing to do." });
        let says = rule.and_then(|r| list(r, "rounds").get(round)).unwrap_or(&nothing);
        if let Some((who, n)) = counted(&says["after"]) {
            self.waits(|| self.times(&who) >= n);
            // One asked for the crew's own next step goes by its answer: where that is to wait, it waits by now.
            if who == "root" && self.root_waits_at(n) {
                self.waits(|| self.waited.load(Ordering::Acquire));
            }
        }
        if let Some(ms) = says["rests"].as_u64() {
            // It rests for what is begun beside it, however long that takes to be.
            let beside = list(&self.given, "beside").first().is_some_and(|b| !b["at"].is_null());
            self.waits(|| !beside || self.begun.load(Ordering::Acquire) > 0);
            thread::sleep(Duration::from_millis(ms));
        }
        if says["holds"] == true {
            self.waits(|| false);
            return None;
        }
        if let Some(status) = says["status"].as_u64() {
            let body = word(says, "body");
            let head = "Content-Type: application/json\r\nConnection: close";
            return Some(format!("HTTP/1.1 {status} No\r\n{head}\r\nContent-Length: {}\r\n\r\n{body}", body.len()));
        }
        let calls = list(says, "calls");
        let used = |i: usize, usual: i64| says["usage"][i].as_i64().unwrap_or(usual);
        let mut out = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n".to_string();
        let mut send = |delta: Value, end: Option<&str>, usage: Option<Value>| {
            let mut said = json!({ "choices": [{ "index": 0, "delta": delta, "finish_reason": end }] });
            if let Some(usage) = usage {
                said["usage"] = usage;
            }
            out += &format!("data: {said}\n\n");
        };
        for (i, call) in calls.iter().enumerate() {
            let function = json!({ "name": call["name"], "arguments": call["input"].to_string() });
            let id = format!("call_{round}_{i}");
            send(
                json!({ "tool_calls": [{ "index": i, "id": id, "type": "function", "function": function }] }),
                None,
                None,
            );
        }
        if calls.is_empty() {
            send(json!({ "content": word(says, "say") }), None, None);
        }
        let usage = json!({ "prompt_tokens": used(0, 100), "completion_tokens": used(1, 10) });
        send(json!({}), Some(if calls.is_empty() { "stop" } else { "tool_calls" }), Some(usage));
        Some(out + "data: [DONE]\n\n")
    }

    /// Where its models are asked.
    fn server(self: &Arc<Self>) -> String {
        let door = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = format!("http://{}/v1", door.local_addr().expect("its address"));
        let scene = Arc::clone(self);
        begun(move || {
            for who in door.incoming() {
                let (Ok(mut who), scene) = (who, Arc::clone(&scene)) else { return };
                begun(move || {
                    if let Some(answer) = heard(&mut who).and_then(|body| scene.answer(&body)) {
                        let _ = who.write_all(answer.as_bytes());
                    }
                });
            }
        });
        at
    }
}

/// A thread of the test's own.
fn begun(does: impl FnOnce() + Send + 'static) {
    thread::Builder::new().name("a test's".into()).spawn(does).expect("a thread");
}

/// The body of what is asked.
fn heard(who: &mut TcpStream) -> Option<String> {
    let (mut said, mut chunk) = (Vec::new(), [0; 4_096]);
    loop {
        if let Some(end) = said.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&said[..end]).to_ascii_lowercase();
            let long: usize = head.split("content-length: ").nth(1)?.split("\r\n").next()?.parse().ok()?;
            if said.len() >= end + 4 + long {
                return String::from_utf8(said.split_off(end + 4)).ok();
            }
        }
        match who.read(&mut chunk) {
            Ok(n) if n > 0 => said.extend_from_slice(&chunk[..n]),
            _ => return None,
        }
    }
}

/// The app over a folder of its own, with nothing shown.
struct Room {
    host: Host,
    runs: Arc<Runs>,
    root: DataRoot,
    _folder: Option<Scratch>,
    scene: Arc<Scene>,
    questions: Vec<Value>,
    rows: HashSet<String>,
    /// What the person starts beside the crew, the next first, and what stood in the panel as each began.
    beside: VecDeque<Value>,
    stood: Arc<Mutex<Vec<Value>>>,
    due_at: Option<Instant>,
    /// The course's studies that go on.
    courses: Arc<AtomicUsize>,
    /// The deck is chosen on Shootout's page, and read once it stands there.
    reads: bool,
}

impl Room {
    fn opens(scene: &Arc<Scene>, at: &str, cards: &[neue_core::model::card::Card], again: Option<&DataRoot>) -> Self {
        let folder = again.is_none().then(|| DataRoot::scratch().expect("a folder"));
        let root = again.or(folder.as_ref().map(Scratch::root)).expect("a folder").clone();
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        // Tall enough that a whole dialog is there to be pressed.
        host.set_window(1400, 2400, 1.0);
        let priced = scene.given["priced"] == true;
        let (provider, model) = if priced { ("openai", PRICED) } else { ("custom", "made-up") };
        let connection =
            json!({ "id": "made-up", "provider": provider, "label": "Paper Lamp", "model": model, "baseUrl": at });
        let connection: AiConnection = said::stored(&connection.to_string());
        let app = &mut host.app;
        app.builder.renew_pool(CardIndex::build(cards.to_vec()));
        app.update_settings(|s| {
            s.ai.enabled = true;
            s.ai.panel_open = true;
            s.ai.fact_check = false;
            s.ai.study_as_crew = scene.given["crews"] == true;
            s.ai.active = Some(connection.id.clone());
            s.ai.connections = vec![connection];
        });
        let of = |ns: &[usize]| ns.iter().map(|n| cards[n - 1].id).collect::<Vec<CardId>>();
        let deck = Deck { main: of(&[1, 1, 1, 2, 2, 13, 4, 6]), extra: of(&[8]), side: Vec::new() };
        let now = library::now();
        let (id, name) = ("lantern-deck".to_string(), "Lanterns".to_string());
        let entry = DeckEntry { id: id.clone(), name, deck, created_at: now, updated_at: now, notes: String::new() };
        decks::put(app.library.as_deref().expect("a library"), &StoredDeck { entry, extended: None }).expect("kept");
        assert!(library::load(app, &id));
        // A night in Rust works on its deck's goals, which Kotlin never had, and `goals_tests` plays those. Where they cannot be read it
        // goes by its own plan, as Kotlin's does: that is what is held to Kotlin's here.
        root.create_dir("ai/goals").expect("made");
        let goals = format!(r#"{{"deckId":"{id}","version":{}}}"#, goals::VERSION + 1);
        root.write(&format!("ai/{}", goals::path(&id)), goals.as_bytes()).expect("kept");
        let secrets = Secrets::new(root.clone(), None);
        if priced {
            secrets.put(&secret_name("made-up"), "sk-planted-7f3a91c2").expect("kept");
        }
        let runs = talk::answers(&mut host.app, root.clone(), secrets, &Place::desk());
        if let Some(stall_ms) = scene.given["stall"].as_i64() {
            runs.crews().bound(CrewBounds { stall_ms, ..CrewBounds::default() });
        }
        let scene = Arc::clone(scene);
        let beside = list(&scene.given, "beside").iter().cloned().collect();
        Room {
            host,
            runs,
            root,
            _folder: folder,
            scene,
            questions: Vec::new(),
            rows: HashSet::new(),
            beside,
            stood: Arc::default(),
            due_at: None,
            courses: Arc::default(),
            reads: false,
        }
    }

    /// What is next beside the crew begun, once it is due.
    fn starts(&mut self) {
        let Some(next) = self.beside.front().cloned() else { return };
        let due = if next["over"] == true {
            self.is_still()
        } else {
            // By then the crew's own conversation goes by its answer, which is to wait.
            let waited = self.scene.waited.load(Ordering::Acquire);
            counted(&next["at"]).is_none_or(|(who, n)| self.scene.times(&who) >= n && waited)
        };
        // A moment after.
        if !due || self.due_at.get_or_insert_with(Instant::now).elapsed() < Duration::from_millis(400) {
            return;
        }
        self.due_at = None;
        self.beside.pop_front();
        let before = self.ai(|ai| ai.wrong().map(String::from));
        let before = self.scene.plain(&json!(before));
        match word(&next, "does") {
            does @ ("study" | "write") => {
                hands::teach(&mut self.host.app, Some(if does == "study" { MODE_STUDY } else { MODE_WRITE }));
                // Opened by no press, so the window is told to look again.
                self.host.set_window(1400, 2399, 1.0);
                self.host.set_window(1400, 2400, 1.0);
                self.press("ai:tune:intensity:0");
                self.press("ai:tune:start");
                let id = self.ai(|ai| ai.session().map(|s| s.id.clone())).filter(|id| *id != self.crew());
                let other = id.is_some();
                self.scene.beside.lock().unwrap().extend(id);
                self.stood.lock().unwrap().push(json!([does, other, before]));
            }
            "read" => {
                self.reads = true;
                self.host.app.with(|s: &mut Shootouts, app| s.choose_deck(app, Some("lantern-deck".into())));
            }
            "course" => self.studies_a_course(counted(&next["until"]).expect("until when")),
            other => panic!("nobody does {other}"),
        }
        self.scene.begun.fetch_add(1, Ordering::Release);
    }

    fn studies_a_course(&self, (who, n): (String, usize)) {
        let (crews, scene) = (self.runs.crews().clone(), Arc::clone(&self.scene));
        let (stood, courses) = (Arc::clone(&self.stood), Arc::clone(&self.courses));
        courses.fetch_add(1, Ordering::SeqCst);
        begun(move || {
            let profile = study_claims::profile("lantern-deck", "made-up");
            let waits = Arc::clone(&scene);
            let body = move |_: &CrewRun| {
                waits.waits(|| waits.times(&who) >= n);
                thread::sleep(Duration::from_millis(400));
                Ok(())
            };
            let claims = study_claims::study("lantern-deck");
            let ran = crews.study_task(("made-up", &profile), claims, "Study Made up", body, &Stop::new());
            let why = match ran {
                Studied::Ran => None,
                Studied::Refused(why) | Studied::Failed(why) => Some(why),
                Studied::Stopped => Some("stopped".to_string()),
            };
            stood.lock().unwrap().push(json!(["course", scene.plain(&json!(why))]));
            courses.fetch_sub(1, Ordering::SeqCst);
        });
    }

    /// Whether Shootout reads the deck, or is about to.
    fn reading(&mut self) -> bool {
        if self.reads && self.host.app.held::<Shootouts>().is_some_and(|s| s.stand.is_some()) {
            self.reads = false;
            self.host.app.with(|s: &mut Shootouts, app| s.ask_to_read(app));
        }
        let shows = |s: &Shootouts| s.is_reading();
        // Its answer is heard by its own page alone, which is not the one on show.
        self.reads || self.host.app.held::<Shootouts>().is_some_and(shows)
    }

    /// Whether the crew and the panel are at rest.
    fn is_still(&self) -> bool {
        let id = self.crew();
        !self.ai(AiState::running) && self.runs.crews().budgeted(&id).is_none() && self.stands().active().count() == 0
    }

    /// Until `done`, what the person is asked meanwhile answered as the scene says, no when it says nothing.
    fn settle(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let over = Instant::now() + Duration::from_mins(3);
        while Instant::now() < over {
            self.host.dispatch(Input::Tick);
            self.answers();
            if !self.scene.waited.load(Ordering::Acquire) && !self.crew().is_empty() {
                let log = self.runs.crews().of(&self.crew()).entries();
                self.scene.waited.store(log.iter().any(|e| e.kind == ROOT_WAITING), Ordering::Release);
            }
            if done(self) {
                return;
            }
            thread::sleep(Duration::from_millis(3));
        }
        let asked: Vec<_> =
            self.scene.asked.lock().unwrap().iter().map(|(who, all)| (who.clone(), all.len())).collect();
        let said = self.ai(|ai| (ai.wrong().map(String::from), ai.session().map(|s| s.turns.clone())));
        panic!("{}, {what}: never, after {asked:?} and {said:?}", self.scene.given["name"]);
    }

    fn ai<T>(&self, of: impl FnOnce(&AiState) -> T) -> T {
        of(self.host.app.held::<AiState>().expect("the panel"))
    }

    fn crew(&self) -> String {
        self.scene.crew.lock().unwrap().clone()
    }

    fn reply(&mut self, who: &str, title: &str, detail: &str) -> bool {
        let yes = self.scene.given["person"][self.questions.len()] == true;
        self.questions.push(json!([who, self.scene.text(title), self.scene.text(detail), yes]));
        yes
    }

    fn answers(&mut self) {
        let asked = self.ai(|ai| match ai.asked() {
            Some(Asked::Confirm { title, detail, .. }) => Some((title.clone(), detail.clone())),
            _ => None,
        });
        if let Some((title, detail)) = asked {
            let name = if self.reply("", &title, &detail) { "ai:yes" } else { "ai:no" };
            self.press(name);
        }
        for row in Engine::tray(&*self.runs) {
            if self.rows.insert(row.id.clone()) {
                let yes = self.reply(&row.who, &row.title, &row.detail);
                Engine::reply(&*self.runs, &row.id, yes);
            }
        }
    }

    /// What is called `name` pressed, as the pointer presses it.
    fn press(&mut self, name: &str) {
        let laid = self.host.lay_out().expect("a page");
        let r = laid.placed.press_at(name).unwrap_or_else(|| {
            let there: Vec<&str> = laid.placed.presses().iter().map(|(press, _)| press.name.as_str()).collect();
            panic!("no {name} in {}: {there:?}", self.scene.given["name"])
        });
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.host.dispatch(Input::Moved(x, y));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
    }

    /// The crew as its log folds, as the engine holds it.
    fn stands(&self) -> CrewSnapshot {
        self.runs.crews().settle();
        self.runs.crews().of(&self.crew()).snapshot()
    }

    fn rests(&mut self) {
        self.settle("at rest", |room| {
            room.starts();
            let reads = room.reading();
            room.beside.is_empty() && !reads && room.courses.load(Ordering::SeqCst) == 0 && room.is_still()
        });
        self.ticks(400);
    }

    fn ticks(&mut self, ms: u64) {
        let over = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < over {
            self.host.dispatch(Input::Tick);
            thread::sleep(Duration::from_millis(3));
        }
    }

    /// The logs of the crews beside this one, by what each is called.
    fn others(&self) -> Value {
        let own = self.crew();
        let mut out = serde_json::Map::new();
        let mut names = self.root.list("ai/crews").unwrap_or_default();
        names.sort();
        for name in names.into_iter().filter(|name| *name != own) {
            let log = self.log(&name);
            if !log.is_empty() {
                let said = said::Same::new(day(library::now()), Vec::new()).text(&self.scene.named(&name));
                out.insert(said, json!(log));
            }
        }
        Value::Object(out)
    }

    fn log(&self, crew: &str) -> BTreeMap<String, Vec<Value>> {
        let folder = format!("ai/crews/{crew}");
        let mut files: Vec<String> = walked(&self.root, &folder);
        files.retain(|f| f.rsplit('/').next().is_some_and(|name| name.starts_with("log-")));
        let mut out = BTreeMap::<String, Vec<CrewEntry>>::new();
        for file in files {
            let text = String::from_utf8(self.root.read(&file).expect("its log")).expect("text");
            for e in crew_log::read(&text).into_iter().filter(|e| e.kind != ALIVE) {
                out.entry(whose(&e)).or_default().push(e);
            }
        }
        // A Stop ends the root's wait and its run at once, and either is written first, which nothing reads: told here with the
        // run's end first.
        for all in out.values_mut() {
            for i in 1..all.len() {
                if all[i - 1].kind == ROOT_WOKE && all[i].kind == ROOT_IDLE {
                    all.swap(i - 1, i);
                }
            }
        }
        out.into_iter().map(|(who, all)| (who, all.iter().map(|e| self.line(e)).collect())).collect()
    }

    fn line(&self, e: &CrewEntry) -> Value {
        let mut line: Value = serde_json::from_str(&crew_log::line(e).expect("a line")).expect("JSON");
        let of = line.as_object_mut().expect("an object");
        of.remove("seq");
        of.remove("at");
        self.scene.plain(&line)
    }

    fn writes(&self) -> Value {
        let one = |w: neue_core::ai::crew::crew_review::CrewWrite| {
            json!([w.n, w.task, w.tool, w.resource, w.words, w.path, w.kind, w.state, w.why, w.outside])
        };
        self.scene.plain(&Engine::writes(&*self.runs, &self.crew()).into_iter().map(one).collect())
    }

    /// Ai's files but the traces and the crew's own log, which are told above.
    fn left(&self) -> Value {
        let mut names = said::Same::new(day(library::now()), Vec::new());
        let mut out = serde_json::Map::new();
        for file in walked(&self.root, "ai") {
            let name = file.rsplit('/').next().unwrap_or_default();
            if file.starts_with("ai/traces/")
                || file.starts_with("ai/goals/")
                || name == "goal.json"
                || name.starts_with("log-")
                || Path::new(name).extension().is_some_and(|e| e == "tmp")
            {
                continue;
            }
            let scene = word(&self.scene.given, "name");
            let of_report = REPORTED.contains(&scene) && REPORT_LEAVES.iter().any(|leaves| file.starts_with(leaves));
            if of_report || LEFT_HERE.contains(&(scene, &file)) {
                self.scene.left_out.lock().unwrap().insert(file);
                continue;
            }
            let text = String::from_utf8(self.root.read(&file).expect("a file")).expect("text");
            out.insert(names.text(&self.scene.named(&file)), self.scene.text(&text));
        }
        Value::Object(out)
    }
}

/// Every file under `folder` of `root`, by its path there, in their order.
fn walked(root: &DataRoot, folder: &str) -> Vec<String> {
    let whole = root.file_path(folder).expect("a path");
    let (mut out, mut into) = (Vec::new(), vec![(whole, folder.to_string())]);
    while let Some((at, name)) = into.pop() {
        for entry in std::fs::read_dir(&at).into_iter().flatten().flatten() {
            let name = format!("{name}/{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() { into.push((entry.path(), name)) } else { out.push(name) }
        }
    }
    out.sort();
    out
}

/// Whose line it is: a task's that it is from or for, else who wrote it.
fn whose(e: &CrewEntry) -> String {
    [&e.from, &e.to].into_iter().find(|w| w.starts_with('t')).unwrap_or(&e.from).clone()
}

fn usage(u: &Usage) -> Value {
    json!([u.input, u.output, u.cache_read, u.cache_write, u.cost_usd])
}

fn shown(scene: &Scene, s: &CrewSnapshot) -> Value {
    let tasks: Vec<Value> = s
        .tasks
        .iter()
        .map(|t| {
            json!({
                "id": t.id, "parent": t.parent, "role": t.role, "brief": t.brief, "steps": t.steps, "state": t.state.word(),
                "progress": t.progress, "spent": usage(&t.spent), "report": t.report, "why": t.why,
                "ended": t.ended_at.is_some(), "lane": t.lane, "model": t.model, "served": t.served, "part": t.part,
                "resumable": t.resumable, "waitingOn": t.waiting_on, "claims": t.claims, "waitingFor": t.waiting_for,
            })
        })
        .collect();
    scene.plain(&json!({
        "tasks": tasks, "spent": usage(&s.spent), "overrun": usage(&s.overrun), "limit": s.limit, "asking": s.asking,
        "unpriced": s.unpriced, "over": s.over, "why": s.over_why,
    }))
}

/// `ours` without the calls to a model that were cut off, which Kotlin writes nowhere (LATER 39): each line that says it is one of them
/// taken out of the log, and what it counts out of the sums. Whose they were.
fn without_cut_calls(ours: &mut Value) -> Vec<String> {
    let (mut cut, mut whose) = (Vec::new(), Vec::new());
    for (who, lines) in ours["log"].as_object_mut().expect("a log") {
        lines.as_array_mut().expect("its lines").retain(|line| {
            let is = line["kind"] == crew_log::SPENT && line["text"] == RECKONED;
            if is {
                cut.push((who.clone(), line.clone()));
                whose.push(who.clone());
            }
            !is
        });
    }
    let less = |sum: &mut Value, line: &Value| {
        for (at, name) in ["input", "output", "cacheRead", "cacheWrite", "costUsd"].iter().enumerate() {
            if let Some(of) = line[*name].as_i64() {
                sum[at] = json!(sum[at].as_i64().expect("a number") - of);
            } else {
                assert!(line[*name].is_null(), "a cost, where nothing here has a price: {line}");
            }
        }
    };
    for (who, line) in &cut {
        for shown in ["crew", "again"] {
            let Some(crew) = ours.get_mut(shown) else { continue };
            less(&mut crew["spent"], line);
            for task in crew["tasks"].as_array_mut().expect("tasks").iter_mut().filter(|t| t["id"] == who.as_str()) {
                less(&mut task["spent"], line);
            }
        }
    }
    whose
}

/// `ai/` of one folder put in another, as it stands.
fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for entry in std::fs::read_dir(from).expect("a folder").flatten() {
        let (at, into) = (entry.path(), to.join(entry.file_name()));
        if at.is_dir() {
            copied(&at, &into);
        } else {
            std::fs::copy(&at, &into).expect("a copy");
        }
    }
}

/// What a scene came to, and what of this app's alone was left out of it.
fn played(given: &Value, cards: &[neue_core::model::card::Card]) -> (Value, BTreeSet<String>) {
    let scene = Arc::new(Scene {
        given: given.clone(),
        day: day(library::now()),
        asked: Mutex::default(),
        crew: Mutex::default(),
        beside: Mutex::default(),
        begun: AtomicUsize::default(),
        waited: AtomicBool::new(false),
        cut: AtomicBool::new(false),
        over: AtomicBool::new(false),
        left_out: Mutex::default(),
    });
    let at = scene.server();
    let mut room = Room::opens(&scene, &at, cards, None);
    let profile: RunProfile = said::stored(&given["profile"].to_string());
    if room.beside.front().is_some_and(|next| next["at"].is_null() && next["over"].is_null()) {
        room.settle("a course begun", |room| {
            room.starts();
            room.courses.load(Ordering::SeqCst) > 0
        });
        room.ticks(400);
    }
    let (window, brief) = (room.runs.window().clone(), word(given, "brief").to_string());
    begun(move || window.begin(&brief, &profile).expect("begun"));
    room.settle("begun", |room| {
        let id = room.ai(|ai| ai.session().filter(|s| !s.turns.is_empty()).map(|s| s.id.clone()));
        id.map(|id| *room.scene.crew.lock().unwrap() = id).is_some()
    });
    // The folder it is opened over again, and the app closed there.
    let (mut kept, mut closed) = (None, None);
    if !given["cut"].is_null() {
        room.settle("cut", |room| room.scene.cut.load(Ordering::Acquire));
        room.ticks(1_500);
        // The app is closed as it stands, and opened again over what it had written by then.
        let again = DataRoot::scratch().expect("a folder");
        copied(&room.root.file_path("ai").expect("a path"), &again.root().file_path("ai").expect("a path"));
        let mut opened = Room::opens(&scene, &at, cards, Some(again.root()));
        opened.questions = std::mem::take(&mut room.questions);
        kept = Some(again);
        closed = Some(std::mem::replace(&mut room, opened));
        // Its conversation is opened by the person: at once, or once its agents have ended.
        let first = given["opened"] == "at once";
        if first {
            opens_talk(&mut room);
        }
        room.runs.launch(false);
        room.settle("taken up", |room| {
            let id = room.crew();
            Engine::shown(&*room.runs, &id)
                .is_some_and(|s| !s.tasks.is_empty() && s.tasks.iter().all(|t| t.state == TaskState::Done))
        });
        if !first {
            opens_talk(&mut room);
        }
        // Longer than the moment before a cue.
        room.ticks(2_500);
    }
    room.rests();
    let (plan, problem) = room.ai(|ai| (ai.plan().to_vec(), ai.wrong().map(String::from)));
    let mut out = json!({
        "name": given["name"], "asked": *scene.asked.lock().unwrap(), "log": room.log(&room.crew()), "crew": shown(&scene, &room.stands()),
        "asks": room.questions, "plan": scene.plain(&json!(plan)), "problem": scene.plain(&json!(problem)),
        "writes": room.writes(),
    });
    if !given["beside"].is_null() {
        out["beside"] = Value::Array(room.stood.lock().unwrap().clone());
        out["others"] = room.others();
    }
    let mut then = Vec::new();
    for t in list(given, "then") {
        let n = i32::try_from(t[1].as_i64().expect("a number")).expect("a number");
        let id = room.crew();
        let said = if t[0] == "keep" { Engine::keep(&*room.runs, &id, n) } else { Engine::undo(&*room.runs, &id, n) };
        then.push(json!([t[0], t[1], scene.plain(&json!(said.err())), room.writes()]));
    }
    if !then.is_empty() {
        out["then"] = Value::Array(then);
    }
    room.ticks(400);
    if given["again"] == true {
        let mut again = Room::opens(&scene, &at, cards, Some(&room.root.clone()));
        opens_talk(&mut again);
        again.ticks(300);
        out["again"] = shown(&scene, &again.stands());
    }
    out["left"] = room.left();
    scene.over.store(true, Ordering::Release);
    drop((closed, kept));
    let left_out = std::mem::take(&mut *scene.left_out.lock().unwrap());
    (out, left_out)
}

/// The crew's conversation put in the panel, as the person opens it.
fn opens_talk(room: &mut Room) {
    let session = Talks::new(room.root.clone()).stored(&room.crew()).expect("its conversation");
    room.host.app.with(|ai: &mut AiState, _| ai.show(Some(session)));
    room.host.dispatch(Input::Tick);
}

/// Where `ours` is not `theirs`, each place once.
fn differs(at: &str, theirs: &Value, ours: &Value, out: &mut Vec<String>) {
    match (theirs, ours) {
        (Value::Object(a), Value::Object(b)) => {
            let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for k in keys {
                differs(&format!("{at}/{k}"), a.get(k).unwrap_or(&Value::Null), b.get(k).unwrap_or(&Value::Null), out);
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            for i in 0..a.len().max(b.len()) {
                let one = |of: &[Value]| of.get(i).cloned().unwrap_or(json!("(nothing)"));
                differs(&format!("{at}[{i}]"), &one(a), &one(b), out);
            }
        }
        (Value::Number(a), Value::Number(b)) if a.as_f64() == b.as_f64() => {}
        _ if theirs == ours => {}
        _ => out.push(format!("{at}\n  Kotlin: {theirs}\n  here:   {ours}")),
    }
}

/// `theirs` with what differs as `ours` has it, and nothing else of it touched: a number that is the same stays as it is spelt.
fn anew(theirs: &Value, ours: &Value) -> Value {
    let mut wrong = Vec::new();
    differs("", theirs, ours, &mut wrong);
    if wrong.is_empty() {
        return theirs.clone();
    }
    match (theirs, ours) {
        (Value::Object(a), Value::Object(b)) => {
            let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            let of = |k: &String| match (a.get(k), b.get(k)) {
                (None, Some(Value::Null)) => None,
                (Some(was), is) if is.is_some() || was.is_null() => Some(anew(was, is.unwrap_or(&Value::Null))),
                (_, is) => is.cloned(),
            };
            keys.into_iter().filter_map(|k| Some((k.clone(), of(k)?))).collect()
        }
        (Value::Array(a), Value::Array(b)) => {
            b.iter().enumerate().map(|(i, is)| a.get(i).map_or_else(|| is.clone(), |was| anew(was, is))).collect()
        }
        _ => ours.clone(),
    }
}

/// `value` as Kotlin writes it: on one line, and a number with a point in Kotlin's spelling.
fn spelt(value: &Value) -> String {
    match value {
        Value::Number(n) if n.is_f64() => kotlin::double_to_string(n.as_f64().expect("a number")),
        Value::Array(all) => format!("[{}]", all.iter().map(spelt).collect::<Vec<_>>().join(",")),
        Value::Object(all) => format!("{{{}}}", named(all, ",", spelt)),
        other => other.to_string(),
    }
}

fn named(all: &serde_json::Map<String, Value>, between: &str, as_is: impl Fn(&Value) -> String) -> String {
    // By their names, but for a text's sum, which stands before its length.
    let (sums, rest): (Vec<_>, Vec<_>) = all.iter().partition(|(k, _)| *k == "sha256");
    let said = sums.into_iter().chain(rest).map(|(k, v)| format!("{}:{}", json!(k), as_is(v)));
    said.collect::<Vec<_>>().join(between)
}

/// A scene as it stands in the file: a request, a line of a log and a file each on a line of its own.
fn laid(scene: &Value) -> String {
    let lines = |all: &Value| {
        let all: Vec<String> = all.as_array().expect("a list").iter().map(spelt).collect();
        format!("[\n{}\n]", all.join(",\n"))
    };
    let fields = |of: &Value, as_is: &dyn Fn(&Value) -> String| {
        format!("{{\n{}\n}}", named(of.as_object().expect("named"), ",\n", as_is))
    };
    let order = [
        "name", "asked", "log", "crew", "asks", "plan", "problem", "writes", "beside", "others", "then", "again",
        "left",
    ];
    let all = scene.as_object().expect("a scene");
    assert!(all.keys().all(|key| order.contains(&key.as_str())), "one of {:?} has no place", all.keys());
    let said = order.into_iter().filter_map(|key| {
        let of = all.get(key)?;
        let of = match key {
            "asked" | "log" => fields(of, &lines),
            "others" | "left" => fields(of, &spelt),
            "then" => lines(of),
            _ => spelt(of),
        };
        Some(format!("\"{key}\":{of}"))
    });
    format!("{{{}}}", said.collect::<Vec<_>>().join(",\n"))
}

/// The file with `scenes` in it, and the rest of it as it is.
fn written(text: &str, scenes: &[Value]) -> String {
    let (head, _) = text.split_once("\n\"scenes\":[\n").expect("its scenes");
    format!("{head}\n\"scenes\":[\n{}\n]}}\n", scenes.iter().map(laid).collect::<Vec<_>>().join(",\n"))
}

/// A question's place in Settings, whose name Kotlin's Settings no longer has (B950), said as Kotlin says it. Whether one was.
fn places_as_kotlin_names_them(ours: &mut Value) -> bool {
    let mut met = false;
    for ask in ours["asks"].as_array_mut().into_iter().flatten() {
        for words in ask.as_array_mut().into_iter().flatten() {
            let Some(said) = words.as_str() else { continue };
            let kotlins = said.replace("Assistant \u{203a} Permissions.", "Ai.");
            if kotlins != said {
                met = true;
                *words = json!(kotlins);
            }
        }
    }
    met
}

/// The scenes in which a call is cut off, and whose.
const CUT_OFF: [&str; 4] = [
    "one that stalls beside one that ends: t1",
    "cut off in the night, its conversation opened at once: t2",
    "cut off in the night, its conversation opened after its agents ended: t2",
    "how else an agent ends: t5",
];

#[test]
fn whole_crews_run_as_kotlin_ran_them() {
    let read = |file: &Path| std::fs::read_to_string(file).expect("the fixture");
    let given: Value = serde_json::from_str(&read(&Path::new(FIXTURES).join("scripts.json"))).expect("JSON");
    let file = answers::tidy(&Path::new(FIXTURES).join("played.json"));
    let text = read(&answers::kept(&file));
    let kept: Value = serde_json::from_str(&text).expect("JSON");
    let mut scenes = list(&kept, "scenes").to_vec();
    let same = written(&text, &scenes);
    let other = text.split('\n').zip(same.split('\n')).find(|(was, now)| was != now);
    assert!(same == text, "written otherwise than it is kept: {other:#?}");
    let cards: Vec<_> = list(&kept, "cards").iter().map(said::card).collect();
    let only = std::env::var("NEUE_CREWS_ONLY").unwrap_or_default();
    let (mut wrong, mut otherwise) = (Vec::new(), Vec::new());
    let mut here = BTreeSet::new();
    let (mut seen, mut cut_off, mut placed) = (0, Vec::new(), false);
    for scene in list(&given, "scenes").iter().filter(|s| word(s, "name").contains(&only)) {
        // One that nobody has played yet stands at the end.
        let at = scenes.iter().position(|s| s["name"] == scene["name"]).unwrap_or(scenes.len());
        let (mut ours, left_out) = played(scene, &cards);
        let cut = without_cut_calls(&mut ours);
        placed |= places_as_kotlin_names_them(&mut ours);
        if !cut.is_empty() {
            cut_off.push(format!("{}: {}", word(scene, "name"), cut.join(" ")));
        }
        let of_scene: Vec<&str> =
            LEFT_HERE.iter().filter(|(name, _)| *name == word(scene, "name")).map(|(_, file)| *file).collect();
        for file in of_scene.iter().filter(|file| !left_out.contains(**file)) {
            wrong.push(format!("{}: {file} is left out by name and is not there", word(scene, "name")));
        }
        for leaves in REPORT_LEAVES.iter().filter(|_| REPORTED.contains(&word(scene, "name"))) {
            if !left_out.iter().any(|file| file.starts_with(leaves)) {
                wrong.push(format!("{}: its report left no {leaves}", word(scene, "name")));
            }
        }
        here.extend(left_out);
        let theirs = scenes.get(at).unwrap_or(&Value::Null);
        differs(word(scene, "name"), theirs, &ours, &mut otherwise);
        let now = anew(theirs, &ours);
        scenes.splice(at..scenes.len().min(at + 1), [now]);
        seen += 1;
    }
    assert!(seen > 0, "nothing was played");
    assert!(
        only.is_empty().then_some(&cut_off).is_none_or(|all| *all == CUT_OFF),
        "calls cut off elsewhere: {cut_off:#?}"
    );
    // What is left out by name is there to be: an allowance nothing needs is taken out.
    if only.is_empty() {
        assert!(placed, "no question sends to a place of Settings any more");
        for name in only_here::TOOLS.iter().chain(only_here::SAID.iter().map(|(ours, _)| ours)) {
            assert!(here.contains(*name), "nothing says {name:?} any more");
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    if !otherwise.is_empty()
        && answers::write(&file, &answers::kotlin_s("ai/crew/CrewFixtureTest.kt"), written(&text, &scenes).as_bytes())
    {
        return;
    }
    assert!(
        otherwise.is_empty(),
        "{} places are not what is kept in fixtures/crews/played.json, as \"Kotlin\" (NEUE_ANSWERS_WRITE=1 writes them):\n{}",
        otherwise.len(),
        otherwise.join("\n")
    );
}
