//! Test scores' runs and the two trials beside them, as Kotlin's app ran them (`fixtures/scores/`, written by
//! `ScoreFixtureTest`): the same made-up sets and the same made-up model, and the same words sent to it, the same answers to its
//! calls, the same grades and the same file kept. The look-ups answer here what Kotlin's answered there.

use std::ops::ControlFlow;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_ai::scores::{self, Asker, Begin};
use neue_ai::traces::Traces;
use neue_ai::trials::{self, Named};
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{ChatTurn, Image, Part, Role, SESSION_JSON, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::eval::decklist_pictures::DecklistPicture;
use neue_core::ai::eval::{EvalItem, EvalSet, Grader, eval_sets, trials::Arm};
use neue_core::ai::providers::prices::Price;
use neue_core::ai::queued::Queued;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;
use neue_profile::DataRoot;
use scripted::Ticking;

mod scripted;

fn fixture(name: &str) -> Object {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/scores").join(name);
    let text = std::fs::read_to_string(&path).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
    object(&json::parse(&text).expect("JSON")).clone()
}

fn object(of: &Element) -> &Object {
    of.as_object().expect("an object")
}

fn list<'a>(of: &'a Object, key: &str) -> &'a [Element] {
    match of.get(key) {
        Some(Element::Array(all)) => all,
        other => panic!("{key}: {other:?}"),
    }
}

fn text<'a>(of: &'a Object, key: &str) -> Option<&'a str> {
    of.get(key).and_then(Element::content)
}

fn number(of: &Element) -> f64 {
    of.content().and_then(|n| n.parse().ok()).expect("a number")
}

fn whole(of: &Element) -> i32 {
    of.content().and_then(|n| n.parse().ok()).expect("a whole number")
}

fn stored<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &SESSION_JSON).unwrap_or_else(|why| panic!("{why:?} in {text}"))
}

/// A moment, and how long something took, said the same on every run.
fn same(raw: &str) -> String {
    let mut out = String::new();
    for (i, part) in raw.split("\"ms\":").enumerate() {
        let rest = part.trim_start_matches(|c: char| c.is_ascii_digit());
        out += &if i == 0 { part.to_string() } else { format!("\"ms\":0{rest}") };
    }
    let mut said = String::new();
    for (i, part) in out.split("\"at\":").enumerate() {
        let rest = part.trim_start_matches(|c: char| c.is_ascii_digit());
        said += &if i == 0 { part.to_string() } else { format!("\"at\":<ms>{rest}") };
    }
    said
}

/// As the exporter says a text: what is about the app's own cards by its sum, and what is long by its sum and its length.
fn told(raw: &str, own: bool) -> Element {
    let said = same(raw);
    let sum = || neue_parity::sha256_hex(said.as_bytes());
    if own {
        return Element::string(sum());
    }
    let length = said.encode_utf16().count();
    if length <= 1_200 {
        return Element::string(said);
    }
    let mut out = Object::default();
    out.put("sha256", Element::string(sum()));
    out.put("length", json::parse(&length.to_string()).expect("a number"));
    Element::Object(out)
}

/// What is being played, seen from every side.
struct Play {
    log: Mutex<Vec<Element>>,
    kotlin: Vec<Element>,
    name: String,
    asked: AtomicUsize,
    own: Mutex<bool>,
    stops: Mutex<Option<usize>>,
}

impl Play {
    /// A line said, and held to Kotlin's at once.
    fn note(&self, what: &str, of: Vec<(&str, Element)>) {
        let mut line = Object::default();
        line.put("did", Element::string(what));
        for (key, value) in of {
            line.put(key, value);
        }
        let mut log = self.log.lock().unwrap();
        let its = self.kotlin.get(log.len()).unwrap_or_else(|| panic!("{}: more than Kotlin did", self.name));
        let its = object(its);
        assert_eq!(line.keys().count(), its.keys().count(), "{}: {line:?}\n{its:?}", self.name);
        for (key, value) in line.entries() {
            assert_eq!(Some(value), its.get(key), "{}, line {}, {key}", self.name, log.len() + 1);
        }
        log.push(Element::Object(line));
    }

    fn text(&self, raw: &str) -> Element {
        told(raw, *self.own.lock().unwrap())
    }
}

/// `asked.json`'s model: one talk after another, each answered by how far it is.
struct Talks {
    play: Arc<Play>,
    n: usize,
    said: Vec<Object>,
    talk: Option<usize>,
    own_loop: bool,
    stop: Stop,
}

