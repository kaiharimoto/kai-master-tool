//! The harness lab from end to end, as Kotlin's app ran it (`fixtures/lab/`, written by `LabFixtureTest`): the same made-up
//! trials and the same made-up model, and the same words sent to it, the same answers from the lab, and the same files left in
//! the lab's folder and in Ai's.

#[allow(dead_code)] // The played crews read more of it.
#[path = "../../neue-ai/tests/common/only_here.rs"]
mod only_here;

use neue_pages_common as common;

use std::collections::BTreeMap;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::answers;
use common::said::*;
use common::window::Window;
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Part, Role, StopReason, Text, ToolUse, Usage};
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, WebSurface};
use neue_core::ai::eval::eval_sets;
use neue_core::ai::held::{HeldBackend, Standing};
use neue_core::ai::lab::lab_judge::Pick;
use neue_core::ai::lab::lab_log::VariantDecision;
use neue_core::ai::lab::lab_trial::LabPaths;
use neue_core::ai::queued::Queued;
use neue_core::ai::report::book::guide_book;
use neue_core::json;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Typed};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::exams::{self, Examines, Exams, Sitting, Told};
use neue_pages::builder::Form;
use neue_pages::lab::{self, Labs};
use neue_pages::library::{self, day};
use neue_pages::shell::{App, Held};
use neue_pages::study::halt::Halt;
use neue_pages::study::ways::{Model, Wanted, Ways};
use neue_pages::tools::Host;
use neue_pages::webs::Webs;
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;
use serde_json::{Value, json};

const DECK: &str = "lantern-deck";

/// What holds when it was run, said the same: how long a call took, a reading's minutes, the day of the week.
fn plainly(raw: &str) -> String {
    let mut out = String::new();
    let took = "\"ms\": ";
    for (i, part) in raw.split(took).enumerate() {
        let rest = part.trim_start_matches(|c: char| c.is_ascii_digit());
        out += &if i == 0 { part.to_string() } else { format!("{took}0{rest}") };
    }
    while let Some(at) = out.find("\"name\": \"minutes\"") {
        let (from, to) = (out[..at].rfind('{').expect("begun"), at + out[at..].find('}').expect("ended") + 1);
        out.replace_range(from..to, "<minutes>");
    }
    ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
        .iter()
        .fold(out, |t, day| t.replace(&format!("({day})"), "(<weekday>)"))
}

/// A scene as it is played: its model, and what was sent to it.
struct Scene {
    given: Value,
    log: Mutex<Vec<Value>>,
    same: Mutex<Same>,
    begun: AtomicUsize,
    asked: AtomicUsize,
    /// Where the trial under way is stopped, or another of Ai's runs begins.
    at: Mutex<Option<usize>>,
    /// It says a word before the rest of its answer.
    speaks: AtomicBool,
    /// The app's settings as they stand.
    standing: Mutex<Standing>,
}

#[derive(Clone)]
struct Played(Arc<Scene>);

impl Scene {
    fn text(&self, raw: &str) -> Value {
        plain(&mut self.same.lock().unwrap(), &Value::String(plainly(raw)))
    }

    fn note(&self, what: &str, of: &Value) {
        let mut line = of.as_object().cloned().expect("fields");
        line.insert("did".into(), what.into());
        self.log.lock().unwrap().push(Value::Object(line));
    }
}

impl Ways for Played {
    fn missing(&self, _: &str) -> Option<String> {
        None
    }

    fn launch(
        &self,
        _: &DataRoot,
        _: &str,
        _: &str,
        _: &neue_pages::study::halt::Halt,
    ) -> Result<Box<dyn WebSurface>, Fault> {
        Err(Fault::Said("no browser here".into()))
    }

    fn model(&self, wanted: Wanted) -> Result<Model, String> {
        let talk = self.0.begun.fetch_add(1, Ordering::SeqCst);
        let by = (wanted.connection.id.clone(), wanted.sends_effort);
        let model = Scripted { scene: Arc::clone(&self.0), by, talk, halt: wanted.halt };
        // Held to the person's settings, as every model of the app's is.
        let backend = Box::new(HeldBackend::held_to(model, &wanted.connection, &self.0.standing.lock().unwrap()));
        Ok(Model { backend, budget: 1, trace: Box::new(|_| {}), held: Box::new(()) })
    }

    fn deaf(&self, _: &str) -> Option<String> {
        None
    }