fn bool_of(b: bool) -> Element {
    json::parse(if b { "true" } else { "false" }).expect("a word")
}

fn count(n: usize) -> Element {
    json::parse(&n.to_string()).expect("a number")
}

impl ModelBackend for Talks {
    fn runs_own_loop(&self) -> bool {
        self.own_loop
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let round = request.history.iter().filter(|t| t.role == Role::Assistant).count();
        if round == 0 {
            self.talk = Some(self.talk.map_or(0, |n| n + 1));
        }
        let talk = self.talk.expect("begun");
        let its = self.said.get(talk).unwrap_or_else(|| panic!("no talk {} of {}", talk + 1, self.n)).clone();
        let own = *self.play.own.lock().unwrap();
        let results = request.history.last().expect("a turn").tool_results().into_iter().map(|r| {
            let mut one = Object::default();
            one.put("id", Element::string(r.id.clone()));
            one.put("name", Element::string(r.name.clone()));
            one.put("error", bool_of(r.is_error));
            one.put("said", if own { self.play.text(&r.content) } else { Element::string(same(&r.content)) });
            Element::Object(one)
        });
        let results = Element::Array(results.collect());
        let first = &request.history[0];
        let pictures = first.parts.iter().filter(|p| matches!(p, Part::Image(_))).count();
        let tools: Vec<&str> = request.tools.iter().map(|t| t.name.as_str()).collect();
        let by = format!("{} {} {} {}", self.n, talk + 1, request.model, request.effort);
        self.play.note(
            "asked",
            vec![
                ("by", Element::string(by)),
                ("system", self.play.text(&request.system)),
                ("said", self.play.text(&first.text())),
                ("tools", Element::string(tools.join(" "))),
                ("pictures", count(pictures)),
                ("results", results),
            ],
        );
        let n = self.play.asked.fetch_add(1, Ordering::SeqCst) + 1;
        if *self.play.stops.lock().unwrap() == Some(n) {
            assert!(self.stop.wait(Duration::from_mins(1)), "nobody stopped it");
            return ControlFlow::Break(());
        }
        let of = |n: usize| match its.get("usage") {
            Some(Element::Array(all)) => i64::from(whole(&all[n])),
            _ => [100, 10, 0][n],
        };
        let usage = Some(Usage { input: of(0), output: of(1), cache_read: of(2), ..Usage::default() });
        let fails = its.get("failAt").map_or(0, whole);
        if let Some(why) = text(&its, "fail").filter(|_| i32::try_from(round) == Ok(fails)) {
            return emit(BackendEvent::Failed { message: why.into(), auth: false, retryable: false });
        }
        let calls = match list(&its, "rounds").get(round) {
            Some(Element::Array(calls)) => calls.clone(),
            _ => Vec::new(),
        };
        let used = |(k, call): (usize, &Element)| {
            let call = object(call);
            Part::ToolUse(ToolUse {
                id: format!("call_{talk}_{round}_{k}"),
                name: text(call, "name").expect("a name").into(),
                input: object(call.get("input").expect("an input")).clone(),
                extra: None,
                extra_from: String::new(),
            })
        };
        let (stop, parts) = if calls.is_empty() {
            (StopReason::End, vec![Part::of_text(text(&its, "say").unwrap_or_default())])
        } else {
            (StopReason::ToolUse, calls.iter().enumerate().map(used).collect())
        };
        let turn = Some(ChatTurn::new(Role::Assistant, parts, 0));
        emit(BackendEvent::Finished { stop, turn, usage, text: String::new(), served: String::new() })
    }
}

/// What Kotlin's own tools answered, a call after another.
struct Answers(Arc<Play>);

impl ToolRunner for Answers {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let from = self.0.log.lock().unwrap().len();
        let its = self.0.kotlin[from..].iter().flat_map(|l| list_of(object(l)));
        let its =
            its.map(object).find(|r| text(r, "id") == Some(call.id.as_str()) && text(r, "name") == Some(&call.name));
        let its = its.unwrap_or_else(|| panic!("{}: Kotlin did not run {} {}", self.0.name, call.id, call.name));
        let mut result = ToolResult::new(&call.id, &call.name, text(its, "said").expect("words"));
        result.is_error = text(its, "error") == Some("true");
        Ok(result)
    }
}

fn list_of(line: &Object) -> &[Element] {
    if line.get("results").is_some() { list(line, "results") } else { &[] }
}