    fn transcribe(&self, _: &[u8], _: &str, _: f64, _: &Halt) -> Result<Vec<Line>, String> {
        Err("nothing listens".into())
    }

    fn event(&self, _: &str) {}

    fn now(&self) -> i64 {
        library::now()
    }

    fn chance(&self) -> f64 {
        0.5
    }
}

/// `trials.json`'s model: one conversation after another, each answered by how far it is.
struct Scripted {
    scene: Arc<Scene>,
    by: (String, bool),
    talk: usize,
    halt: Halt,
}

fn part(p: &Part) -> String {
    match p {
        Part::Text(t) => format!("text {}", t.text),
        Part::Context(t) => format!("context {}", t.text),
        Part::ToolUse(u) => {
            format!("use {} {} {}", u.id, u.name, json::to_text(&json::Element::Object(u.input.clone())))
        }
        Part::ToolResult(r) => format!("result {} {} {} {}\n{}", r.id, r.name, r.is_error, r.summary, r.content),
        _ => String::new(),
    }
}

impl ModelBackend for Scripted {
    fn runs_own_loop(&self) -> bool {
        false
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let scene = &self.scene;
        let its = &scene.given["talks"][self.talk];
        assert!(its.is_object(), "no talk {}", self.talk + 1);
        let round = request.history.iter().filter(|t| t.role == Role::Assistant).count();
        let turn = |t: &ChatTurn| {
            let role = if t.role == Role::User { "USER" } else { "ASSISTANT" };
            format!("{role}\n{}", t.parts.iter().map(part).collect::<Vec<_>>().join("\n"))
        };
        let history: Vec<String> = request.history.iter().map(turn).collect();
        let kotlins = request.tools.iter().filter(|t| !only_here::TOOLS.contains(&t.name.as_str()));
        let tools: Vec<String> = kotlins.map(|t| format!("{}: {}", t.name, t.description)).collect();
        let by = format!("{} {} {} {}", self.by.0, request.model, request.effort, self.by.1);
        scene.note(
            "asked",
            &json!({
                "talk": self.talk + 1, "by": by, "system": scene.text(&request.system),
                "history": scene.text(&history.join("\n")), "tools": scene.text(&tools.join("\n")),
            }),
        );
        let n = scene.asked.fetch_add(1, Ordering::SeqCst) + 1;
        while *scene.at.lock().unwrap() == Some(n) {
            std::thread::yield_now();
        }
        if self.halt.stopped() {
            return ControlFlow::Break(());
        }
        if scene.speaks.load(Ordering::SeqCst) {
            emit(BackendEvent::TextDelta("So. ".into()))?;
        }
        let of = |n: usize| its["usage"][n].as_i64().unwrap_or([100, 10, 0][n]);
        let usage = Some(Usage { input: of(0), output: of(1), cache_read: of(2), ..Usage::default() });
        if let Some(why) = its["fail"].as_str() {
            return emit(BackendEvent::Failed { message: why.into(), auth: false, retryable: false });
        }
        let calls = its["rounds"][round].as_array().cloned().unwrap_or_default();
        // What a rewrite is written with is what its reading was told.
        let told = history.join("\n");
        let base =
            told.rsplit_once(r#","base":""#).and_then(|(_, t)| t.split('"').next()).unwrap_or_default().to_string();
        let used = |(i, c): (usize, &Value)| {
            let (id, name) = (format!("call_{round}_{i}"), text(c, "name").into());
            let input = object(&c["input"].to_string().replace("<base>", &base));
            Part::ToolUse(ToolUse { id, name, input, extra: None, extra_from: String::new() })
        };
        let (stop, parts) = if calls.is_empty() {
            (StopReason::End, vec![Part::Text(Text { text: text(its, "say").into() })])
        } else {
            (StopReason::ToolUse, calls.iter().enumerate().map(used).collect())
        };
        let turn = Some(ChatTurn::new(Role::Assistant, parts, 0));
        emit(BackendEvent::Finished { stop, turn, usage, text: String::new(), served: text(its, "served").into() })
    }
}

fn codes_of(cards: &CardIndex, ns: &[usize]) -> Vec<neue_core::model::card::CardId> {
    ns.iter().map(|n| cards.cards()[n - 1].id).collect()
}

fn keeps(app: &App, id: &str, name: &str, deck: Deck) {
    let at = library::now();
    let entry =
        DeckEntry { id: id.into(), name: name.into(), deck, created_at: at, updated_at: at, notes: String::new() };
    decks::put(app.library.as_deref().unwrap(), &StoredDeck { entry, extended: None }).expect("kept");
}

fn lanterns(cards: &CardIndex, main: &[usize]) -> Deck {
    Deck { main: codes_of(cards, main), extra: codes_of(cards, &[8]), side: codes_of(cards, &[7]) }
}

/// The app with one scene's decks, settings and files.
fn opens(cards: &CardIndex, played: &Played) -> Window {
    let given = &played.0.given;
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    let app = &mut w.hands.app;
    *played.0.standing.lock().unwrap() = app.ai_now.clone();
    app.builder.cards = Arc::new(CardIndex::build(cards.cards().to_vec()));
    app.builder.today = day(library::now());
    keeps(app, DECK, "Lanterns", lanterns(cards, &[1, 1, 1, 2, 2, 13, 6]));
    let (main, extra) = (codes_of(cards, &[4, 7, 7, 5]), codes_of(cards, &[9]));
    keeps(app, "tide-deck", "Tide", Deck { main, extra, side: Vec::new() });
    if given["web"] == true {
        let webs = r#"{"webs":[{"id":"web-1","name":"The regional","entries":[{"deckId":"lantern-deck","mine":true},{"deckId":"tide-deck","share":20}]}]}"#;
        prefs::save_webs(app.library.as_deref().unwrap(), &stored(webs)).expect("kept");
        app.with(|webs: &mut Webs, app| *webs = Held::make(app));
    }
    app.update_settings(|s| {
        s.ai = stored(&given["ai"].to_string());
        if !given["lab"].is_null() {
            s.lab = stored(&given["lab"].to_string());
        }
    });
    assert!(library::load(app, DECK));
    puts(app, &given["files"]);
    lab::opened_by(app, Arc::new(played.clone()));
    w
}

fn puts(app: &App, files: &Value) {
    let root = app.folder.clone().expect("a folder");
    for (path, said) in files.as_object().into_iter().flatten() {
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        root.write(path, said.as_str().expect("text").as_bytes()).expect("written");
    }
}

fn labs<T>(w: &mut Window, does: impl FnOnce(&mut Labs, &mut App) -> T) -> T {
    w.hands.app.with(does)
}

fn settle(w: &mut Window, played: &Played, done: impl Fn(&mut Window) -> bool) {
    let begun = Instant::now();
    loop {
        w.settled();
        if done(w) {
            return;
        }
        std::thread::yield_now();
        if begun.elapsed() > Duration::from_mins(1) {
            let log = played.0.log.lock().unwrap();
            let last: Vec<String> =
                log.iter().rev().take(4).map(|l| l.to_string().chars().take(500).collect()).collect();
            panic!("{} never came to rest:\n{}", played.0.given["name"], last.join("\n"));
        }
    }
}

fn encoded<T: Typed>(value: &T) -> String {
    kotlinx::encode(value, &LabPaths::JSON).expect("written")
}

fn busy(app: &mut App, runs: bool) {
    let connection = app.settings().ai.connections[0].clone();
    app.with(|host: &mut Host, _| host.talk.run_connection = runs.then_some(connection));
}

/// One thing asked of the lab: what it said, or none.
#[allow(clippy::too_many_lines)] // One arm for each thing that is asked.
fn does(w: &mut Window, cards: &CardIndex, played: &Played, step: &Value) -> Option<String> {
    let key = asked(step);
    let value = &step[key];
    let one = value.as_str().unwrap_or_default();
    let word = |n: usize| value[n].as_str();
    let int = |n: usize| i32::try_from(value[n].as_i64().expect("a number")).expect("a number");
    let run = |n: usize| word(n).expect("a run").to_string();
    labs(w, |labs, app| match key {
        "variant" => Some(match labs.save_variant(app, one) {
            Ok(v) => format!("kept {}", v.id),
            // The reader's own words for what is no JSON differ.
            Err(why) if why.starts_with("The variant did not read") => "refused: The variant did not read".into(),
            Err(why) => format!("refused: {why}"),
        }),
        "make" => {
            let made = labs.make(app, &stored(&value.to_string()));
            Some(made.map_or_else(|why| format!("refused: {why}"), |plan| encoded(&plan)))
        }
        "start" => {
            let n = played.0.asked.load(Ordering::SeqCst);
            *played.0.at.lock().unwrap() = step["at"].as_u64().map(|at| n + usize::try_from(at).expect("a count"));
            labs.start(app, one).err()
        }
        "lab" => {
            Labs::set_budget(app, &stored(&value.to_string()));
            None
        }
        "busy" => {
            busy(app, value == true);
            None
        }
        "unplug" => {
            app.update_settings(|s| s.ai.connections.retain(|c| c.id != one));
            None
        }
        "put" => {
            puts(app, value);
            None
        }
        "deck" => {
            let main: Vec<usize> = value.as_array().unwrap().iter().map(|n| n.as_u64().unwrap() as usize).collect();
            keeps(app, DECK, "Lanterns", lanterns(cards, &main));
            None
        }
        "edit" => {
            let (root, path) = (app.folder.clone().unwrap(), format!("ai/{}", guide_book::path(DECK)));
            let read = String::from_utf8(root.read(&path).expect("read")).expect("text");
            let mut book = guide_book::read(Some(&read)).expect("a book");
            let its = book.chapters.iter_mut().find(|c| Some(c.title.as_str()) == word(0)).expect("a chapter");
            its.summary = run(1);
            root.write(&path, guide_book::write(&book).expect("written").as_bytes()).expect("written");
            None
        }
        "runs" => {
            let line = |(r, m): &(
                neue_core::ai::lab::lab_trial::RunRecord,
                Option<neue_core::ai::lab::guide_measures::GuideMeasures>,
            )| {
                let cents = r.cents.map_or("null".into(), kotlin::double_to_string);
                let words = m.as_ref().map_or("null".into(), |m| m.words.to_string());
                format!("{} {} {} {} {} {cents} {words}", r.seq, r.arm, r.end, r.why, r.rounds)
            };
            Some(labs.made(one).iter().map(line).collect::<Vec<_>>().join("\n"))
        }
        "reading" => labs.reading(one).map(|r| encoded(&r)),
        "status" => Some(labs.status(app)),
        "seen" => {
            labs.seen(one);
            None
        }
        "next" => labs.operator_next(one).map(|ask| {
            let d = &ask.deck;
            let list = |all: &[String]| format!("[{}]", all.join(", "));
            let deck = format!("Deck(main={}, extra={}, side={})", list(&d.main), list(&d.extra), list(&d.side));
            format!("{}, {}\n{}\n=====\n{}\n{deck}", ask.pair, ask.ask, ask.left, ask.right)
        }),
        "verdict" => {
            let said = (word(3).expect("a word"), word(4).expect("a word"));
            labs.operator_verdict(&run(0), (int(1), int(2)), said, word(5).expect("why")).err()
        }
        "picks" => {
            let line = |p: &Pick| format!("{} {} {}", p.pair, p.left, p.right);
            Some(labs.to_pick(one).iter().map(line).collect::<Vec<_>>().join("\n"))
        }
        "pick" => {
            let pair = int(1);
            let runs: Vec<(String, String)> = labs
                .made(&run(0))
                .into_iter()
                .filter(|(r, _)| r.pair == pair)
                .map(|(r, _)| (r.arm.clone(), format!("{:0>2}-{}", r.seq.to_string(), r.arm)))
                .collect();
            let of = |arm: Option<&str>| {
                arm.map(|arm| runs.iter().find(|(a, _)| a == arm).map(|(_, r)| r.clone()).expect("a run"))
            };
            let (left, right) = (runs[0].1.clone(), runs[1].1.clone());
            let why = word(4).expect("why").to_string();
            let pick = Pick { pair, left, right, chosen: of(word(2)), why, at: 0, reads: of(word(3)) };
            labs.pick(&run(0), &pick).err()
        }
        "decide" => {
            let of = |key: &str| text(value, key).to_string();
            let d = VariantDecision {
                at: 0,
                variant: of("variant"),
                decision: of("decision"),
                trial: of("trial"),
                evidence: of("evidence"),
                by: of("by"),
                kai_picked: false,
            };
            labs.decide(&d).err()
        }
        "adoptable" => {
            let all = labs.adoptable(&run(0), &run(1));
            Some(all.iter().map(|c| format!("{}: {}", c.title, c.summary)).collect::<Vec<_>>().join("\n"))
        }
        "keep" => {
            let its = usize::try_from(int(2)).expect("a place");
            let id = labs.adoptable(&run(0), &run(1)).get(its).map_or("none".into(), |c| c.id.clone());
            labs.keep_draft(app, &run(0), &run(1), &id).err()
        }
        "undo" => labs.undo_draft(app, &run(0), &run(1), &run(2)).err(),
        other => panic!("nothing does {other}"),
    })
}

/// What a step asks: the one of its keys that is no more than how.
fn asked(step: &Value) -> &str {
    let keys = step.as_object().expect("a step").keys();
    keys.map(String::as_str).find(|k| !["at", "does"].contains(k)).expect("one thing asked")
}

fn new_same() -> Same {
    Same::new(day(library::now()), Vec::new())
}

/// Every file of the lab's and of Ai's, said the same on every run.
fn left(app: &App) -> BTreeMap<String, Value> {
    let root = app.folder.clone().expect("a folder");
    let all = ["ai", "lab"].into_iter().flat_map(|at| root.files(at).expect("listed"));
    let said = |file: &String| {
        let mut read = String::from_utf8(root.read(file).expect("read")).expect("text");
        // A trial keeps the names of the tools it began with, one a line.
        for name in only_here::TOOLS.iter().filter(|_| file.ends_with("/snapshot.json")) {
            read = read.replacen(&format!(",\n        \"{name}\""), "", 1);
        }
        plain(&mut new_same(), &Value::String(plainly(&read)))
    };
    all.filter(|f| !f.starts_with("ai/traces/")).map(|f| (f.clone(), said(&f))).collect()
}

fn kept(name: &str) -> std::path::PathBuf {
    answers::repository().join("fixtures/lab").join(name)
}

fn fixture(name: &str) -> Value {
    let path = kept(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    serde_json::from_str(&text).expect("JSON")
}

fn scene(given: &Value) -> Played {
    Played(Arc::new(Scene {
        given: given.clone(),
        log: Mutex::default(),
        same: Mutex::new(new_same()),
        begun: AtomicUsize::new(0),
        asked: AtomicUsize::new(0),
        at: Mutex::new(None),
        speaks: AtomicBool::default(),
        standing: Mutex::default(),
    }))
}

/// A scene played, or nothing where a midnight fell into it: what a day has spent is counted by the day (B1450).
fn play(cards: &CardIndex, given: &Value, kotlin: &[Value]) -> Option<(Vec<Value>, BTreeMap<String, Value>)> {
    let begun = day(library::now());
    let played = scene(given);
    let mut w = opens(cards, &played);
    let mut held = 0;
    for step in given["steps"].as_array().expect("steps") {
        let said = does(&mut w, cards, &played, step);
        if asked(step) == "start" && said.is_none() {
            settle(&mut w, &played, |_| {
                let at = *played.0.at.lock().unwrap();
                step["does"].is_null() || at.is_some_and(|at| played.0.asked.load(Ordering::SeqCst) >= at)
            });
            match step["does"].as_str() {
                Some("stop") => {
                    labs(&mut w, |l, _| l.stop());
                    // B1142: its model has not let go yet, so nothing may begin beside it.
                    let (begun, trial) = (played.0.begun.load(Ordering::SeqCst), text(step, "start"));
                    let again = labs(&mut w, |l, app| l.start(app, trial));
                    assert!(again.is_err_and(|why| why.contains("still being written")));
                    assert_eq!(played.0.begun.load(Ordering::SeqCst), begun, "one run at a time");
                }
                Some(_) => busy(&mut w.hands.app, true),
                None => {}
            }
            *played.0.at.lock().unwrap() = None;
            settle(&mut w, &played, |w| !labs(w, |l, _| l.runs()));
        }
        let last = labs(&mut w, |l, _| l.said());
        let said = said.map_or(Value::Null, |s| played.0.text(&s));
        let last = played.0.text(&last);
        played.0.note(asked(step), &json!({ "said": said, "last": last }));
        if day(library::now()) != begun {
            return None;
        }
        let log = played.0.log.lock().unwrap();
        let ours_to_say = if answers::writing() { 0 } else { log.len() };
        for (n, (ours, its)) in log.iter().zip(kotlin).enumerate().take(ours_to_say).skip(held) {
            assert_eq!(ours, its, "{}, line {}", given["name"], n + 1);
        }
        held = log.len();
    }
    let log = std::mem::take(&mut *played.0.log.lock().unwrap());
    let left = left(&w.hands.app);
    (day(library::now()) == begun).then_some((log, left))
}

#[test]
fn a_trial_is_run_as_kotlin_ran_it() {
    let (given, was) = (fixture("trials.json"), fixture("played.json"));
    let cards = CardIndex::build(was["cards"].as_array().expect("cards").iter().map(card).collect());
    let only = std::env::var("NEUE_LAB_ONLY").ok();
    let mut now = Vec::new();
    for scene in given["scenes"].as_array().expect("scenes") {
        let name = text(scene, "name");
        if only.as_ref().is_some_and(|only| !name.contains(only.as_str())) {
            continue;
        }
        let kotlin = was["scenes"].as_array().expect("scenes").iter().find(|s| s["name"] == name);
        let kotlin = kotlin.unwrap_or_else(|| panic!("{name} was not played by Kotlin"));
        let its = kotlin["log"].as_array().expect("a log");
        let (log, left) = std::iter::repeat_with(|| play(&cards, scene, its)).flatten().next().expect("played");
        if answers::writing() {
            now.push((name.to_string(), log, left));
            continue;
        }
        assert_eq!(log.len(), its.len(), "{name}");
        let files = kotlin["left"].as_object().expect("files");
        for (path, said) in &left {
            assert_eq!(Some(said), files.get(path), "{name}: {path}");
        }
        assert_eq!(left.len(), files.len(), "{name}");
        now.push((name.to_string(), log, left));
    }
    let whole = std::fs::read_to_string(kept("played.json")).expect("the kept answers");
    let written = played(&whole, &now);
    if answers::writing() {
        let kotlin =
            answers::repository().join("app/neue/src/jvmTest/kotlin/com/kaiharimoto/neue/ai/lab/LabFixtureTest.kt");
        answers::write(&kept("played.json"), &kotlin, written.as_bytes());
    } else {
        assert!(written == whole, "written otherwise than it is kept");
    }
}

/// `whole` with each scene of `now` as it was played: a line a step and a file, as the answers are kept.
fn played(whole: &str, now: &[(String, Vec<Value>, BTreeMap<String, Value>)]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut lines = whole.split('\n');
    while let Some(line) = lines.next() {
        out.push(line.to_string());
        let of = now.iter().find(|(name, ..)| line == format!("{{\"name\":{},\"log\":[", json!(name)));
        let Some((_, log, left)) = of else { continue };
        let end = lines.by_ref().find(|l| l.starts_with("}}")).expect("the scene's end");
        let log: Vec<String> = log.iter().map(said).collect();
        let left: Vec<String> = left.iter().map(|(path, text)| format!("{}:{}", json!(path), said(text))).collect();
        out.extend([log.join(",\n"), "],".into(), "\"left\":{".into(), left.join(",\n"), end.to_string()]);
    }
    out.join("\n")
}

/// A value as the answers have it: a sum before its length, all else by its key.
fn said(value: &Value) -> String {
    match value {
        Value::Object(all) if all.len() == 2 && all.contains_key("sha256") && all.contains_key("length") => {
            answers::ordered(value, &["sha256", "length"])
        }
        Value::Object(all) => {
            let each: Vec<String> = all.iter().map(|(key, v)| format!("{}:{}", json!(key), said(v))).collect();
            format!("{{{}}}", each.join(","))
        }
        Value::Array(all) => format!("[{}]", all.iter().map(said).collect::<Vec<_>>().join(",")),
        _ => value.to_string(),
    }
}

/// Test scores as their window begins them, with a model that has not answered yet.
struct Sits;

impl Examines for Sits {
    fn own_loop(&self, _: &AiConnection) -> bool {
        false
    }

    fn begin(&mut self, _: Sitting) -> Result<(), String> {
        Ok(())
    }

    fn next(&mut self) -> Option<Told> {
        None
    }

    fn stop(&mut self) {}

    fn tries(&mut self, _: exams::Trying) -> Result<Box<dyn exams::Trial>, String> {
        Err("never asked here".into())
    }
}

/// Ai turned off, or the connection a trial writes on taken away, while it writes (B1335): it stops there and says why, nothing
/// more is asked, no run of it is counted as failed, and it goes on when it can.
#[test]
fn a_trial_ends_as_ai_goes_and_goes_on_when_it_can() {
    let (given, was) = (fixture("trials.json"), fixture("played.json"));
    let cards = CardIndex::build(was["cards"].as_array().expect("cards").iter().map(card).collect());
    let given = &given["scenes"][0];
    let steps = given["steps"].as_array().expect("steps");
    let start =
        steps.iter().position(|step| asked(step) == "start" && step["start"] != "gone").expect("a trial that is there");
    // As the window hears of Ai turned off it presses the trial's own Stop.
    let gone = "The connection it ran on was removed.";
    for (removed, speaks, why) in [(false, false, "stopped"), (true, false, gone), (true, true, gone)] {
        let played = scene(given);
        played.0.speaks.store(speaks, Ordering::SeqCst);
        let mut w = opens(&cards, &played);
        for step in &steps[..start] {
            does(&mut w, &cards, &played, step);
        }
        let trial = text(&steps[start], "start");
        w.hands.app.update_settings(|s| s.lab.allowed = true);
        let kept = w.hands.app.settings().ai.clone();
        *played.0.at.lock().unwrap() = Some(1);
        assert_eq!(labs(&mut w, |l, app| l.start(app, trial)), Ok(()));
        settle(&mut w, &played, |_| played.0.asked.load(Ordering::SeqCst) >= 1);
        w.hands.app.update_settings(|s| if removed { s.ai.connections = Vec::new() } else { s.ai.enabled = false });
        *played.0.at.lock().unwrap() = None;
        settle(&mut w, &played, |w| !labs(w, |l, _| l.runs()));
        assert_eq!(played.0.asked.load(Ordering::SeqCst), 1, "{why} Nothing more is asked");
        let made = labs(&mut w, |l, _| l.made(trial));
        let [(run, _)] = &made[..] else { panic!("{why} {} runs", made.len()) };
        assert!(run.why.starts_with(why) && !run.counts() && run.end != "failed", "{}: {}", run.end, run.why);
        assert!(!removed || labs(&mut w, |l, _| l.said()).contains(why), "{}", labs(&mut w, |l, _| l.said()));
        w.hands.app.update_settings(|s| s.ai = kept.clone());
        played.0.begun.store(0, Ordering::SeqCst);
        assert_eq!(labs(&mut w, |l, app| l.start(app, trial)), Ok(()));
        settle(&mut w, &played, |w| !labs(w, |l, _| l.runs()));
        let made = labs(&mut w, |l, _| l.made(trial));
        assert!(made.len() > 1 && made.iter().all(|(run, _)| run.counts()), "{why} It goes on");
    }
}

/// The judge's connection taken away in its first reading of a pair (B1335): neither of its two is kept, as a verdict or as none,
/// and the writers go on. An answer that comes whole all the same is a reading, and the second is the one refused.
#[test]
fn a_judge_cut_off_has_read_nothing() {
    let (given, was) = (fixture("trials.json"), fixture("played.json"));
    let cards = CardIndex::build(was["cards"].as_array().expect("cards").iter().map(card).collect());
    let given = &given["scenes"][0];
    let steps = given["steps"].as_array().expect("steps");
    let start =
        steps.iter().position(|step| asked(step) == "start" && step["start"] != "gone").expect("a trial that is there");
    for speaks in [false, true] {
        let played = scene(given);
        let mut w = opens(&cards, &played);
        for step in &steps[..start] {
            does(&mut w, &cards, &played, step);
        }
        let trial = text(&steps[start], "start");
        w.hands.app.update_settings(|s| s.lab.allowed = true);
        // The first pair's two runs ask twelve times between them, and the judge after them.
        *played.0.at.lock().unwrap() = Some(13);
        assert_eq!(labs(&mut w, |l, app| l.start(app, trial)), Ok(()));
        settle(&mut w, &played, |_| played.0.asked.load(Ordering::SeqCst) >= 13);
        assert_eq!(played.0.begun.load(Ordering::SeqCst), 3, "the judge is asked");
        w.hands.app.update_settings(|s| s.ai.connections.retain(|c| c.id != "reads"));
        played.0.speaks.store(speaks, Ordering::SeqCst);
        // What the runs of the second pair say.
        played.0.begun.store(if speaks { 4 } else { 3 }, Ordering::SeqCst);
        *played.0.at.lock().unwrap() = None;
        settle(&mut w, &played, |w| !labs(w, |l, _| l.runs()));
        let made = labs(&mut w, |l, _| l.made(trial));
        assert!(
            made.len() == 4 && made.iter().all(|(run, _)| run.counts()),
            "what was written is kept, and all of it is"
        );
        assert_eq!(played.0.asked.load(Ordering::SeqCst), 25, "the other order was not asked");
        let root = w.hands.app.folder.clone().expect("a folder");
        assert!(root.read(&format!("lab/{}", LabPaths::judged(trial))).is_err(), "the pair waits for a judge");
        let said: Vec<String> = labs(&mut w, |l, _| l.events()).iter().map(|e| e.words.clone()).collect();
        assert!(said.iter().any(|w| w.starts_with("not judged: The connection it ran on was removed.")), "{said:?}");
    }
}

/// A trial whose plan is held for a moment is there: no other is made under its name (B1421).
#[test]
fn a_trial_that_cannot_be_read_now_is_not_made_again() {
    let (given, was) = (fixture("trials.json"), fixture("played.json"));
    let cards = CardIndex::build(was["cards"].as_array().expect("cards").iter().map(card).collect());
    let given = &given["scenes"][0];
    let played = scene(given);
    let mut w = opens(&cards, &played);
    let steps = given["steps"].as_array().expect("steps");
    let done =
        |w: &mut Window, step: &Value| does(w, &cards, &played, step).filter(|said| !said.starts_with("refused"));
    let make =
        steps.iter().find(|step| done(&mut w, step).is_some() && asked(step) == "make").expect("a trial that is made");
    let root = w.hands.app.folder.clone().expect("a folder");
    let at = format!("{}/{}", LabPaths::FOLDER, LabPaths::plan(make["make"]["id"].as_str().expect("its name")));
    let was = root.read(&at).expect("its plan");
    root.refuse(&at, u32::MAX);
    let mut again = make.clone();
    again["make"]["why"] = "another".into();
    let said = does(&mut w, &cards, &played, &again).expect("why not");
    assert!(said.starts_with("refused") && said.contains("could not be read"), "{said}");
    root.refuse(&at, 0);
    assert_eq!(root.read(&at).expect("its plan"), was);
}

/// Never two of Ai's at once: no trial begins while Test scores run.
#[test]
fn no_trial_begins_beside_test_scores() {
    let (given, was) = (fixture("trials.json"), fixture("played.json"));
    let cards = CardIndex::build(was["cards"].as_array().expect("cards").iter().map(card).collect());
    let given = &given["scenes"][0];
    let played = scene(given);
    let mut w = opens(&cards, &played);
    let steps = given["steps"].as_array().expect("steps");
    let start =
        steps.iter().position(|step| asked(step) == "start" && step["start"] != "gone").expect("a trial that is there");
    for step in &steps[..start] {
        does(&mut w, &cards, &played, step);
    }
    let app = &mut w.hands.app;
    app.with(|exams: &mut Exams, _| exams.asked_by(Box::new(Sits)));
    let connection = app.settings().ai.connections[0].clone();
    exams::start(app, &eval_sets::by_id(eval_sets::RULINGS).expect("a set"), &connection, 1);
    let why = does(&mut w, &cards, &played, &steps[start]).expect("why not");
    assert!(why.contains("Test scores are running") && !labs(&mut w, |l, _| l.runs()), "{why}");
}

/// What kai lowers in Settings while a run is under way holds for that run, and so does his no to trials (B1336).
#[test]
fn a_budget_lowered_while_a_run_is_under_way_holds() {
    let (given, was) = (fixture("trials.json"), fixture("played.json"));
    let cards = CardIndex::build(was["cards"].as_array().expect("cards").iter().map(card).collect());
    let given = &given["scenes"][0];
    let lowers: [fn(&mut App); 2] = [
        |app| app.update_settings(|s| (s.lab.run_tokens, s.lab.day_tokens) = (1, 1)),
        |app| app.update_settings(|s| s.lab.allowed = false),
    ];
    for lower in lowers {
        // The next run may begin on a new day's budget, however little that is.
        in_one_day(|| {
            let played = scene(given);
            let mut w = opens(&cards, &played);
            for step in given["steps"].as_array().expect("steps") {
                does(&mut w, &cards, &played, step);
                if labs(&mut w, |l, _| l.runs()) {
                    break;
                }
            }
            let asked = || played.0.asked.load(Ordering::SeqCst);
            settle(&mut w, &played, |_| asked() > 0);
            lower(&mut w.hands.app);
            let by_then = asked();
            settle(&mut w, &played, |w| !labs(w, |l, _| l.runs()));
            assert!(asked() <= by_then + 1, "{} after {by_then}", asked());
        });
    }
}