/// The items of a step, and whether any is the app's own.
fn items(all: &[Element]) -> (Vec<EvalItem>, bool) {
    let mut own = false;
    let one = |i: &Element| {
        let i = object(i);
        let id = text(i, "id").expect("an id");
        if let Some(of) = text(i, "of") {
            own = true;
            let set = eval_sets::by_id(of).expect("a set");
            if let Some(item) = set.items.iter().find(|x| x.id == id) {
                return item.clone();
            }
            let first = set.items[0].clone();
            return if id == "FIRST" {
                first
            } else {
                EvalItem { id: id.into(), grader: Grader::Optimize(id.into()), ..first }
            };
        }
        let grader = object(i.get("grader").expect("a grader"));
        let (kind, v) = grader.entries().next().expect("one");
        let at = |n: usize| match v {
            Element::Array(all) => &all[n],
            other => panic!("{other:?}"),
        };
        let grader = match kind {
            "percent" => Grader::Percent { expected: number(at(0)), decimals: whole(at(1)).cast_unsigned() },
            "yesNo" => Grader::YesNo(v.content() == Some("true")),
            "number" => Grader::Number(whole(v)),
            "decklist" => Grader::Decklist(object(v).entries().map(|(name, n)| (name.to_string(), whole(n))).collect()),
            _ => {
                let Element::Array(about) = at(1) else { panic!("about") };
                let about = about.iter().map(|w| w.content().expect("a word").to_string()).collect();
                Grader::Planted { has_error: at(0).content() == Some("true"), about }
            }
        };
        let prompt = text(i, "prompt").expect("a prompt").into();
        EvalItem { id: id.into(), prompt, grader, source: String::new(), picture: None }
    };
    let made = all.iter().map(one).collect();
    (made, own)
}

fn objects(all: &[Element]) -> Vec<Object> {
    all.iter().map(|o| object(o).clone()).collect()
}

#[allow(clippy::unnecessary_wraps)] // As a drawing is asked for.
fn drawn(_: &DecklistPicture) -> Result<Image, String> {
    Ok(stored(r#"{"file":"made.png","mime":"image/png","width":10,"height":10}"#))
}

/// The settings and tools of one scene.
struct Room {
    root: DataRoot,
    traces: Traces,
    index: Arc<CardIndex>,
    play: Arc<Play>,
}

impl Room {
    fn connection(step: &Object) -> AiConnection {
        let (provider, model) = (text(step, "provider").unwrap_or("custom"), text(step, "model").unwrap_or("made-up"));
        stored(&format!(r#"{{"id":"made-up","provider":"{provider}","model":"{model}"}}"#))
    }

    fn prefs() -> AiPrefs {
        stored(r#"{"effort":"high"}"#)
    }

    fn talks(&self, n: usize, talks: &[Element], stop: &Stop) -> Talks {
        let play = Arc::clone(&self.play);
        Talks { play, n, said: objects(talks), talk: None, own_loop: false, stop: stop.clone() }
    }

    fn runs(&self, step: &Object) {
        let run = object(step.get("run").expect("a run"));
        let (items, own) = items(list(run, "items"));
        *self.play.own.lock().unwrap() = own;
        let of = |key: &str| text(run, key).unwrap_or_default().to_string();
        let checker = run.get("checker").is_some();
        let set =
            EvalSet { id: of("set"), title: of("title"), about: String::new(), items, checker, regression: false };
        let (connection, halt) = (Self::connection(step), Stop::new());
        let begun = self.play.asked.load(Ordering::SeqCst);
        let stops = step.get("stop").map(|n| begun + usize::try_from(whole(n)).unwrap());
        *self.play.stops.lock().unwrap() = stops;
        let mut model = self.talks(0, list(step, "talks"), &halt);
        model.own_loop = step.get("loops").is_some();
        let scoring = scores::begin(Begin {
            set: set.clone(),
            tries: whole(step.get("tries").expect("tries")),
            connection,
            prefs: Self::prefs(),
            model: Box::new(model),
            tools: ai_tools::all().to_vec(),
            runner: Box::new(Answers(Arc::clone(&self.play))),
            index: Arc::clone(&self.index),
            draws: Arc::new(drawn),
            root: self.root.clone(),
            traces: self.traces.clone(),
            stop: halt,
            wake: Arc::new(|| {}),
        });
        let note = match scoring {
            Err(why) => self.play.text(&why),
            Ok(scoring) => {
                let from = Instant::now();
                if let Some(stops) = stops {
                    while self.play.asked.load(Ordering::SeqCst) < stops {
                        assert!(from.elapsed() < Duration::from_mins(1), "{}", self.play.name);
                        std::thread::yield_now();
                    }
                    assert_eq!(scoring.progress(), Some((set.id.as_str(), stops - begun - 1, set.items.len())));
                    scoring.stop();
                }
                while !scoring.is_over() {
                    assert!(from.elapsed() < Duration::from_mins(1), "{} never ended", self.play.name);
                    std::thread::yield_now();
                }
                assert_eq!((scoring.progress(), scoring.problem()), (None, None));
                json::parse("null").expect("nothing")
            }
        };
        let kept = self.root.read("ai/evals/made-up.json").ok().map(|b| String::from_utf8(b).expect("text"));
        let kept = kept.map_or_else(|| json::parse("null").expect("nothing"), |k| self.play.text(&k));
        self.play.note("ran", vec![("note", note), ("kept", kept)]);
    }

    fn arm(&self, name: &str, arm: &Arm) {
        const PLAIN: Config = Config::DEFAULT;
        let items = kotlinx::encode(&arm.items, &PLAIN).expect("written");
        let dollars = arm.dollars.map_or("null".to_string(), kotlin::double_to_string);
        let n = |n: i32| json::parse(&n.to_string()).expect("a number");
        self.play.note(
            "arm",
            vec![
                ("name", Element::string(name)),
                ("items", self.play.text(&items)),
                ("dollars", Element::string(dollars)),
                ("asked", n(arm.asked)),
                ("over", n(arm.over_budget)),
            ],
        );
    }

    fn trial(&self, step: &Object) {
        *self.play.own.lock().unwrap() = false;
        let crew = step.get("crew").is_some();
        let (items, _) = items(list(step, if crew { "crew" } else { "advisor" }));
        let sets = [EvalSet {
            id: "made".into(),
            title: String::new(),
            about: String::new(),
            items,
            checker: false,
            regression: false,
        }];
        let (connection, prefs, halt) = (Self::connection(step), Self::prefs(), Stop::new());
        let talks = object(step.get("talks").expect("talks"));
        let of = |n: usize| self.talks(n, list(talks, &n.to_string()), &halt);
        let (mut one, mut two, mut three) = (of(0), of(1), of(2));
        let models: (&mut dyn ModelBackend, &mut dyn ModelBackend, &mut dyn ModelBackend) =
            (&mut one, &mut two, &mut three);
        let mut runner = Answers(Arc::clone(&self.play));
        let mut asker = Asker {
            connection: &connection,
            prefs: &prefs,
            tools: ai_tools::all(),
            runner: &mut runner,
            traces: &self.traces,
            index: &self.index,
            draws: &drawn,
            stop: &halt,
        };
        let price = |k: f64| match step.get("price") {
            Some(Element::Array(p)) => Some(Box::leak(Box::new(Price {
                input: number(&p[0]) * k,
                output: number(&p[1]) * k,
                cache_read: number(&p[0]) * k,
                cache_write: number(&p[0]) * k,
                above: None,
                beyond: None,
            }))),
            _ => None,
        };
        let ai = ("Ai", neue_core::ai::memory::persona::default("Ai"));
        let ai = (ai.0, ai.1.as_str());
        if crew {
            let price = price(1.0).map(|p| &*p);
            let (first, second) = trials::crew(&mut asker, ai, &sets, models, price).expect("not stopped");
            self.arm("crew", &first);
            self.arm("loop", &second);
        } else {
            let (low, high) = (price(1.0).map(|p| &*p), price(2.0).map(|p| &*p));
            let names = Named { executor: "answers", advisor: "advises", alone: "alone" };
            let price = |name: &str| if name == "answers" { low } else { high };
            let (first, second) = trials::advised(&mut asker, ai, &sets, names, models, &price).expect("not stopped");
            self.arm("advised", &first);
            self.arm("alone", &second);
        }
    }
}

fn index(cards: &[Element]) -> Arc<CardIndex> {
    let card = |of: &Element| {
        let of = object(of);
        neue_core::model::card::Card {
            id: neue_core::model::card::CardId(whole(of.get("id").expect("an id"))),
            name: text(of, "name").unwrap().into(),
            type_name: text(of, "type").unwrap().into(),
            frame_type: text(of, "frame").unwrap().into(),
            description: text(of, "text").unwrap().into(),
            ..Default::default()
        }
    };
    Arc::new(CardIndex::build(cards.iter().map(card).collect()))
}

#[test]
fn a_set_is_run_as_kotlin_ran_it() {
    let (given, was) = (fixture("asked.json"), fixture("played.json"));
    let index = index(list(&was, "cards"));
    for (scene, kotlin) in list(&given, "scenes").iter().zip(list(&was, "scenes")) {
        let (scene, kotlin) = (object(scene), object(kotlin));
        assert_eq!(text(scene, "name"), text(kotlin, "name"));
        let folder = DataRoot::scratch().expect("a folder");
        let play = Arc::new(Play {
            log: Mutex::default(),
            kotlin: list(kotlin, "log").to_vec(),
            name: text(scene, "name").unwrap().into(),
            asked: AtomicUsize::new(0),
            own: Mutex::new(false),
            stops: Mutex::new(None),
        });
        let room = Room {
            root: folder.root().clone(),
            traces: Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1_000)))),
            index: Arc::clone(&index),
            play,
        };
        for step in list(scene, "steps") {
            let step = object(step);
            if step.get("run").is_some() { room.runs(step) } else { room.trial(step) }
        }
        assert_eq!(room.play.log.lock().unwrap().len(), room.play.kotlin.len(), "{}", room.play.name);
    }
}

/// The key to an item, said as an answer is asked to be said.
fn key(item: &EvalItem) -> String {
    match &item.grader {
        Grader::Percent { expected, decimals } => format!("ANSWER: {:.*}%", *decimals as usize, expected * 100.0),
        Grader::YesNo(yes) => format!("ANSWER: {}", if *yes { "yes" } else { "no" }),
        Grader::Number(n) => format!("ANSWER: {n}"),
        Grader::Decklist(all) => {
            let rows: Vec<String> = all.iter().map(|(name, n)| format!("{n} {name}")).collect();
            format!("ANSWER:\n{}", rows.join("\n"))
        }
        other => panic!("not an answer set: {other:?}"),
    }
}

/// `EvalOracleTest`: every set of answers passes whoever knows them, and fails whoever guesses.
#[test]
fn every_answer_set_passes_an_oracle_and_fails_a_guesser() {
    let folder = DataRoot::scratch().expect("a folder");
    let traces = Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1_000))));
    let (connection, prefs, halt) = (Room::connection(&Object::default()), Room::prefs(), Stop::new());
    let index = CardIndex::build(Vec::new());
    let sets = [
        eval_sets::HAND_ODDS,
        eval_sets::RULINGS,
        eval_sets::DECKLISTS,
        eval_sets::DECKLIST_PICTURES,
        eval_sets::CARD_TRUTH,
    ];
    for set in sets.map(|id| eval_sets::by_id(id).expect("a set")) {
        let mut guessed = 0;
        for item in &set.items {
            for (guess, words) in [(false, key(item)), (true, "I think so.\nANSWER: 3 Pot of Greed".to_string())] {
                let mut model = scripted::Model {
                    rounds: [scripted::says(move || scripted::finished(StopReason::End, vec![Part::of_text(&words)]))]
                        .into(),
                    asked: Arc::default(),
                    stop: halt.clone(),
                    own_loop: false,
                };
                let mut asker = Asker {
                    connection: &connection,
                    prefs: &prefs,
                    tools: ai_tools::all(),
                    runner: &mut scripted::two(),
                    traces: &traces,
                    index: &index,
                    draws: &drawn,
                    stop: &halt,
                };
                let (graded, ..) = asker.try_one(&mut model, item, set.checker).expect("not stopped");
                if guess {
                    guessed += usize::from(graded.pass);
                } else {
                    assert!(graded.pass, "{}: {}: {}", set.id, item.id, graded.read);
                }
                let pictured = model.asked.lock().unwrap()[0].history[0].parts.len() > 1;
                assert_eq!(pictured, item.picture.is_some(), "{}", item.id);
            }
        }
        assert!(guessed * 2 < set.items.len(), "{}: a guesser passed {guessed}", set.id);
    }
}

/// What cannot be put to the model at all is a fail with its reason, and nothing is asked.
#[test]
fn a_question_that_could_not_be_asked_is_never_a_pass() {
    let folder = DataRoot::scratch().expect("a folder");
    let traces = Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1_000))));
    let (connection, prefs, halt) = (Room::connection(&Object::default()), Room::prefs(), Stop::new());
    let index = CardIndex::build(Vec::new());
    let pictured = eval_sets::by_id(eval_sets::DECKLIST_PICTURES).expect("a set").items.first().expect("one").clone();
    let gone = EvalItem { grader: Grader::Puzzle("no-such".into()), picture: None, ..pictured.clone() };
    for (item, says) in [(pictured, "no fonts"), (gone, "no puzzle")] {
        let heard = Arc::default();
        let mut model =
            scripted::Model { rounds: [].into(), asked: Arc::clone(&heard), stop: halt.clone(), own_loop: false };
        let mut asker = Asker {
            connection: &connection,
            prefs: &prefs,
            tools: ai_tools::all(),
            runner: &mut scripted::two(),
            traces: &traces,
            index: &index,
            draws: &|_| Err("no fonts".into()),
            stop: &halt,
        };
        let (graded, ..) = asker.try_one(&mut model, &item, false).expect("not stopped");
        assert!(!graded.pass && graded.read.contains(says), "{}", graded.read);
        assert!(heard.lock().unwrap().is_empty());
    }
}

/// Whoever is tested looks things up and does nothing else, whatever it calls; and the runs kept, there and not to be read just
/// now, are never written over.
#[test]
fn a_run_changes_nothing_and_is_never_written_over_those_that_cannot_be_read() {
    let folder = DataRoot::scratch().expect("a folder");
    let traces = Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1_000))));
    let item = eval_sets::by_id(eval_sets::HAND_ODDS).expect("a set").items.first().expect("one").clone();
    let set = EvalSet {
        id: "made".into(),
        title: "Made".into(),
        about: String::new(),
        items: vec![item],
        checker: false,
        regression: false,
    };
    let ran = Arc::new(Mutex::new(Vec::new()));
    let begins = || {
        let halt = Stop::new();
        let named = |name: &str| match scripted::call(name) {
            Part::ToolUse(call) => Part::ToolUse(ToolUse { name: name.into(), ..call }),
            _ => panic!("a call"),
        };
        let asks: Vec<Part> = ["calculate", "delete_deck", "mcp__neue__edit_deck"].map(named).into();
        let model = scripted::Model {
            rounds: [
                scripted::says(move || scripted::finished(StopReason::ToolUse, asks.clone())),
                scripted::answer("ANSWER: 1%"),
            ]
            .into(),
            asked: Arc::default(),
            stop: halt.clone(),
            own_loop: false,
        };
        let heard = Arc::clone(&model.asked);
        let runs = Arc::clone(&ran);
        let runner = scripted::Tools(Box::new(move |call| {
            runs.lock().unwrap().push(call.name.clone());
            Ok(ToolResult::new(&call.id, &call.name, "2"))
        }));
        let scoring = scores::begin(Begin {
            set: set.clone(),
            tries: 1,
            connection: Room::connection(&Object::default()),
            prefs: Room::prefs(),
            model: Box::new(model),
            tools: ai_tools::all().to_vec(),
            runner: Box::new(runner),
            index: Arc::new(CardIndex::build(Vec::new())),
            draws: Arc::new(drawn),
            root: folder.root().clone(),
            traces: traces.clone(),
            stop: halt,
            wake: Arc::new(|| {}),
        })
        .expect("begun");
        let from = Instant::now();
        while !scoring.is_over() {
            assert!(from.elapsed() < Duration::from_mins(1), "it never ended");
            std::thread::yield_now();
        }
        let answered = heard.lock().unwrap()[1].history.last().expect("a turn").clone();
        let said: Vec<(String, bool)> =
            answered.tool_results().into_iter().map(|r| (r.content.clone(), r.is_error)).collect();
        (scoring.problem(), said)
    };
    // A folder stands where the file is looked for: it is there, and says nothing.
    let path = "ai/evals/made-up.json";
    folder.root().create_dir(path).expect("made");
    let (problem, said) = begins();
    assert_eq!(*ran.lock().unwrap(), ["calculate"]);
    let refused = ("Only look-ups are used while being tested.".to_string(), true);
    assert_eq!(said, [("2".to_string(), false), refused.clone(), refused]);
    assert!(problem.as_deref().is_some_and(|why| why.contains("could not be read just now")), "{problem:?}");
    std::fs::remove_dir(folder.root().file_path(path).unwrap()).expect("it is as it was");
    assert_eq!(begins().0, None);
    assert_eq!(scores::runs(folder.root(), "made-up").len(), 1);
}
