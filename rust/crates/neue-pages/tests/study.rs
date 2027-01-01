//! A course studied from end to end, as Kotlin's app studied it (`fixtures/study/`, written by `StudyFixtureTest`): the same
//! made-up pages and the same made-up model, whole and cut off at every page and every answer, and the same words to each step,
//! the same answers to each call, the same pages asked for, and the same files left.

use neue_pages_common as common;

use std::collections::{BTreeMap, HashMap};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::place::{held, meets, synced};
use common::said::*;
use common::window::Window;
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, ToolRunner, TurnRequest};
use neue_core::ai::chat::{ChatTurn, MODE_COURSE, Part, Role, StopReason, Text, ToolResult, ToolUse, Usage};
use neue_core::ai::course::browse_guard::PageElement;
use neue_core::ai::course::course::{self, CourseState};
use neue_core::ai::course::course_reading;
use neue_core::ai::course::page_snapshot::PageImage;
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, Judge, Loaded, Received, Video, WebSurface};
use neue_core::ai::exam::author_exam::{self, ExamRun};
use neue_core::ai::queued::Queued;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::crews::learns::{Body, Holding, Learns, Studied, Works};
use neue_pages::ai::crews::{self, Made as Crews};
use neue_pages::ai::hands;
use neue_pages::builder::Form;
use neue_pages::library::{self, day};
use neue_pages::menus::Ask;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::study::halt::Halt;
use neue_pages::study::shelf::ReplayShelf;
use neue_pages::study::ways::{Model, Wanted, Ways};
use neue_pages::study::{self, Studies};
use neue_pages::sync;
use neue_pages::tools::{Ends, Host, Until};
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use serde_json::{Value, json};

#[path = "study/long.rs"]
mod long;
#[path = "study/standing.rs"]
mod standing;

/// A course's id, which holds when it was begun, said the same whenever that was.
fn unnamed(raw: &str) -> String {
    let mut out = String::new();
    let mut rest = raw;
    let mut before = ' ';
    while let Some(c) = rest.chars().next() {
        let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let slug = ["lantern-", "short-"].into_iter().find(|s| rest.starts_with(s)).filter(|_| !word(before));
        if let Some(slug) = slug {
            let tail = &rest[slug.len()..];
            let made = tail.bytes().take_while(|b| b.is_ascii_digit() || b.is_ascii_lowercase()).count();
            if made == 6 && !tail[6..].starts_with(word) {
                out += "<course>";
                (rest, before) = (&tail[6..], '>');
                continue;
            }
        }
        out.push(c);
        (rest, before) = (&rest[c.len_utf8()..], c);
    }
    out
}

fn sum(bytes: &[u8]) -> String {
    neue_specimen::picture::sha256(bytes)
}

/// `n` in a list or a number of the scene.
fn whole(of: &Value) -> usize {
    of.as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(0)
}

/// What a run wrote down, and where it is cut.
struct Seen {
    log: Vec<Value>,
    same: Same,
    points: usize,
    cut: Option<usize>,
    /// Where a sitting of the exam is stopped, and where another model is set while one answers.
    stops: Option<usize>,
    turns: Option<(usize, String)>,
    reached: bool,
    opened: HashMap<String, usize>,
    stumbled: HashMap<usize, usize>,
    late: i64,
    /// Everything said to the model, whole.
    told: Vec<String>,
    /// The sound the voice model was given, one video's after another's.
    heard: String,
    /// The same, one time it was asked after another.
    asks: Vec<String>,
    /// Where the app is ended, and what there was at that moment.
    ends: Option<long::Ends>,
}

/// A scene as it is played: the browser, the model, the clock and the log.
struct Scene {
    given: Value,
    seen: Mutex<Seen>,
}

#[derive(Clone)]
struct Played(Arc<Scene>);

impl Scene {
    fn text(&self, raw: &str) -> Value {
        plain(&mut self.seen.lock().unwrap().same, &Value::String(unnamed(raw)))
    }

    fn note(&self, what: &str, of: Vec<(String, Value)>) {
        let mut line = serde_json::Map::new();
        line.insert("did".into(), what.into());
        line.extend(of);
        self.seen.lock().unwrap().log.push(Value::Object(line));
    }

    /// Whether this is where the run is cut.
    fn cut_here(&self) -> bool {
        long::passes(self);
        let mut seen = self.seen.lock().unwrap();
        seen.points += 1;
        let here = [seen.cut, seen.stops].contains(&Some(seen.points));
        seen.reached |= here;
        here
    }

    fn page(&self, url: &str) -> Value {
        self.given["site"][url].clone()
    }

    fn times(&self, url: &str) -> usize {
        self.seen.lock().unwrap().opened.get(url).copied().unwrap_or(0)
    }
}

fn one(key: &str, value: impl Into<Value>) -> (String, Value) {
    (key.to_string(), value.into())
}

impl Ways for Played {
    fn missing(&self, _: &str) -> Option<String> {
        None
    }

    fn launch(&self, _: &DataRoot, start: &str, _: &str, halt: &Halt) -> Result<Box<dyn WebSurface>, Fault> {
        self.0.note("opened the browser", vec![one("on", start)]);
        let mut made = Made {
            scene: Arc::clone(&self.0),
            halt: halt.clone(),
            at: String::new(),
            page: Value::Null,
            time: 0.0,
            plays: false,
            frame: 0,
            alive: true,
        };
        made.show(start);
        Ok(Box::new(made))
    }

    fn model(&self, wanted: Wanted) -> Result<Model, String> {
        let runner = (self.0.given["plan"] == true).then(|| (wanted.runners)());
        let backend = Box::new(Scripted { scene: Arc::clone(&self.0), halt: wanted.halt, runner });
        let budget = 200_000;
        Ok(Model { backend, budget, trace: Box::new(|_| {}), held: Box::new(()) })
    }

    fn deaf(&self, _: &str) -> Option<String> {
        // Where its model goes as it listens, nothing listens any more.
        let gone = self.0.given["gone"] == true && !self.0.seen.lock().unwrap().heard.is_empty();
        if self.0.given["hears"].is_string() && !gone {
            return None;
        }
        Some(self.0.given["deaf"].as_str().expect("why nothing listens").to_string())
    }

    fn transcribe(&self, sound: &[u8], _: &str, _: f64, _: &Halt) -> (Vec<Line>, Option<String>) {
        assert!(!sound.is_empty());
        let times = {
            let (sound, mut seen) = (String::from_utf8_lossy(sound), self.0.seen.lock().unwrap());
            seen.heard += &sound;
            seen.asks.push(sound.to_string());
            seen.asks.iter().filter(|asked| **asked == sound).count() as u64
        };
        // Not read at all, or for as many times as it is said.
        let why = self.0.given["unread"].as_str().filter(|_| self.0.given["reads_at"].as_u64() != Some(times));
        let heard = self.0.given["hears"].as_str().expect("something listens");
        let heard = if heard == "nothing" && why.is_some() {
            Vec::new()
        } else {
            vec![Line { at_ms: 1_000, text: heard.into() }]
        };
        (heard, why.map(str::to_string))
    }

    fn event(&self, _: &str) {}

    fn now(&self) -> i64 {
        long::passes(&self.0);
        library::now() + self.0.seen.lock().unwrap().late
    }

    fn chance(&self) -> f64 {
        0.5
    }

    /// Nobody waits, but where a scene says that its video is watched.
    fn rest(&self, ms: i64, halt: &Halt) -> bool {
        // A limit waited out, and not a page's turn.
        if ms >= 50_000 && self.0.given["waits"] == true {
            self.0.note("waits", Vec::new());
            return halt.rest(ms);
        }
        let slow = self.0.given["slow"] == true && ms <= 1_000;
        // A video's turn is a second of the clock in Kotlin's app whatever is not waited for there, and its pictures are taken
        // by it: here it passes without anybody waiting.
        if self.0.given["hears"].is_string() || (ms == 1_000 && !slow) {
            self.0.seen.lock().unwrap().late += ms;
        }
        if slow { halt.rest(ms) } else { !halt.stopped() }
    }
}

/// A step that takes a chapter's notes as Kotlin's app told it: Kotlin says nothing of how a matchup's siding is written down.
fn as_kotlin_told_it(system: &str) -> String {
    const SIDING: &str = " A matchup's siding is told as the author's (";
    const ENDS: &str = "(or Going second).";
    let Some(at) = system.find(SIDING) else {
        assert!(!system.contains("Write the playbook as you go"), "a chapter's step says how siding is written");
        return system.into();
    };
    let ends = at + system[at..].find(ENDS).expect("the words' end") + ENDS.len();
    [&system[..at], &system[ends..]].concat()
}

/// `fixtures/study/courses.json`'s model: what a step is answered by what it was told and how far it is.
struct Scripted {
    scene: Arc<Scene>,
    halt: Halt,
    /// What runs its calls, for a plan's command-line app, which goes round by itself.
    runner: Option<Box<dyn ToolRunner>>,
}

fn words(turn: &ChatTurn) -> String {
    let said = |p: &Part| if let Part::Text(t) = p { Some(t.text.clone()) } else { None };
    turn.parts.iter().filter_map(said).collect::<Vec<_>>().join("\n")
}

impl ModelBackend for Scripted {
    fn runs_own_loop(&self) -> bool {
        self.runner.is_some()
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let scene = &self.scene;
        let brief = words(&request.history[0]);
        let round = request.history.iter().filter(|t| t.role == Role::Assistant).count();
        if round == 0 {
            let tools: Vec<&str> = request.tools.iter().map(|t| t.name.as_str()).collect();
            let of = vec![
                one("system", scene.text(&as_kotlin_told_it(&request.system))),
                one("brief", scene.text(&brief)),
                one("tools", json!(tools)),
            ];
            scene.note("a step", of);
        } else {
            let last = request.history.last().expect("a turn");
            let results = last.parts.iter().filter_map(|p| if let Part::ToolResult(r) = p { Some(r) } else { None });
            // As the wire that Kotlin's was asked over says one that failed.
            let said = |r: &ToolResult| format!("{}{}", if r.is_error { "Error: " } else { "" }, r.content);
            let said = results.enumerate().map(|(i, r)| (i.to_string(), scene.text(&said(r)))).collect();
            scene.note("answered", said);
        }
        let all = request.history.iter().flat_map(|t| &t.parts).map(|p| match p {
            Part::ToolResult(r) => r.content.clone(),
            Part::Text(t) => t.text.clone(),
            _ => String::new(),
        });
        let mut told: Vec<String> = all.collect();
        told.push(request.system.clone());
        scene.seen.lock().unwrap().told.extend(told);
        if scene.cut_here() {
            while !self.halt.stopped() {
                std::thread::yield_now();
            }
            return ControlFlow::Break(());
        }
        // Another model is set while this one still answers.
        while {
            let seen = scene.seen.lock().unwrap();
            seen.turns.as_ref().is_some_and(|(at, _)| *at <= seen.points)
        } {
            std::thread::yield_now();
        }
        for (i, s) in scene.given["stumbles"].as_array().into_iter().flatten().enumerate() {
            let mut seen = scene.seen.lock().unwrap();
            let had = seen.stumbled.entry(i).or_default();
            if brief.contains(text(s, "when")) && *had < whole(&s["times"]) {
                *had += 1;
                drop(seen);
                // The wire's own reading of it is held in `neue-ai`; here are Kotlin's words for it.
                let (auth, retryable) = (s["status"] == 401, s["status"] != 401 && s["status"] != 400);
                return emit(BackendEvent::Failed { message: text(s, "says").into(), auth, retryable });
            }
        }
        let its = |r: &&Value| {
            r["when"].as_array().expect("words").iter().all(|w| brief.contains(w.as_str().expect("words")))
        };
        let rule = scene.given["model"].as_array().expect("rules").iter().find(its);
        if let Some(runner) = &mut self.runner {
            let rounds = rule.map(|r| r["rounds"].as_array().expect("rounds").clone()).unwrap_or_default();
            for (i, c) in rounds.iter().flat_map(|round| round.as_array().expect("calls")).enumerate() {
                let input = object(&c["input"].to_string());
                let (id, name) = (format!("own_{i}"), text(c, "name").into());
                let call = ToolUse { id, name, input, extra: None, extra_from: String::new() };
                let _ = runner.run(&call).expect("an answer");
            }
            let say = rule.map_or("Nothing to do.", |r| text(r, "say")).to_string();
            let turn = Some(ChatTurn::new(Role::Assistant, vec![Part::Text(Text { text: say })], 0));
            let (stop, usage) = (StopReason::End, None);
            return emit(BackendEvent::Finished { stop, turn, usage, text: String::new(), served: String::new() });
        }
        let calls = if scene.given["thinks"] == true {
            long::thinks(&brief, round, request)
        } else {
            rule.and_then(|r| r["rounds"][round].as_array().cloned()).unwrap_or_default()
        };
        let usage = Some(Usage { input: 100, output: 10, ..Usage::default() });
        let part = |(i, c): (usize, &Value)| {
            let input = object(&c["input"].to_string());
            let (id, name) = (format!("call_{round}_{i}"), text(c, "name").into());
            Part::ToolUse(ToolUse { id, name, input, extra: None, extra_from: String::new() })
        };
        let (stop, parts) = if calls.is_empty() {
            let say = rule.map_or("Nothing to do.", |r| text(r, "say"));
            emit(BackendEvent::TextDelta(say.into()))?;
            let long = rule.is_some_and(|r| r["finish"] == "length");
            (if long { StopReason::MaxTokens } else { StopReason::End }, vec![Part::Text(Text { text: say.into() })])
        } else {
            (StopReason::ToolUse, calls.iter().enumerate().map(part).collect())
        };
        let turn = Some(ChatTurn::new(Role::Assistant, parts, 0));
        emit(BackendEvent::Finished { stop, turn, usage, text: String::new(), served: String::new() })
    }
}

/// A browser over the scene's own pages.
struct Made {
    scene: Arc<Scene>,
    halt: Halt,
    at: String,
    page: Value,
    time: f64,
    plays: bool,
    frame: usize,
    alive: bool,
}

impl Made {
    fn show(&mut self, url: &str) -> Loaded {
        (self.time, self.plays, self.page) = (0.0, false, self.scene.page(url));
        self.at = self.page["lands"].as_str().unwrap_or(url).to_string();
        self.stands()
    }

    /// A page that is another as soon as it was asked for `what`.
    fn flees(&mut self, what: &str) {
        if let Some(to) = self.page["flees"][what].as_str().map(str::to_string) {
            self.show(&to);
        }
    }

    fn stands(&self) -> Loaded {
        Loaded { url: self.at.clone(), title: text(&self.page, "title").into() }
    }

    fn visit(&self, what: &str, url: &str, referrer: Option<&str>) -> Result<(), Fault> {
        self.scene.note(what, vec![one("url", url), one("from", referrer)]);
        // A page that never comes, until the study is stopped.
        let waits = self.scene.given["never"] == url;
        self.scene.seen.lock().unwrap().reached |= waits;
        if self.scene.cut_here() || waits {
            while !self.halt.stopped() {
                std::thread::yield_now();
            }
            return Err(Fault::Stopped);
        }
        let n = {
            let mut seen = self.scene.seen.lock().unwrap();
            let times = seen.opened.entry(url.to_string()).or_default();
            *times += 1;
            *times - 1
        };
        match self.scene.page(url)["fails"][n].as_str() {
            Some(why) => Err(Fault::Said(format!("The page would not load: {why}"))),
            None => Ok(()),
        }
    }

    fn list(&self, key: &str) -> Vec<Value> {
        self.page[key].as_array().cloned().unwrap_or_default()
    }
}

fn bytes(of: &Value) -> Option<Vec<u8>> {
    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let (mut out, mut held, mut bits) = (Vec::new(), 0_usize, 0);
    for b in of.as_str()?.bytes().filter(|b| *b != b'=') {
        held = held << 6 | LETTERS.iter().position(|l| *l == b).expect("base64");
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(u8::try_from(held >> bits & 255).expect("a byte"));
            held &= (1 << bits) - 1;
        }
    }
    Some(out)
}

impl WebSurface for Made {
    fn open(&mut self, url: &str, referrer: Option<&str>) -> Result<Loaded, Fault> {
        self.visit("opened", url, referrer)?;
        Ok(self.show(url))
    }

    fn here(&mut self) -> Result<Loaded, Fault> {
        Ok(self.stands())
    }

    fn asks_login(&mut self) -> Result<bool, Fault> {
        Ok(!self.page["login"].is_null() && self.scene.times(&self.at) <= whole(&self.page["login"]))
    }

    fn open_receiving(&mut self, url: &str, wanted: &dyn Fn(&str) -> bool, _: Duration) -> Result<Received, Fault> {
        self.visit("received", url, None)?;
        let sent = self.scene.times(url) > whole(&self.scene.page(url)["unsent"]);
        let loaded = self.show(url);
        assert!(
            wanted("https://www.duelingbook.com/view-replay?id=1")
                && !wanted("https://duelingbook.example/view-replay")
        );
        Ok(Received { loaded, body: self.page["sent"].as_str().filter(|_| sent).map(String::from) })
    }

    fn html(&mut self) -> Result<String, Fault> {
        Ok(text(&self.page, "html").into())
    }

    fn links(&mut self) -> Result<Vec<(String, String)>, Fault> {
        let word = |v: &Value| v.as_str().expect("words").to_string();
        Ok(self.list("links").iter().map(|l| (word(&l[0]), word(&l[1]))).collect())
    }

    fn elements(&mut self) -> Result<Vec<PageElement>, Fault> {
        let all = self.list("elements").iter().map(|e| stored(&e.to_string())).collect();
        self.flees("elements");
        Ok(all)
    }

    fn element_at(&mut self, x: i32, _: i32) -> Result<Option<PageElement>, Fault> {
        Ok(self.list("elements").iter().map(|e| stored::<PageElement>(&e.to_string())).find(|e| e.handle == x))
    }

    fn press(&mut self, handle: i32, judge: Judge<'_>) -> Result<Option<String>, Fault> {
        // What stands there by then, which may be more than was listed.
        self.flees("press");
        let mut all: Vec<PageElement> = self.elements()?.into_iter().filter(|e| e.handle == handle).collect();
        all.extend(self.list("reaches").iter().map(|e| stored(&e.to_string())));
        if let Some(why) = judge(&all, &self.stands()) {
            return Ok(Some(why));
        }
        self.scene.note("pressed", vec![one("ref", handle)]);
        let to = self.page["press"][handle.to_string()].clone();
        if let Some(url) = to["goes"].as_str() {
            self.show(url);
        }
        if let Some(shows) = to["shows"].as_str() {
            self.page = self.scene.page(shows);
        }
        Ok(None)
    }

    fn scroll(&mut self, down: bool) -> Result<(), Fault> {
        self.scene.note("scrolled", vec![one("down", down)]);
        Ok(())
    }

    fn screenshot(&mut self) -> Result<Vec<u8>, Fault> {
        self.flees("screenshot");
        Ok(b"a picture of the page".to_vec())
    }

    fn has_video(&mut self) -> Result<bool, Fault> {
        Ok(!self.page["video"].is_null())
    }

    fn pictures(&mut self) -> Vec<PageImage> {
        let all = self.list("pictures").iter().map(|p| stored(&p.to_string())).collect();
        self.flees("pictures");
        all
    }

    fn marked_html(&mut self) -> Result<String, Fault> {
        let marked = self.page["marked"].as_str().map(String::from);
        let text = marked.map_or_else(|| self.html(), Ok);
        self.flees("text");
        text
    }

    fn resource(&mut self, url: &str) -> Result<Option<Vec<u8>>, Fault> {
        Ok(self.list("pictures").iter().find(|p| p["src"] == url).and_then(|p| bytes(&p["bytes"])))
    }

    fn video(&mut self) -> Result<Option<Video>, Fault> {
        let v = &self.page["video"];
        if v.is_null() {
            return Ok(None);
        }
        let duration = v["duration"].as_f64().unwrap_or(0.0);
        if self.plays {
            let most = v["stalls"].as_f64().unwrap_or(duration);
            self.time = most.min(self.time + v["step"].as_f64().expect("a step"));
        }
        let ended = self.plays && duration > 0.0 && self.time >= duration;
        let frame = text(v, "frame").into();
        let (paused, protected) = (!self.plays, v["protected"] == true);
        // The course goes on to another page by itself, so long into it, and plays that one's.
        let leaves = v["leaves"][0].as_f64().is_some_and(|at| self.plays && self.time >= at);
        let said = Video { frame, duration, time: self.time, ended, paused, protected, ..Video::default() };
        if let Some(to) = v["leaves"][1].as_str().filter(|_| leaves).map(str::to_string) {
            self.show(&to);
            self.plays = true;
            // A page that goes just as it is asked answers nothing.
            if self.page["silent"] == true {
                return Err(Fault::Said("The page went away.".into()));
            }
        }
        Ok(Some(said))
    }

    fn captions(&mut self) -> Result<Vec<(f64, String)>, Fault> {
        // A player may load its captions as it plays.
        let after = &self.page["video"]["after"];
        let cues = if self.time > 0.0 && after.is_array() { after } else { &self.page["video"]["captions"] };
        let cues = cues.as_array().cloned().unwrap_or_default();
        Ok(cues.iter().map(|c| (c[0].as_f64().expect("when"), c[1].as_str().expect("words").to_string())).collect())
    }

    fn listen(&mut self, rate: f64) -> Result<String, Fault> {
        self.scene.note("played", vec![one("rate", rate)]);
        (self.time, self.plays) = (0.0, true);
        Ok(self.page["video"]["listens"].as_str().unwrap_or("ok").into())
    }

    fn take_sound(&mut self) -> Result<Vec<Vec<u8>>, Fault> {
        // What the recorder held as it was stopped comes after.
        let part = if self.plays { &self.page["sound"] } else { &self.page["last"] };
        Ok(if self.scene.given["hears"].is_string() && self.page["video"]["listens"].is_null() {
            vec![part.as_str().unwrap_or("sound").as_bytes().to_vec()]
        } else {
            Vec::new()
        })
    }

    fn stop_listening(&mut self) -> Result<(), Fault> {
        self.plays = false;
        Ok(())
    }

    fn video_frame(&mut self, _: f64) -> Result<Option<Vec<u8>>, Fault> {
        let frames = self.page["video"]["frames"].as_array().cloned().unwrap_or_default();
        if frames.is_empty() {
            return Ok(None);
        }
        self.frame += 1;
        Ok(bytes(&frames[(self.frame - 1) % frames.len()]))
    }

    fn alive(&mut self) -> bool {
        self.alive
    }

    fn close(&mut self) {
        if self.alive {
            self.scene.note("closed the browser", Vec::new());
        }
        self.alive = false;
    }
}

/// An app over a folder that another was open on, or a new one.
fn opens(cards: &CardIndex, played: &Played, data: Option<DataRoot>) -> Window {
    let mut w = Window::bare(Form::Desk, (1280, 800), 1.0);
    if let Some(root) = data {
        w.hands.app.folder = Some(root);
    }
    let app = &mut w.hands.app;
    app.builder.cards = Arc::new(CardIndex::build(cards.cards().to_vec()));
    app.builder.today = day(library::now());
    let of = |ns: &[usize]| ns.iter().map(|n| cards.cards()[n - 1].id).collect::<Vec<_>>();
    let deck = Deck { main: of(&[1, 1, 1, 2, 2, 13, 4, 6]), extra: of(&[8]), side: Vec::new() };
    let at = library::now();
    let (id, name) = ("lantern-deck".to_string(), "Lanterns".to_string());
    let entry = DeckEntry { id: id.clone(), name, deck, created_at: at, updated_at: at, notes: String::new() };
    decks::put(app.library.as_deref().unwrap(), &StoredDeck { entry, extended: None }).expect("kept");
    app.update_settings(|s| {
        s.ai = stored(r#"{"connections":[{"id":"made-up","provider":"custom","model":"made-up","baseUrl":"http://127.0.0.1:1/v1"}],"active":"made-up"}"#);
    });
    assert!(library::load(app, &id));
    study::opened_by(app, Arc::new(played.clone()));
    w
}

fn studies<T>(w: &mut Window, does: impl FnOnce(&mut Studies, &mut neue_pages::shell::App) -> T) -> T {
    w.hands.app.with(does)
}

fn settle(w: &mut Window, played: &Played, what: &str, done: impl Fn(&mut Window) -> bool) {
    let begun = Instant::now();
    loop {
        w.settled();
        if done(w) {
            return;
        }
        std::thread::yield_now();
        if begun.elapsed() > Duration::from_mins(2) {
            let seen = played.0.seen.lock().unwrap();
            let last: Vec<String> =
                seen.log.iter().rev().take(4).map(|l| l.to_string().chars().take(500).collect()).collect();
            panic!("{}, cut at {:?}, {what} never came:\n{}", played.0.given["name"], seen.cut, last.join("\n"));
        }
    }
}

/// What the person sees now.
fn stands(w: &mut Window, played: &Played, name: &str) {
    let (shown, course) = studies(w, |s, _| (s.shown(), s.courses().into_iter().next()));
    let review = w.hands.app.with(|host: &mut Host, _| host.talk.review.lock().unwrap().clone());
    let texts = |all: &[String]| Value::Array(all.iter().map(|t| played.0.text(t)).collect());
    let line = played.0.text(&shown.line);
    let problem = shown.problem.map_or(Value::Null, |p| played.0.text(&p));
    let note = played.0.text(course.as_ref().map_or("", |c| c.note.as_str()));
    let state = course.map(|c| match c.state {
        CourseState::Studying => "STUDYING",
        CourseState::Paused => "PAUSED",
        CourseState::Blocked => "BLOCKED",
        CourseState::Done => "DONE",
    });
    let review = review.map(|r| {
        let one = |c: &neue_core::ai::memory::memory_review::MemoryChange| {
            json!({ "path": c.path, "added": texts(&c.added), "removed": texts(&c.removed) })
        };
        r.changes.iter().map(one).collect::<Vec<_>>()
    });
    let of = json!({ "line": line, "problem": problem, "awaiting": shown.awaiting_login, "state": state, "note": note, "review": review });
    played.0.note(name, of.as_object().unwrap().clone().into_iter().collect());
}

/// A line as the exporter writes it: its keys in order, but for a long text's sum, which comes before its length.
fn written(v: &Value) -> String {
    match v {
        Value::Object(o) if o.contains_key("sha256") => {
            format!("{{\"sha256\":{},\"length\":{}}}", v["sha256"], v["length"])
        }
        Value::Object(o) => {
            let fields = o.iter().map(|(k, v)| format!("{}:{}", Value::from(k.as_str()), written(v)));
            format!("{{{}}}", fields.collect::<Vec<_>>().join(","))
        }
        Value::Array(all) => format!("[{}]", all.iter().map(written).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

struct Ran {
    log: Vec<Value>,
    left: BTreeMap<String, Value>,
    points: usize,
    /// How far the scene's clock had gone ahead by its end.
    late: i64,
}

fn new_same() -> Same {
    Same::new(day(library::now()), Vec::new())
}

/// An app with one scene's files, nothing begun yet.
fn begun(cards: &CardIndex, given: &Value, cut: Option<usize>) -> (Played, Window) {
    let seen = Seen {
        log: Vec::new(),
        same: new_same(),
        points: 0,
        cut,
        stops: None,
        turns: None,
        reached: false,
        opened: HashMap::new(),
        stumbled: HashMap::new(),
        late: 0,
        told: Vec::new(),
        heard: String::new(),
        asks: Vec::new(),
        ends: None,
    };
    let played = Played(Arc::new(Scene { given: given.clone(), seen: Mutex::new(seen) }));
    let w = opens(cards, &played, None);
    let root = w.hands.app.folder.clone().expect("a folder");
    for (path, said) in given["files"].as_object().into_iter().flatten() {
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        root.write(path, said.as_str().expect("text").as_bytes()).expect("written");
    }
    (played, w)
}

fn runs(w: &mut Window) -> bool {
    studies(w, |s, _| s.runs())
}

/// The person pastes the address, logs in and presses Begin.
fn begins(w: &mut Window, played: &Played, start: &str) {
    assert!(studies(w, |s, app| s.prepare(app, start)).is_some(), "not prepared");
    settle(w, played, "the login", |w| {
        let opened = played.0.seen.lock().unwrap().log.iter().any(|l| l["did"] == "opened the browser");
        opened && studies(w, |s, _| s.shown().awaiting_login)
    });
    stands(w, played, "prepared");
    studies(w, Studies::begin);
}

/// One thing done with the replay library, and what is there after.
fn shelf(w: &mut Window, played: &Played, step: &Value) {
    let app = &mut w.hands.app;
    let entry = |app: &neue_pages::shell::App, key: &str| {
        ReplayShelf::entries(app).into_iter().find(|e| e.id == text(step, key)).expect("one of that id")
    };
    app.notes = neue_pages::shell::Notes::default();
    let mut words = None;
    app.with(|shelf: &mut ReplayShelf, app| {
        shelf.said = None;
        if step["add"].is_string() {
            shelf.add(app, text(step, "add"), text(step, "note"));
        } else if step["search"].is_string() {
            let all = ReplayShelf::entries(app);
            let found = shelf.search(app, &all, text(step, "search"));
            let line = |e: &neue_core::ai::course::replay_library::Entry| {
                format!("{} {} {} {}", e.id, e.label(), e.games, e.note)
            };
            words = Some(found.iter().map(line).collect::<Vec<_>>().join("\n"));
        } else if step["words"].is_string() {
            words = ReplayShelf::words(app, &entry(app, "words"));
        } else if step["notes"].is_string() {
            words = ReplayShelf::notes(app, &entry(app, "notes"));
        } else if step["remove"].is_string() {
            shelf.remove(app, &entry(app, "remove")).expect("written");
        } else {
            shelf.play(app, &entry(app, "play"), number(step, "n").expect("a game"));
        }
    });
    let plays = step["play"].is_string();
    settle(w, played, "the library", |w| {
        let noted = w.hands.app.notes.said().is_some();
        let (adding, said) = w.hands.app.with(|s: &mut ReplayShelf, _| (s.adding().is_some(), s.said.is_some()));
        !adding && (!plays || noted || said)
    });
    let text = |t: Option<String>| t.map_or(Value::Null, |t| played.0.text(&t));
    let note = w.hands.app.notes.said().map(|n| n.words().to_string());
    let table = w.hands.app.with(|d: &mut Duels, _| {
        d.replay.as_ref().map(|r| format!("{}, {} entries", r.record.name, r.record.entries.len()))
    });
    let (said, version) = w.hands.app.with(|s: &mut ReplayShelf, _| (s.said.clone(), s.version));
    let of = json!({ "step": step, "said": text(said), "words": text(words), "version": version, "note": text(note), "table": text(table) });
    played.0.note("the library", of.as_object().unwrap().clone().into_iter().collect());
}

/// One sitting of the course's exam, stopped on the way or with another model set on it, as `how` says.
fn sits(w: &mut Window, played: &Played, how: &Value) {
    let root = w.hands.app.folder.clone().expect("a folder");
    for (path, said) in how["write"].as_object().into_iter().flatten() {
        root.write(path, said.as_str().expect("text").as_bytes()).expect("written");
    }
    {
        let mut seen = played.0.seen.lock().unwrap();
        let points = seen.points;
        seen.reached = false;
        seen.stops = how["stop"].as_u64().map(|_| points + whole(&how["stop"]));
        seen.turns = how["model"].as_object().map(|m| (points + whole(&m["at"]), m["to"].as_str().unwrap().into()));
    }
    let its = course(w);
    studies(w, |s, app| s.sit(app, &its, how["as"] == "control"));
    if how["stop"].is_u64() {
        settle(w, played, "the stop", |_| played.0.seen.lock().unwrap().reached);
        studies(w, |s, _| s.stop_exam());
    }
    settle(w, played, "the exam's end", |w| {
        let to = {
            let seen = played.0.seen.lock().unwrap();
            seen.turns.clone().filter(|(at, _)| *at <= seen.points)
        };
        if let Some((_, to)) = to {
            w.hands.app.update_settings(|s| s.ai.connections[0].model = to);
            w.settled();
            played.0.seen.lock().unwrap().turns = None;
        }
        !studies(w, |s, _| s.exam()).running
    });
    let (sat, monitor) = studies(w, |s, _| (s.exam(), s.monitor()));
    let shown = monitor.written.iter().filter(|w| w.kind == "exam");
    let shown: Vec<Value> = shown.map(|w| played.0.text(&format!("{} | {}\n{}", w.place, w.title, w.text))).collect();
    let (line, course) = (played.0.text(&sat.line), played.0.text(&sat.course));
    let of = json!({ "as": how["as"], "line": line, "control": sat.control, "course": course, "shown": shown });
    played.0.note("sat", of.as_object().unwrap().clone().into_iter().collect());
}

/// Every file of Ai's own, said the same on every run.
fn files_of(root: &DataRoot) -> BTreeMap<String, Value> {
    let mut files = BTreeMap::new();
    for file in root.files("ai").expect("listed") {
        if file.starts_with("ai/traces/") {
            continue;
        }
        let read = root.read(&file).expect("read");
        let said = if matches!(file.rsplit('.').next(), Some("png" | "jpg")) {
            Value::String(sum(&read))
        } else {
            let mut said = undated(&unnamed(&String::from_utf8(read).expect("text")));
            if file.ends_with("/pace.txt") {
                said = format!("<day>{}", said.trim_start_matches(|c: char| c.is_ascii_digit()));
            }
            plain(&mut new_same(), &Value::String(said))
        };
        files.insert(unnamed(&file), said);
    }
    files
}

/// One scene played once, cut off at its `cut`th page or answer when there is one.
fn play(cards: &CardIndex, given: &Value, cut: Option<usize>) -> Ran {
    let (played, mut w) = begun(cards, given, cut);
    let root = w.hands.app.folder.clone().expect("a folder");
    // The first app's folder, for as long as the second is open on it.
    let mut first = None;
    if given["how"] == "reopen" {
        studies(&mut w, Studies::reopen);
    } else {
        begins(&mut w, &played, text(given, "start"));
    }
    if cut.is_some() {
        settle(&mut w, &played, "the cut", |_| played.0.seen.lock().unwrap().reached);
        study::shut(&mut w.hands.app);
        settle(&mut w, &played, "its end", |w| !runs(w));
        stands(&mut w, &played, "closed");
        let Window { hands, dir } = w;
        drop(hands);
        w = opens(cards, &played, Some(root.clone()));
        first = Some(dir);
        studies(&mut w, Studies::reopen);
    }
    let mut left = 3;
    loop {
        settle(&mut w, &played, "the end", |w| !runs(w));
        let again = given["again"].as_str();
        if again == Some("begin")
            && played.0.seen.lock().unwrap().log.last().is_some_and(|l| l["did"] == "closed the browser")
        {
            // Logged out: the browser is opened again for the person.
            let begun = Instant::now();
            while begun.elapsed() < Duration::from_millis(60) {
                w.settled();
            }
        }
        stands(&mut w, &played, "over");
        let blocked = studies(&mut w, |s, _| s.courses()[0].state == CourseState::Blocked);
        if again.is_none() || left == 0 || !blocked {
            break;
        }
        left -= 1;
        studies(&mut w, |s, app| if again == Some("begin") { s.begin(app) } else { s.resume(app) });
    }
    for step in given["shelf"].as_array().into_iter().flatten() {
        shelf(&mut w, &played, step);
    }
    for how in given["sits"].as_array().into_iter().flatten() {
        sits(&mut w, &played, how);
    }
    let files = files_of(&root);
    drop((w, first));
    let mut seen = played.0.seen.lock().unwrap();
    Ran { log: std::mem::take(&mut seen.log), left: files, points: seen.points, late: seen.late }
}

/// [`play`], from beginning to end on one day of the scene's own clock, which goes ahead of this computer's: pages are counted by the day,
/// so one that a midnight falls into is played again (B1450).
fn on_one_day(cards: &CardIndex, given: &Value, cut: Option<usize>) -> Ran {
    let day = |late: i64| library::now().saturating_add(late).div_euclid(86_400_000);
    loop {
        let begun = day(0);
        let ran = play(cards, given, cut);
        // No scene is long: one that is would be played until its midnight has passed.
        assert!(ran.late < 600_000, "{} ms", ran.late);
        if day(ran.late) == begun {
            return ran;
        }
    }
}

/// The day a course's pages were counted on, said the same on every day.
fn undated(text: &str) -> String {
    const KEY: &str = "\"loadsDay\": ";
    text.split(KEY)
        .enumerate()
        .map(|(i, part)| {
            let day = part.trim_start_matches(|c: char| c.is_ascii_digit());
            if i == 0 || day.len() == part.len() { part.to_string() } else { format!("<day>{day}") }
        })
        .collect::<Vec<_>>()
        .join(KEY)
}

fn folder() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/study")
}

fn read(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(folder().join(name)).expect("the fixture")).expect("JSON")
}

/// The first few lines that differ.
fn differ(theirs: &[Value], ours: &[Value]) -> Vec<String> {
    let mut out = Vec::new();
    for i in 0..theirs.len().max(ours.len()) {
        let (a, b) = (theirs.get(i), ours.get(i));
        if a != b {
            let fields = |v: Option<&Value>| v.and_then(Value::as_object).cloned().unwrap_or_default();
            let (x, y) = (fields(a), fields(b));
            out.push(format!(" line {i}, {}:", x.get("did").or(y.get("did")).unwrap_or(&Value::Null)));
            for key in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                if x.get(key) != y.get(key) {
                    out.push(format!("  {key}\n   kotlin {:?}\n   rust   {:?}", x.get(key), y.get(key)));
                }
            }
        }
        if out.len() > 8 {
            break;
        }
    }
    out
}

fn left(all: &Value) -> BTreeMap<String, Value> {
    all.as_object().expect("files").iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn files_differ(theirs: &BTreeMap<String, Value>, ours: &BTreeMap<String, Value>) -> Vec<String> {
    let mut keys: Vec<&String> = theirs.keys().chain(ours.keys()).collect();
    keys.sort();
    keys.dedup();
    let wrong = keys.into_iter().filter(|k| theirs.get(*k) != ours.get(*k));
    wrong.map(|k| format!(" file {k}\n   kotlin {:?}\n   rust   {:?}", theirs.get(k), ours.get(k))).collect()
}

/// Kotlin keeps the first 400 letters of a chapter's line as a number's proof, and in one chapter they end before the number: here they are
/// the ones that hold it.
fn proof_with_its_number(left: &mut Value) {
    const KEPT: &str = "\"excerpt\":\"";
    let Some(ledger) = left.get_mut("ai/evidence/lantern-deck.json") else { return };
    let Some(text) = ledger.as_str().filter(|t| t.contains("wins 62% of openings (per")) else { return };
    let at = text.find(KEPT).expect("its proof") + KEPT.len();
    let ends = at + text[at..].find('"').expect("the proof's end");
    if text[at..ends].contains("62%") {
        return;
    }
    let held = "the colossus on until with live trade card the then harbour and single and a so next for the they the for the open ward \
                answer stays never set hold card the turn a warden commit keeper the colossus on until with live trade card the then \
                harbour and single Lantern Warden wins 62% of openings.\\n";
    *ledger = [&text[..at], held, &text[ends..]].concat().into();
}

/// The scenes with everything both tests need of them.
fn scenes() -> (CardIndex, Vec<(Value, Value)>) {
    let (given, played) = (read("courses.json"), read("played.json"));
    let cards = CardIndex::build(played["cards"].as_array().expect("cards").iter().map(card).collect());
    let only = std::env::var("NEUE_STUDY_ONLY").unwrap_or_default();
    let all = given["scenes"].as_array().expect("scenes").iter().filter(|s| text(s, "name").contains(&only));
    let pairs = all.map(|s| {
        let theirs = played["scenes"].as_array().unwrap().iter().find(|p| p["name"] == s["name"]);
        let mut s = s.clone();
        s["deaf"] = given["deaf"].clone();
        let mut theirs = theirs.unwrap_or_else(|| panic!("not played")).clone();
        proof_with_its_number(&mut theirs["left"]);
        (s, theirs)
    });
    (cards, pairs.collect())
}

#[test]
fn a_course_is_studied_as_kotlin_studied_it() {
    let (cards, scenes) = scenes();
    let mut wrong = Vec::new();
    for (given, theirs) in &scenes {
        let mut theirs = theirs.clone();
        if given["name"] == "logged out under a tool" {
            // Kotlin still reads the page that asked to log in, when it is asked again: here it is not one the study may read.
            let after = theirs["log"].as_array_mut().unwrap().iter_mut().filter(|l| l["did"] == "answered").nth(1);
            after.expect("a read after it")["0"] =
                "Error: browser_read failed: The course asked to log in again. Stop here: \
                                                    the study waits for the person."
                    .into();
        }
        let ours = on_one_day(&cards, given, None);
        let mut found = differ(theirs["log"].as_array().unwrap(), &ours.log);
        found.extend(files_differ(&left(&theirs["left"]), &ours.left));
        if !found.is_empty() {
            wrong.push(format!("== {}\n{}", given["name"], found.join("\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// Cut off wherever it waits, the app closed there and opened again: what Kotlin leaves, byte for byte.
#[test]
fn a_study_cut_off_anywhere_goes_on_as_kotlins_does() {
    let (cards, scenes) = scenes();
    let mut wrong = Vec::new();
    for (given, theirs) in scenes.iter().filter(|(given, _)| given["cuts"] == true) {
        let whole = left(&theirs["left"]);
        let cuts = theirs["cuts"].as_array().expect("cuts");
        assert_eq!(on_one_day(&cards, given, None).points, cuts.len(), "as many places to be cut at");
        for cut in cuts {
            let at = usize::try_from(cut["at"].as_u64().unwrap()).unwrap();
            let ours = on_one_day(&cards, given, Some(at));
            let mut expected = whole.clone();
            expected.extend(left(&cut["left"]));
            for gone in cut["gone"].as_array().into_iter().flatten() {
                expected.remove(gone.as_str().unwrap());
            }
            let mut found = files_differ(&expected, &ours.left);
            let log: Vec<String> = ours.log.iter().map(written).collect();
            let log = log.join("\n");
            if cut["log"] != sum(log.as_bytes()) {
                if let Ok(out) = std::env::var("NEUE_TOOLS_WHOLE") {
                    std::fs::write(std::path::Path::new(&out).join(format!("cut-{at}")), &log).unwrap();
                }
                found.push(" what it was told and asked".into());
            }
            if !found.is_empty() {
                wrong.push(format!("== cut at {at}\n{}", found.join("\n")));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong\n{}",
        wrong.len(),
        wrong.iter().take(6).cloned().collect::<Vec<_>>().join("\n\n")
    );
}

/// The short course, with `also` changed in it.
fn short(also: &[(&str, Value)]) -> (CardIndex, Value, Value) {
    let (cards, scenes) = scenes();
    let (mut given, theirs) = scenes.into_iter().find(|(given, _)| given["cuts"] == true).expect("the short course");
    for (key, value) in also {
        given[*key] = value.clone();
    }
    (cards, given, theirs)
}

/// The course as it is kept. None is there to read only for the moment in which Windows puts a new file in the old one's place.
fn course(w: &mut Window) -> course::Course {
    let begun = Instant::now();
    loop {
        if let Some(course) = studies(w, |s, _| s.courses().into_iter().next()) {
            return course;
        }
        assert!(begun.elapsed() < Duration::from_mins(1), "no course is there");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Pause waits for the job, which saves nothing over it, and Go on takes the part up again: the same files as Kotlin leaves
/// when it is cut off in the same place.
#[test]
fn pause_waits_for_the_job_and_go_on_takes_the_part_up_again() {
    let (cards, given, theirs) = short(&[]);
    for at in [1, 4, 6, 9] {
        let (played, mut w) = begun(&cards, &given, Some(at));
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the cut", |_| played.0.seen.lock().unwrap().reached);
        studies(&mut w, Studies::pause);
        // Pressed while it still ends: it is paused all the same, and goes on after.
        settle(&mut w, &played, "Paused", |w| !runs(w) && studies(w, |s, _| s.shown().line) == "Paused.");
        assert_eq!(course(&mut w).state, CourseState::Paused);
        assert_eq!(played.0.seen.lock().unwrap().log.last().unwrap()["did"], "closed the browser");
        studies(&mut w, Studies::resume);
        settle(&mut w, &played, "the end", |w| !runs(w));
        assert_eq!(course(&mut w).state, CourseState::Done, "paused at {at}");
        let mut expected = left(&theirs["left"]);
        expected.extend(left(&theirs["cuts"][at - 1]["left"]));
        let ours = files_of(&w.hands.app.folder.clone().unwrap());
        assert_eq!(files_differ(&expected, &ours), Vec::<String>::new(), "paused at {at}");
    }
}

/// Stop is for good: the browser closed, what it wrote reviewed, and nothing begun by itself after.
#[test]
fn stop_is_for_good_and_what_it_wrote_is_reviewed() {
    let (cards, given, _) = short(&[]);
    // Cut in the guide's own part, so that there is something written to review.
    let mut wrote = false;
    for at in [5, 27, 29, 31] {
        let (played, mut w) = begun(&cards, &given, Some(at));
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the cut", |_| played.0.seen.lock().unwrap().reached);
        studies(&mut w, Studies::stop);
        settle(&mut w, &played, "the stop", |w| !runs(w) && studies(w, |s, _| s.shown().current.is_none()));
        let c = course(&mut w);
        assert_eq!((c.state, c.note.is_empty()), (CourseState::Blocked, false));
        let review = w.hands.app.with(|host: &mut Host, _| host.talk.review.lock().unwrap().clone());
        let root = w.hands.app.folder.clone().unwrap();
        let guide = root.read("ai/guides/lantern-deck.md").is_ok();
        // Its playbook is written before its guide, and is reviewed as well (B1396).
        let playbook = root.read("ai/playbooks/lantern-deck.json").is_ok();
        assert_eq!(review.is_some(), guide || playbook, "stopped at {at}");
        wrote |= guide;
        let steps = played.0.seen.lock().unwrap().log.len();
        studies(&mut w, Studies::reopen);
        for _ in 0..5 {
            w.settled();
        }
        assert!(!runs(&mut w));
        assert_eq!(played.0.seen.lock().unwrap().log.len(), steps, "it goes on by itself");
    }
    assert!(wrote, "no cut fell after the guide was written in");
}

/// Told to forget, a course whose file cannot be read is stopped by nobody, so it is told of; a folder without a course is none.
#[test]
fn a_course_that_cannot_be_read_is_told_of_as_all_is_forgotten() {
    let (cards, given, _) = short(&[]);
    let (_, mut w) = begun(&cards, &given, None);
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/courses/none").expect("made");
    assert_eq!(studies(&mut w, |s, _| s.let_go(true)), 0);
    root.create_dir("ai/courses/one").expect("made");
    root.write("ai/courses/one/course.json", b"{}").expect("written");
    let _held = held(&root, "ai/courses/one/course.json");
    assert_eq!(studies(&mut w, |s, _| s.let_go(true)), 1);
}

/// Who the person made Ai, held for a moment as a study asks for it, is left as it is, and the study goes on (B1418).
#[test]
fn a_study_never_writes_over_who_ai_is() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, None);
    let root = root_of(&w);
    root.create_dir("ai").expect("made");
    root.write("ai/SOUL.md", b"# Lantern\n\nKind, and never in a hurry.\n").expect("written");
    root.refuse("ai/SOUL.md", 1);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    assert_eq!(course(&mut w).state, CourseState::Done);
    assert_eq!(root.read("ai/SOUL.md").expect("there"), b"# Lantern\n\nKind, and never in a hurry.\n");
}

/// A limit is waited out where it stands, and Try now goes on from the same part.
#[test]
fn a_limit_is_waited_out_and_try_now_goes_on() {
    let limit =
        json!([{ "when": "master chapter 1 of", "times": 8, "status": 429, "says": "HTTP 429: Rate limit reached" }]);
    let (cards, given, theirs) = short(&[("waits", true.into()), ("stumbles", limit)]);
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    for nth in 1..=2 {
        settle(&mut w, &played, "the limit", |w| {
            // Go on begins the count of tries again.
            let waits = |l: &&Value| l["did"] == "waits";
            course(w).tries == 1 && played.0.seen.lock().unwrap().log.iter().filter(waits).count() == nth
        });
        let shown = studies(&mut w, |s, _| s.shown().line);
        assert!(shown.starts_with("Stopped: HTTP 429") && shown.contains("It goes on by itself"), "{shown}");
        studies(&mut w, Studies::try_now);
        // Pressed again while the wait still ends, it is begun once.
        studies(&mut w, Studies::try_now);
    }
    // Between the wait's end and the job begun again none runs, though the study is not over.
    settle(&mut w, &played, "the end", |w| !runs(w) && course(w).state != CourseState::Studying);
    assert_eq!(course(&mut w).state, CourseState::Done);
    let ours = files_of(&w.hands.app.folder.clone().unwrap());
    let notes = "ai/courses/<course>/notes/1.md";
    assert_eq!(ours[notes], theirs["left"][notes], "a part tried again is noted once");
}

/// Try now pressed twice, the limit met again, then Pause or Stop: it ends there, and no press left over begins it again (B343).
#[test]
fn a_press_left_over_never_begins_a_study_again_after_pause_or_stop() {
    let limit =
        json!([{ "when": "master chapter 1 of", "times": 40, "status": 429, "says": "HTTP 429: Rate limit reached" }]);
    let (cards, given, _) = short(&[("waits", true.into()), ("stumbles", limit)]);
    for (ends, state) in
        [(Studies::pause as fn(&mut Studies, &mut _), CourseState::Paused), (Studies::stop, CourseState::Blocked)]
    {
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        let waits = |played: &Played| played.0.seen.lock().unwrap().log.iter().filter(|l| l["did"] == "waits").count();
        settle(&mut w, &played, "the limit", |_| waits(&played) == 1);
        studies(&mut w, Studies::try_now);
        studies(&mut w, Studies::try_now);
        settle(&mut w, &played, "the limit again", |w| waits(&played) == 2 && course(w).tries == 1);
        studies(&mut w, ends);
        settle(&mut w, &played, "its end", |w| !runs(w));
        for _ in 0..20 {
            w.settled();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!runs(&mut w) && waits(&played) == 2, "it was begun again");
        assert_eq!(course(&mut w).state, state);
    }
}

/// Every file of the app's that is of the deck.
fn of_the_deck(w: &Window) -> Vec<String> {
    let all = files_of(&w.hands.app.folder.clone().expect("a folder"));
    let ours = |path: &&String| path.contains("lantern-deck");
    all.keys().filter(ours).cloned().collect()
}

/// A deck deleted ends the study of a course for it where it is: what was written of the deck goes with it, nothing is written
/// after, and the course waits to be pointed at another (B342).
#[test]
fn a_deck_deleted_ends_its_study_and_leaves_nothing_of_it() {
    let (cards, given, _) = short(&[]);
    let mut wrote = false;
    for at in [1, 5, 12, 27, 29, 31] {
        let (played, mut w) = begun(&cards, &given, Some(at));
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the cut", |_| played.0.seen.lock().unwrap().reached);
        wrote |= !of_the_deck(&w).is_empty();
        library::delete(&mut w.hands.app, "lantern-deck").expect("deleted");
        assert_eq!(of_the_deck(&w), Vec::<String>::new(), "at once, cut at {at}");
        // A press meanwhile begins nothing.
        studies(&mut w, Studies::resume);
        settle(&mut w, &played, "its end", |w| {
            !runs(w) && studies(w, |s, _| s.shown().line) == "Its deck was deleted."
        });
        let steps = played.0.seen.lock().unwrap().log.len();
        studies(&mut w, Studies::resume);
        studies(&mut w, Studies::reopen);
        for _ in 0..20 {
            w.settled();
            std::thread::sleep(Duration::from_millis(3));
        }
        assert!(!runs(&mut w) && played.0.seen.lock().unwrap().log.len() == steps, "it went on, cut at {at}");
        assert_eq!(of_the_deck(&w), Vec::<String>::new(), "cut at {at}");
        let c = course(&mut w);
        assert_eq!((c.state, c.note.as_str(), c.reviewed), (CourseState::Blocked, "Its deck was deleted.", true));
        let review = w.hands.app.with(|host: &mut Host, _| host.talk.review.lock().unwrap().clone());
        assert!(review.is_none(), "its Undo would write the guide again");
        // Pointed at another deck, it goes on for that one.
        let deck = Deck { main: vec![cards.cards()[0].id], ..Deck::default() };
        let (id, name) = ("other-deck".to_string(), "Other".to_string());
        let entry = DeckEntry { id: id.clone(), name, deck, created_at: 1, updated_at: 1, notes: String::new() };
        decks::put(w.hands.app.library.as_deref().unwrap(), &StoredDeck { entry, extended: None }).expect("kept");
        assert_eq!(studies(&mut w, |s, _| s.repoint(&c.id, (&id, "Other"), std::slice::from_ref(&id))), None);
        assert_eq!((course(&mut w).note, studies(&mut w, |s, _| s.shown().line)), (String::new(), String::new()));
        played.0.seen.lock().unwrap().cut = None;
        studies(&mut w, Studies::reopen);
        studies(&mut w, Studies::resume);
        settle(&mut w, &played, "it going on", |w| !runs(w) && course(w).state == CourseState::Done);
        assert_eq!(of_the_deck(&w), Vec::<String>::new(), "cut at {at}");
    }
    assert!(wrote, "no cut fell after something of the deck was written");
}

/// A study at its end, its review on screen, as the deck goes: the review goes too, and the course is done yet (improve-a's).
#[test]
fn a_finished_course_is_done_yet_when_its_deck_goes_and_its_review_is_not() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    let review = |w: &mut Window| w.hands.app.with(|host: &mut Host, _| host.talk.review.lock().unwrap().is_some());
    settle(&mut w, &played, "its review", |w| !runs(w) && review(w));
    library::delete(&mut w.hands.app, "lantern-deck").expect("deleted");
    assert!(!review(&mut w), "its Undo would write the guide again");
    w.settled();
    assert_eq!((course(&mut w).state, course(&mut w).reviewed), (CourseState::Done, true));
    assert_eq!(of_the_deck(&w), Vec::<String>::new());
}

/// Another device deletes the deck, and a sync brings that here: the study ends as it does for the person's own press (B342).
#[test]
fn a_deck_another_device_deletes_ends_its_study_too() {
    let (cards, given, _) = short(&[]);
    let place = tempfile::tempdir().expect("a folder");
    let (played, mut w) = begun(&cards, &given, Some(29));
    meets(&mut w.hands.app, "Desk", place.path());
    let mut other = Window::bare(Form::Desk, (1280, 800), 1.0);
    let theirs = &mut other.hands.app;
    meets(theirs, "Phone", place.path());
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the cut", |_| played.0.seen.lock().unwrap().reached);
    assert!(!of_the_deck(&w).is_empty());
    decks::delete(theirs.library.as_ref().unwrap(), "lantern-deck").expect("deleted");
    sync::sync_now(theirs);
    synced(theirs);
    let app = &mut w.hands.app;
    sync::sync_now(app);
    synced(app);
    assert_eq!(decks::by_id(app.library.as_deref().unwrap(), "lantern-deck").expect("read"), None);
    settle(&mut w, &played, "its end", |w| !runs(w) && studies(w, |s, _| s.shown().line) == "Its deck was deleted.");
    assert_eq!(of_the_deck(&w), Vec::<String>::new());
    assert_eq!((course(&mut w).state, course(&mut w).reviewed), (CourseState::Blocked, true));
}

/// Deleted while the app was closed, by another device: the study is not begun for it as the app opens.
#[test]
fn a_study_is_not_gone_on_with_for_a_deck_that_is_gone() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, Some(6));
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the cut", |_| played.0.seen.lock().unwrap().reached);
    study::shut(&mut w.hands.app);
    settle(&mut w, &played, "its end", |w| !runs(w));
    assert_eq!(course(&mut w).state, CourseState::Studying);
    decks::delete(w.hands.app.library.as_deref().unwrap(), "lantern-deck").expect("deleted");
    let steps = played.0.seen.lock().unwrap().log.len();
    studies(&mut w, Studies::reopen);
    w.settled();
    assert!(!runs(&mut w) && played.0.seen.lock().unwrap().log.len() == steps);
    assert_eq!((course(&mut w).state, course(&mut w).note), (CourseState::Blocked, "Its deck was deleted.".into()));
}

/// No more pages a day than a person would read, whichever course reads them: it rests until tomorrow, and a Pause ends that.
#[test]
fn a_days_pages_spent_it_rests_until_tomorrow() {
    const DAY: i64 = 86_400_000;
    let (cards, mut given, _) = short(&[("waits", true.into())]);
    // The scene's clock stands an hour into tomorrow: no midnight comes near it.
    let ahead = DAY - library::now().rem_euclid(DAY) + DAY / 24;
    let today = (library::now() + ahead) / DAY;
    for (spent, rests) in [(149, false), (150, true)] {
        given["files"] = json!({ "ai/courses/pace.txt": format!("{today} {spent}") });
        // One more is loaded where one is left, and then it rests too: cut there.
        let (played, mut w) = begun(&cards, &given, None);
        played.0.seen.lock().unwrap().late = ahead;
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the rest", |_| {
            played.0.seen.lock().unwrap().log.last().is_some_and(|l| l["did"] == "waits")
        });
        let opened = played.0.seen.lock().unwrap().log.iter().filter(|l| l["did"] == "opened").count();
        assert_eq!(opened, usize::from(!rests), "{spent} read today");
        let line = studies(&mut w, |s, _| s.shown().line);
        assert!(line.starts_with("Resting: it has read as many pages today"), "{line}");
        studies(&mut w, Studies::pause);
        settle(&mut w, &played, "Paused", |w| !runs(w) && studies(w, |s, _| s.shown().line) == "Paused.");
    }
}

/// As the app opens, a course finished with nothing left is not put before the person again, and its review is until they saw it.
#[test]
fn a_finished_course_is_offered_only_for_its_review() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    for seen in [false, true] {
        let review = |w: &mut Window| w.hands.app.with(|host: &mut Host, _| host.talk.review.lock().unwrap().take());
        review(&mut w);
        let c = course(&mut w);
        assert_eq!(c.state, CourseState::Done);
        let root = w.hands.app.folder.clone().unwrap();
        let path = root.files("ai/courses").unwrap().into_iter().find(|path| path.ends_with("course.json")).unwrap();
        let kept = String::from_utf8(root.read(&path).unwrap()).unwrap();
        let mut kept: Value = serde_json::from_str(&kept).unwrap();
        kept["reviewed"] = seen.into();
        root.write(&path, kept.to_string().as_bytes()).unwrap();
        studies(&mut w, |s, _| s.dismiss());
        studies(&mut w, Studies::reopen);
        assert_eq!(review(&mut w).is_some(), !seen, "seen: {seen}");
        assert!(!runs(&mut w) && studies(&mut w, |s, _| s.shown().current.is_none()), "nothing is left to study");
    }
}

/// A plan's command-line app calls the step's tools itself, and what it learned is the same.
#[test]
fn a_plans_app_studies_as_the_apps_own_loop_does() {
    // The long course quotes numbers it read in the same step.
    let (cards, scenes) = scenes();
    let (mut given, theirs) = scenes.into_iter().next().expect("the long course");
    assert!(given["model"].to_string().contains("62%"));
    given["plan"] = true.into();
    let ran = on_one_day(&cards, &given, None);
    let mut expected = left(&theirs["left"]);
    let mut ours = ran.left;
    // What it cost is the app's to say, and it says nothing here.
    for files in [&mut expected, &mut ours] {
        files.retain(|path, _| !path.ends_with("course.json"));
    }
    assert_eq!(files_differ(&expected, &ours), Vec::<String>::new());
}

/// No word twice: captions that repeat themselves as they roll are read once.
fn heard_words(from: usize, to: usize, word: &str) -> String {
    (from..to).map(|n| format!("{word}{n}")).collect::<Vec<_>>().join(" ")
}

/// Five minutes of a video with no captions, and `more` of it.
fn film(more: &Value) -> Value {
    let mut video = json!({ "duration": 300.0, "step": 30.0, "frames": [], "captions": [] });
    video.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    video
}

/// With a voice model here a video is listened to where its captions are few or stop early, and whichever has more to say is
/// kept; what could not be had is said. Alone here: Kotlin's fixture has no voice model.
#[test]
fn a_video_is_heard_where_its_captions_do_not_say_enough() {
    // Read to a tenth of the way, or to the end.
    let captions =
        |n: usize, at: f64| json!([[0.0, heard_words(0, n / 2, "written")], [at, heard_words(n / 2, n, "written")]]);
    // Its captions, more of it, how much is heard, and what the chapter then holds and does not.
    let part = "(Only the first 0:30 of 5:00 could be played.)";
    let cases = [
        (captions(100, 280.0), json!({}), 200, "written", "spoken"),
        (captions(100, 30.0), json!({}), 200, "spoken", "written"),
        (captions(100, 30.0), json!({}), 40, "written", "spoken"),
        (captions(20, 280.0), json!({}), 200, "spoken", "written"),
        (json!([]), json!({}), 200, "spoken", "Only the first"),
        (json!([]), json!({ "stalls": 30.0 }), 200, part, "written"),
        (captions(100, 280.0), json!({ "protected": true }), 200, "written", "spoken"),
        (json!([]), json!({ "protected": true }), 200, "Watch.", "spoken"),
    ];
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    for (n, (captions, more, heard, holds, lacks)) in cases.into_iter().enumerate() {
        let mut given = given.clone();
        given["hears"] = heard_words(0, heard, "spoken").into();
        let page = format!("{}/two", text(&given, "start"));
        given["site"][page.as_str()]["video"] = film(&more);
        given["site"][page.as_str()]["video"]["captions"] = captions;
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the end", |w| !runs(w));
        let c = course(&mut w);
        let root = w.hands.app.folder.clone().unwrap();
        let kept = root.read(&format!("ai/{}", course::page_path(&c.id, 2))).unwrap();
        let kept = String::from_utf8(kept).unwrap();
        assert!(kept.contains(holds) && !kept.contains(lacks), "{n}: {kept}");
        let chapter = c.chapter(2).unwrap();
        let refused = if holds == "Watch." { "The video is protected (DRM)" } else { "" };
        assert!(chapter.watched && chapter.video_note.starts_with(refused), "{n}: {chapter:?}");
        assert_eq!(chapter.video_note.is_empty(), refused.is_empty(), "{n}");
    }
}

/// A film with no sound, or whose site keeps its sound to itself, is played for its pictures; and one of which nobody knows how long it is
/// is not passed off as whole.
#[test]
fn a_film_that_cannot_be_heard_or_never_ends_is_watched_and_said_to_be_so() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let (none, kept_back) = ("No speech was heard in the video", PICTURES_ALONE);
    for (more, holds, lacks, noted) in [
        (json!({ "listens": "silent" }), none, "Only the first", ""),
        (json!({ "listens": "unheard: SecurityError" }), kept_back, none, kept_back),
        (
            json!({ "duration": 0.0, "stalls": 90.0 }),
            "Only the first 1:30 was played: its player does not say",
            none,
            "",
        ),
    ] {
        let mut given = given.clone();
        given["hears"] = heard_words(0, 200, "spoken").into();
        let page = format!("{}/two", text(&given, "start"));
        given["site"][page.as_str()]["video"] = film(&more);
        given["site"][page.as_str()]["video"]["frames"] = json!(["/9j/"]);
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the end", |w| !runs(w));
        let c = course(&mut w);
        let root = w.hands.app.folder.clone().unwrap();
        let kept = root.read(&format!("ai/{}", course::page_path(&c.id, 2))).unwrap();
        let kept = String::from_utf8(kept).unwrap();
        assert!(
            kept.contains(holds) && !kept.contains(lacks) && kept.contains("kept from the video"),
            "{more}: {kept}"
        );
        let chapter = c.chapter(2).unwrap();
        assert!(chapter.watched && chapter.video_note.contains(noted), "{chapter:?}");
        assert_eq!(chapter.video_note.is_empty(), noted.is_empty(), "{chapter:?}");
    }
}

const NOT_HEARD: &str =
    "Chapter 2's video was not heard, so its notes come from the page alone. Its sound could not be read.";
const PICTURES_ALONE: &str = "Chapter 2's video was not heard, so its notes come from the page and the pictures of the video. Its sound could not be read.";
const PART_HEARD: &str =
    "Part of chapter 2's video was not heard, so its notes may miss something. Its sound could not be read.";

/// How many times a sound with `words` in it was given to be written out.
fn asked_of(played: &Played, words: &str) -> usize {
    played.0.seen.lock().unwrap().asks.iter().filter(|asked| asked.contains(words)).count()
}

/// Sound that nothing can read, as a page may make it, is told of and does not stop the study, nor is the video played again for it.
#[test]
fn a_video_whose_sound_does_not_read_is_played_once_and_said() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let why = "The video's sound could not be read: FFmpeg stopped answering";
    for captions in [json!([]), json!([[0.0, heard_words(0, 30, "written")]])] {
        let mut given = given.clone();
        (given["hears"], given["unread"]) = ("nothing".into(), why.into());
        let page = format!("{}/two", text(&given, "start"));
        given["site"][page.as_str()]["video"] = film(&json!({ "captions": captions }));
        given["site"][page.as_str()]["sound"] = "the second's".into();
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the end", |w| !runs(w));
        let c = course(&mut w);
        let chapter = c.chapter(2).unwrap();
        let root = w.hands.app.folder.clone().unwrap();
        let kept = String::from_utf8(root.read(&format!("ai/{}", course::page_path(&c.id, 2))).unwrap()).unwrap();
        // Said by the app's own words, and what went wrong in the log's alone.
        let said = if captions == json!([]) { NOT_HEARD } else { PART_HEARD };
        assert!(chapter.watched && chapter.video_note == said && !kept.contains("FFmpeg"), "{chapter:?}: {kept}");
        assert!(captions == json!([]) || kept.contains(said), "{kept}");
        assert_eq!(asked_of(&played, "the second's"), 2, "written out once more, and no more than that");
        assert!(captions == json!([]) || kept.contains("written"), "{kept}");
        assert_eq!(played.0.times(&page), 1, "played once");
        assert!(!matches!(c.state, CourseState::Blocked) || !c.note.contains("sound"), "{}", c.note);
    }
}

/// A fault that was over a moment later costs the chapter nothing; and what was heard before one that was not is kept, and said to be no more.
#[test]
fn a_fault_as_it_is_written_out_costs_no_more_than_it_must() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let why = "The video's sound could not be read: FFmpeg stopped answering";
    for (hears, reads_at, times, note) in
        [("nothing", 2, 2, String::new()), ("The first half", 9, 1, PART_HEARD.to_string())]
    {
        let mut given = given.clone();
        (given["hears"], given["unread"], given["reads_at"]) = (hears.into(), why.into(), reads_at.into());
        let page = format!("{}/two", text(&given, "start"));
        given["site"][page.as_str()]["video"] = film(&json!({}));
        given["site"][page.as_str()]["sound"] = "the second's".into();
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the end", |w| !runs(w));
        let c = course(&mut w);
        let chapter = c.chapter(2).unwrap();
        let root = w.hands.app.folder.clone().unwrap();
        let kept = String::from_utf8(root.read(&format!("ai/{}", course::page_path(&c.id, 2))).unwrap()).unwrap();
        assert!(kept.contains(hears) && chapter.watched && chapter.video_note == note, "{chapter:?}: {kept}");
        assert_eq!(kept.contains(PART_HEARD), !note.is_empty(), "{kept}");
        assert_eq!((played.0.times(&page), asked_of(&played, "the second's")), (1, times));
    }
}

/// A voice model that is gone or damaged by the time the sound is there leaves the chapter waiting for one, and not watched.
#[test]
fn a_video_waits_where_its_voice_model_is_gone() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let mut given = given.clone();
    (given["hears"], given["gone"]) = ("nothing".into(), true.into());
    given["unread"] = "The speech model is damaged. Download it again.".into();
    let page = format!("{}/two", text(&given, "start"));
    given["site"][page.as_str()]["video"] = film(&json!({}));
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    let c = course(&mut w);
    let chapter = c.chapter(2).unwrap();
    assert!(!chapter.watched && chapter.video_note == text(&given, "deaf"), "{chapter:?}");
}

/// A course that goes on to its next page as a video plays: what was heard before is kept and said to be no more than that, and
/// nothing of the other page's is taken.
#[test]
fn a_video_whose_page_leaves_is_kept_as_far_as_it_was_heard() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let start = text(&given, "start").to_string();
    let cases = [
        (ELSEWHERE.to_string(), false, 300.0),
        (start.clone(), false, 300.0),
        (format!("{start}/two?lesson=3"), true, 400.0),
        (format!("{start}/two?lesson=4"), false, 400.0),
    ];
    for (next, silent, long) in cases {
        let mut given = given.clone();
        given["hears"] = heard_words(0, 200, "spoken").into();
        let page = format!("{}/two", text(&given, "start"));
        given["site"][page.as_str()]["video"] = film(&json!({ "leaves": [100.0, next] }));
        given["site"][page.as_str()]["video"]["captions"] = json!([]);
        given["site"][next.as_str()]["video"] = film(&json!({ "duration": long }));
        given["site"][next.as_str()]["sound"] = "another lesson's".into();
        given["site"][next.as_str()]["silent"] = silent.into();
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the end", |w| !runs(w));
        let c = course(&mut w);
        let root = w.hands.app.folder.clone().unwrap();
        let kept = root.read(&format!("ai/{}", course::page_path(&c.id, 2))).unwrap();
        let kept = String::from_utf8(kept).unwrap();
        assert!(kept.contains("spoken") && kept.contains("(Only the first "), "{next}: {kept}");
        let heard = played.0.seen.lock().unwrap().heard.clone();
        assert!(!heard.is_empty() && !heard.contains("another"), "{next}: {heard}");
    }
}

/// A player that writes how far it is in the page's address, under a name of its own, is watched to its end: on the course's page,
/// whose video is as long as it was, and by itself, where any address of its own site is its own.
#[test]
fn a_player_that_writes_its_place_in_the_address_is_heard_to_its_end() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let page = format!("{}/two", text(&given, "start"));
    let framed = "https://player.example/v/1";
    for (at, next) in [(page.as_str(), format!("{page}?currentTime=100")), (framed, "https://player.example/w".into())]
    {
        let mut given = given.clone();
        given["hears"] = heard_words(0, 200, "spoken").into();
        given["site"][page.as_str()]["video"] = film(&json!({ "frame": framed }));
        given["site"][at]["video"] = film(&json!({ "leaves": [100.0, next] }));
        given["site"][next.as_str()]["video"] = film(&json!({}));
        given["site"][next.as_str()]["sound"] = "the rest".into();
        given["site"][next.as_str()]["silent"] = true.into();
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the end", |w| !runs(w));
        let c = course(&mut w);
        let kept = root_of(&w).read(&format!("ai/{}", course::page_path(&c.id, 2))).unwrap();
        let kept = String::from_utf8(kept).unwrap();
        assert!(kept.contains("spoken") && !kept.contains("(Only the first "), "{next}: {kept}");
        assert!(played.0.seen.lock().unwrap().heard.contains("the rest"), "{next}");
    }
}

/// Codex chosen while a study runs: not one step of it runs there, and the course waits for the person, who is told why. So it is
/// however else it would go on.
#[test]
fn a_study_stops_where_codex_is_chosen_under_it() {
    let (cards, given, _) = short(&[]);
    let codex = |w: &mut Window| {
        w.hands.app.update_settings(|s| {
            s.ai = stored(r#"{"connections":[{"id":"c","provider":"codex","model":"m"}],"active":"c"}"#);
        });
        w.settled();
    };
    let steps = |played: &Played| {
        let seen = played.0.seen.lock().unwrap();
        seen.log.iter().filter(|l| l["did"] == "a step").count()
    };
    let waits = |w: &mut Window| {
        let c = course(w);
        assert!(c.state == CourseState::Blocked && c.note.contains("not studied over Codex"), "{c:?}");
    };
    let (played, mut w) = begun(&cards, &given, None);
    played.0.seen.lock().unwrap().turns = Some((4, String::new()));
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "an answer on its way", |_| played.0.seen.lock().unwrap().points >= 4);
    codex(&mut w);
    let before = steps(&played);
    played.0.seen.lock().unwrap().turns = None;
    settle(&mut w, &played, "the end", |w| !runs(w));
    assert_eq!(steps(&played), before);
    waits(&mut w);
    // Begun before, and gone on with by an app opened again.
    let root = w.hands.app.folder.clone().unwrap();
    let going = json!({ "id": "c1", "start": given["start"], "deckId": "lantern-deck", "state": "STUDYING" });
    for dir in root.list("ai/courses").unwrap() {
        let _ = root.remove_file(&format!("ai/courses/{dir}/course.json"));
    }
    root.create_dir("ai/courses/c1").unwrap();
    root.write("ai/courses/c1/course.json", going.to_string().as_bytes()).unwrap();
    studies(&mut w, Studies::reopen);
    settle(&mut w, &played, "the refusal", |w| !runs(w));
    assert_eq!(steps(&played), before);
    waits(&mut w);
}

/// Codex's sandbox reads the disk, the exam's replays among it: no study begins, goes on or tries again there.
#[test]
fn nothing_is_studied_over_codex() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, None);
    w.hands.app.update_settings(|s| {
        s.ai = stored(r#"{"connections":[{"id":"c","provider":"codex","model":"m"}],"active":"c"}"#);
    });
    let start = text(&given, "start").to_string();
    assert!(studies(&mut w, |s, app| s.prepare(app, &start)).is_none());
    assert!(studies(&mut w, |s, _| s.shown().problem).unwrap().contains("not studied over Codex"));
    let old = json!({ "id": "c1", "start": start, "deckId": "lantern-deck", "state": "PAUSED" }).to_string();
    let root = w.hands.app.folder.clone().unwrap();
    root.create_dir("ai/courses/c1").unwrap();
    root.write("ai/courses/c1/course.json", old.as_bytes()).unwrap();
    studies(&mut w, Studies::reopen);
    for go in [Studies::begin, Studies::resume] {
        studies(&mut w, go);
        w.settled();
        assert!(!runs(&mut w));
    }
    assert!(played.0.seen.lock().unwrap().log.is_empty(), "a browser was opened");
}

/// The sittings kept, there and not to be read just now, are not none: a sitting's end is not written over them, and it is told
/// again once they are.
#[test]
fn a_sitting_is_never_written_over_those_that_cannot_be_read() {
    let (cards, all) = scenes();
    let given = &all.iter().find(|(s, _)| s["sits"][0]["stop"].is_u64()).expect("an exam").0;
    let (played, mut w) = begun(&cards, given, None);
    let root = w.hands.app.folder.clone().unwrap();
    let path = format!("ai/{}", author_exam::path("lantern-deck"));
    // A folder stands where the file is looked for: it is there, and says nothing.
    let _ = root.remove_file(&path);
    root.create_dir(&path).expect("made");
    let its = course(&mut w);
    let sat = |w: &mut Window| {
        studies(w, |s, app| s.sit(app, &its, false));
        settle(w, &played, "its end", |w| !studies(w, |s, _| s.exam()).running);
        studies(w, |s, _| s.exam()).line
    };
    let line = sat(&mut w);
    assert!(line.contains("could not be read just now"), "{line}");
    std::fs::remove_dir(root.file_path(&path).unwrap()).unwrap();
    let asked = played.0.seen.lock().unwrap().points;
    sat(&mut w);
    assert_eq!(studies(&mut w, |s, _| s.exam_results("lantern-deck")).len(), 1);
    assert_eq!(played.0.seen.lock().unwrap().points, asked, "every answer given is kept, and none asked again");
}

/// The exam is blind and asks one state of knowledge: never on Codex, never beside a study, and no study beside it.
#[test]
fn an_exam_is_never_sat_beside_a_study_nor_on_codex() {
    let (cards, all) = scenes();
    let given = &all.iter().find(|(s, _)| s["sits"][0]["stop"].is_u64()).expect("an exam").0;
    let (played, mut w) = begun(&cards, given, Some(1));
    let its = course(&mut w);
    studies(&mut w, |s, app| s.sit(app, &its, false));
    settle(&mut w, &played, "the first position", |_| played.0.seen.lock().unwrap().reached);
    assert!(studies(&mut w, |s, _| s.sits_on("lantern-deck") && !s.sits_on("another")));
    let start = text(given, "start").to_string();
    assert!(studies(&mut w, |s, app| s.prepare(app, &start)).is_none());
    let why = studies(&mut w, |s, _| s.shown().problem).expect("why not");
    assert!(why.starts_with("An exam is being sat"), "{why}");
    assert!(
        studies(&mut w, |s, _| s.repoint(&its.id, ("lantern-deck", "Lanterns"), &["lantern-deck".into()])).is_some()
    );
    // The app closes: the sitting ends with it, and nothing of it is graded.
    study::shut(&mut w.hands.app);
    settle(&mut w, &played, "its end", |w| !studies(w, |s, _| s.exam().running));
    assert!(studies(&mut w, |s, _| s.exam_results("lantern-deck")).is_empty());

    w.hands.app.update_settings(|s| s.ai.connections[0].provider = "codex".into());
    let asked = played.0.seen.lock().unwrap().points;
    studies(&mut w, |s, app| s.sit(app, &its, false));
    let sat = studies(&mut w, |s, _| s.exam());
    assert!(!sat.running && sat.line.starts_with("The exam does not run on Codex"), "{}", sat.line);
    assert_eq!(played.0.seen.lock().unwrap().points, asked);

    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, Some(1));
    begins(&mut w, &played, &start);
    settle(&mut w, &played, "the study", |_| played.0.seen.lock().unwrap().reached);
    let its = course(&mut w);
    studies(&mut w, |s, app| s.sit(app, &its, false));
    let sat = studies(&mut w, |s, _| s.exam());
    assert!(!sat.running && sat.line.starts_with("The study is going"), "{}", sat.line);
    study::shut(&mut w.hands.app);
    settle(&mut w, &played, "its end", |w| !runs(w));
}

/// The exam's duel is never told: not in a tool, not in a search, not in the course's state, not in a brief.
#[test]
fn the_exams_replay_is_never_told() {
    let (cards, mut given, _) = short(&[]);
    let asks = json!([[{ "name": "course_state", "input": {} }, { "name": "replay_read", "input": { "replay": 2 } },
        { "name": "replay_read", "input": { "replay": 2, "what": "notes" } }, { "name": "course_cards", "input": { "replay": 2 } },
        { "name": "notes_coverage", "input": { "replay": 2 } }, { "name": "course_replays", "input": {} },
        { "name": "course_replays", "input": { "player": "Cleo" } }, { "name": "course_search", "input": { "query": "Cleo" } },
        { "name": "course_open", "input": { "ref": "replay 2" } }, { "name": "course_open", "input": { "ref": "contents" } }]]);
    given["model"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({ "when": ["Step: every chapter"], "rounds": asks, "say": "Done." }));
    given["model"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!({ "when": ["Step: the course is read"], "rounds": asks, "say": "Done." }));
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    assert_eq!(course(&mut w).state, CourseState::Done);
    let seen = played.0.seen.lock().unwrap();
    let kept = w.hands.app.folder.clone().unwrap().files("ai/courses").unwrap();
    assert!(kept.iter().any(|f| f.ends_with("replays/2.md")), "the exam has nothing to ask from");
    assert!(seen.told.iter().any(|t| t.contains("held out")), "nothing was asked of it");
    let told: Vec<&String> = seen.told.iter().filter(|t| t.contains("Cleo") && !t.contains("\u{201c}Cleo")).collect();
    assert!(told.is_empty(), "{told:#?}");
    drop(seen);

    // Nor in the copy a person makes of the course, which names it alone.
    let its = course(&mut w);
    let of = |n: i32| {
        let kept = root_of(&w).read(&format!("ai/{}", course::replay_text_path(&its.id, n))).unwrap();
        String::from_utf8(kept).unwrap()
    };
    let (first, exam) = (of(1), of(2));
    let plain = |l: &&str| l.len() > 12 && !l.contains(['&', '<', '>', '"', '\'', '#', '*']);
    let own: Vec<&str> = exam.lines().filter(plain).filter(|l| !first.contains(l)).collect();
    assert!(!own.is_empty(), "{exam}");
    studies(&mut w, |s, app| s.save_copy(app, &its));
    settle(&mut w, &played, "the copy", |w| !w.hands.app.asked.is_empty());
    let [Ask::KeepDocument { bytes, .. }] = &w.asked()[..] else { panic!("nothing to keep") };
    let copy = String::from_utf8(bytes.clone()).unwrap();
    let told: Vec<&&str> = own.iter().filter(|l| copy.contains(l.trim_matches(' '))).collect();
    assert!(told.is_empty() && copy.contains("Cleo"), "{told:?}");
}

fn root_of(w: &Window) -> DataRoot {
    w.hands.app.folder.clone().expect("a folder")
}

const REPLAY: &str = "https://www.duelingbook.com/replay?id=";

/// The exam's duel is read as any other is, and is not shown to whoever watches the study.
#[test]
fn the_exams_replay_is_not_on_the_monitor() {
    let (cards, mut given, _) = short(&[]);
    let next = format!("{REPLAY}41002-70037074");
    given["site"]["https://guides.example/ben/short/one"]["links"].as_array_mut().unwrap().push(json!(["c", next]));
    given["never"] = next.into();
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the third replay", |_| played.0.seen.lock().unwrap().reached);
    let its = course(&mut w);
    let kept = root_of(&w).read(&format!("ai/{}", course::replay_text_path(&its.id, 2))).unwrap();
    assert!(String::from_utf8(kept).unwrap().contains("Cleo") && its.replay(2).unwrap().exam);
    let reading = studies(&mut w, |s, _| s.monitor()).reading.expect("something was read");
    assert!(!reading.text.contains("Cleo") && !reading.title.contains("Cleo"), "{} {}", reading.title, reading.text);
    study::shut(&mut w.hands.app);
    settle(&mut w, &played, "its end", |w| !runs(w));
}

/// A replay whose address leads to another is not read: that one may be an exam's.
#[test]
fn a_replay_that_leads_to_another_is_not_read() {
    let (cards, mut given, _) = short(&[]);
    given["site"][format!("{REPLAY}41001-70037037")]["lands"] = format!("{REPLAY}41003-70037111").into();
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    let its = course(&mut w);
    let first = its.replay(1).unwrap();
    assert_eq!(first.error, "Its address led to another replay.");
    assert!(root_of(&w).size(&format!("ai/{}", course::replay_text_path(&its.id, 1))).is_err());
}

/// Another course of the same deck, with one replay in it.
fn beside(url: &str, exam: bool) -> Value {
    let state = if exam { "READ" } else { "NOTED" };
    let of = json!({ "id": "beside", "start": "https://guides.example/kim/other", "title": "Another", "deckId": "lantern-deck",
        "deckName": "Lanterns", "state": "DONE", "createdAt": 1, "updatedAt": 1, "examDrawn": true,
        "replays": [{ "n": 1, "url": url, "chapter": 1, "state": state, "exam": exam, "games": 1 }] });
    json!({ "ai/courses/beside/course.json": of.to_string() })
}

/// A replay held out by any course of the deck is held out from every study of it: asked for, and led to.
#[test]
fn a_replay_another_course_holds_out_is_not_opened() {
    let no = "That replay is held out for the exam";
    let free = |n: &i32| !course_reading::replay_held(&format!("{REPLAY}{n}-1"));
    let url = format!("{REPLAY}{}-1", (51_000..52_000).find(free).unwrap());
    let read = [call("browser_elements", &json!({}))];
    let (said, log, _) =
        read_two(&json!({ "files": beside(&url, true) }), &[call("browser_open", &json!({ "url": url }))]);
    assert!(said[1].contains(no) && !log.iter().any(|l| l["url"] == url.as_str()), "{said:?}");
    let (said, ..) = read_two(&json!({ "files": beside(&url, true), "flees": { "elements": url } }), &read);
    assert!(said[1].contains(no), "{said:?}");
    // One that no course holds out is not refused for that.
    let (said, ..) =
        read_two(&json!({ "files": beside(&url, false) }), &[call("browser_open", &json!({ "url": url }))]);
    assert!(!said[1].contains(no), "{said:?}");
}

/// The exam asks no duel the deck was taught through another course; and its control is told nothing that was learned, and says
/// so.
#[test]
fn an_exam_asks_what_was_not_studied_and_its_control_knows_nothing() {
    let (cards, all) = scenes();
    let mut given = all.iter().find(|(s, _)| s["sits"][0]["stop"].is_u64()).expect("an exam").0.clone();
    let book = r#"{"deckId":"lantern-deck","entries":[{"id":"l1","kind":"LINE","title":"Open on the lamp"}]}"#;
    given["files"]["ai/playbooks/lantern-deck.json"] = book.into();
    let sat = |given: &Value, control: bool| {
        let (played, mut w) = begun(&cards, given, None);
        let its = studies(&mut w, |s, _| s.courses().into_iter().find(|c| c.id == "short-old")).unwrap();
        studies(&mut w, |s, app| s.sit(app, &its, control));
        settle(&mut w, &played, "its end", |w| !studies(w, |s, _| s.exam()).running);
        let told = played.0.seen.lock().unwrap().told.concat();
        (studies(&mut w, |s, _| s.last_exam(&its, control)).expect("a sitting"), told)
    };
    let asked = |run: &ExamRun| {
        let mut all: Vec<i32> = run.answers.iter().map(|a| a.replay).collect();
        all.dedup();
        all
    };
    let guide = "Game plan";
    assert!(given["files"]["ai/guides/lantern-deck.md"].as_str().unwrap().contains(guide));
    let (exam, told) = sat(&given, false);
    assert!(exam.playbook == 1 && exam.guide > 0 && told.contains(guide), "{exam:?}");
    assert_eq!(asked(&exam), [2, 3]);
    let (control, told) = sat(&given, true);
    assert!(control.playbook == 0 && control.guide == 0 && !told.contains(guide), "{control:?}");
    let studied = beside(&format!("{REPLAY}41002-70037074"), false);
    given["files"].as_object_mut().unwrap().extend(studied.as_object().unwrap().clone());
    assert_eq!(asked(&sat(&given, false).0), [3]);
}

/// A video's player that leads to another site is not played there.
#[test]
fn a_player_that_leads_to_another_site_is_not_played() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let framed = "https://player.example/v/1";
    for (lands, plays) in [("https://www.player.example/v/1", true), ("https://elsewhere.example/v/1", false)] {
        let mut given = given.clone();
        given["hears"] = heard_words(0, 200, "spoken").into();
        let page = format!("{}/two", text(&given, "start"));
        given["site"][page.as_str()]["video"] = film(&json!({ "frame": framed }));
        given["site"][framed] = json!({ "title": "A player", "lands": lands, "video": film(&json!({})) });
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the end", |w| !runs(w));
        let c = course(&mut w);
        let two = c.chapter(2).unwrap();
        let kept = root_of(&w).read(&format!("ai/{}", course::page_path(&c.id, 2))).unwrap();
        assert_eq!(String::from_utf8(kept).unwrap().contains("spoken"), plays, "{two:?}");
        assert_eq!(two.video_note.contains("led to another site"), !plays, "{two:?}");
    }
}

/// Whatever a model asks for, each tool of each step answers, and the study goes on to its end.
#[test]
fn a_misshapen_call_is_answered_and_nothing_ends() {
    let odd = [
        json!({}),
        json!({ "chapter": "one", "replay": [], "from": {}, "section": -5, "through": "x", "pictures": "1", "notes": 7, "ref": "a", "x": -1, "y": null, "url": 5, "op": [], "entries": "no", "ids": 3, "query": {} }),
        json!({ "chapter": 9_999_999_999_i64, "replay": 0, "from": i64::MAX, "section": i64::MIN, "through": i64::MAX, "pictures": [i64::MAX, "x", null], "what": "\u{0}", "ref": i64::MIN, "x": i64::MAX, "y": i64::MIN, "url": "https://\u{202e}", "query": "\"" }),
        json!({ "chapter": 1, "replay": 1, "from": -9, "section": 3, "through": 1, "pictures": [], "notes": "\u{feff}", "append": "yes", "url": "https://[::1", "near": "(", "direction": "sideways", "chapters": [1, {}, { "title": 1 }], "op": "add", "entries": [1, {}, { "kind": "line", "steps": [[]] }], "scope": "guide", "action": "add", "text": "" }),
    ];
    let (cards, mut given, _) = short(&[]);
    let named: Vec<String> = neue_core::ai::course_tools::all().iter().map(|t| t.name.clone()).collect();
    assert!(named.len() >= 18, "{named:?}");
    let also = [
        "playbook_write",
        "playbook_search",
        "playbook_read",
        "playbook_gaps",
        "course_search",
        "course_open",
        "memory",
        "memory_read",
        "card_info",
    ];
    let all: Vec<&str> = named.iter().map(String::as_str).chain(also).collect();
    let rounds: Vec<Value> =
        odd.iter().map(|input| all.iter().map(|name| json!({ "name": name, "input": input })).collect()).collect();
    for rule in given["model"].as_array_mut().unwrap() {
        let mut more = rounds.clone();
        more.extend(rule["rounds"].as_array().unwrap().clone());
        rule["rounds"] = Value::Array(more);
    }
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    assert_eq!(course(&mut w).state, CourseState::Done, "{}", course(&mut w).note);
    let seen = played.0.seen.lock().unwrap();
    let asked =
        seen.log.iter().filter(|l| l["did"] == "answered").filter(|l| l.as_object().unwrap().len() == all.len() + 1);
    assert!(asked.count() > 4 * 10, "a call went unanswered");
}

/// A guide that is there and cannot be read is no empty one: no study is begun against it, and why is said.
#[test]
fn a_guide_that_cannot_be_read_begins_no_study() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, None);
    let root = w.hands.app.folder.clone().unwrap();
    // A folder stands where the file is looked for: it is there, and says nothing.
    let _ = root.remove_file("ai/guides/lantern-deck.md");
    root.create_dir("ai/guides/lantern-deck.md").expect("made");
    assert!(studies(&mut w, |s, app| s.prepare(app, text(&given, "start"))).is_none());
    let said = studies(&mut w, |s, _| s.shown().problem).unwrap_or_default();
    assert!(said.starts_with("guides/lantern-deck.md is there but could not be read just now"), "{said}");
    let courses = root.files("ai/courses").unwrap_or_default();
    assert!(played.0.seen.lock().unwrap().log.is_empty() && courses.is_empty(), "{courses:?}");
}

const TWO: &str = "https://guides.example/ben/short/two";
const ELSEWHERE: &str = "https://elsewhere.example/shop";

/// The short course studied with its second page as `with` makes it, whose step asks `calls` a round each: what that step was
/// answered, all that was done, and the window.
fn read_two(with: &Value, calls: &[Value]) -> (Vec<String>, Vec<Value>, Window) {
    let (cards, mut given, _) = short(&[]);
    for (key, value) in with.as_object().expect("a page") {
        given["site"][TWO][key] = value.clone();
    }
    given["site"][ELSEWHERE] = json!({ "title": "A shop", "html": "<p>Buy the whole guide here.</p>" });
    given["files"] = with["files"].clone();
    let rule = given["model"].as_array_mut().unwrap().iter_mut().find(|m| m["when"][0] == "Step: chapter 2");
    let open = json!([{ "name": "browser_open", "input": { "url": TWO } }]);
    let rounds = std::iter::once(open).chain(calls.iter().map(|call| json!([call]))).collect();
    rule.expect("its step")["rounds"] = Value::Array(rounds);
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    let log = played.0.seen.lock().unwrap().log.clone();
    let asks = |l: &Value| l["did"] == "a step" && l["brief"].as_str().is_some_and(|b| b.contains("Step: chapter 2"));
    let at = log.iter().position(asks).expect("the step");
    let its = log[at + 1..].iter().take_while(|l| l["did"] != "a step").filter(|l| l["did"] == "answered");
    let said = its.map(|l| l["0"].as_str().unwrap_or_default().to_string()).collect();
    (said, log, w)
}

fn call(name: &str, input: &Value) -> Value {
    json!({ "name": name, "input": input })
}

/// Whatever is read of a page is let go of when the page had left the course by the time it was read, and the study goes back.
#[test]
fn a_page_that_leaves_as_it_is_read_is_not_read() {
    let link = json!([{ "ref": 1, "tag": "a", "text": "The hidden words", "href": TWO }]);
    for (what, tool) in [("elements", "browser_elements"), ("screenshot", "browser_screenshot")] {
        let with = json!({ "elements": link, "flees": { what: ELSEWHERE } });
        let (said, ..) = read_two(&with, &[call(tool, &json!({}))]);
        assert!(said[1].contains("That led off the course") && !said[1].contains("hidden words"), "{tool}: {said:?}");
        // Another page of the course's own is not the one that was asked for either.
        let with = json!({ "elements": link, "flees": { what: "https://guides.example/ben/short/one" } });
        let (said, ..) = read_two(&with, &[call(tool, &json!({}))]);
        assert!(said[1].contains("The page changed while it was read"), "{tool}: {said:?}");
        // Nor is one that differs in no more than what follows the `?`; where its player stands is no other page.
        for (after, another) in [("?lesson=2", true), ("?t=30", false), ("?Time=9", false), ("#words", false)] {
            let with = json!({ "elements": link, "flees": { what: format!("{TWO}{after}") } });
            let (said, ..) = read_two(&with, &[call(tool, &json!({}))]);
            assert_eq!(said[1].contains("The page changed while it was read"), another, "{tool} {after}: {said:?}");
        }
    }
}

/// What a press would reach is judged with the pointer over it: the page as it is then, and all that hears it.
#[test]
fn a_press_is_judged_by_what_stands_there_then() {
    let button = json!([{ "ref": 1, "tag": "button", "text": "Show more" }]);
    let press = [call("browser_elements", &json!({})), call("browser_click", &json!({ "ref": 1 }))];
    let pressed = |log: &[Value]| log.iter().filter(|l| l["did"] == "pressed").count();
    let (said, log, _) = read_two(&json!({ "elements": button }), &press);
    assert_eq!(pressed(&log), 1, "{said:?}");
    let (said, log, _) = read_two(&json!({ "elements": button, "flees": { "press": ELSEWHERE } }), &press);
    assert!(pressed(&log) == 0 && said[2].contains("elsewhere.example"), "{said:?}");
    let buys = json!([{ "ref": 9, "tag": "button", "text": "Buy now" }]);
    let (said, log, _) = read_two(&json!({ "elements": button, "reaches": buys }), &press);
    assert!(pressed(&log) == 0 && !said[2].contains("Pressed"), "{said:?}");
}

/// A link is opened by its address and never pressed; one that is a button for all that is judged as a button.
#[test]
fn a_link_is_opened_and_never_pressed() {
    let did = |log: &[Value], what: &str| log.iter().filter(|l| l["did"] == what).count();
    let press = [call("browser_elements", &json!({})), call("browser_click", &json!({ "ref": 1 }))];
    let link = json!([{ "ref": 1, "tag": "a", "text": "Ordering your end board", "href": TWO }]);
    let (_, before, _) = read_two(&json!({ "elements": link }), &press[..1]);
    let (said, log, _) = read_two(&json!({ "elements": link }), &press);
    assert_eq!((did(&log, "pressed"), did(&log, "opened")), (0, did(&before, "opened") + 1), "{said:?}");
    assert!(said[2].contains("Pressed \u{201c}Ordering your end board\u{201d}"), "{said:?}");
    let button = json!([{ "ref": 1, "tag": "a", "text": "Ordering your end board", "href": TWO, "acts": true }]);
    let (said, log, _) = read_two(&json!({ "elements": button }), &press);
    assert_eq!((did(&log, "pressed"), did(&log, "opened")), (0, did(&before, "opened")), "{said:?}");
    assert!(said[2].contains("is not known to only show more"), "{said:?}");
}

/// The pictures a chapter was kept with stay until its page is known to be one that may be kept.
#[test]
fn a_page_that_leaves_as_it_is_kept_takes_the_place_of_nothing() {
    let (cards, mut given, _) = short(&[]);
    given["site"][TWO]["flees"] = json!({ "pictures": ELSEWHERE });
    given["site"][ELSEWHERE] = json!({ "title": "A shop", "html": "<p>Buy the whole guide here.</p>" });
    let (played, mut w) = begun(&cards, &given, None);
    let made = studies(&mut w, |s, app| s.prepare(app, text(&given, "start"))).expect("prepared");
    let root = w.hands.app.folder.clone().unwrap();
    let before = format!("ai/{}", course::pictures_path(&made.id, 2));
    root.create_dir(&before).unwrap();
    root.write(&format!("{before}/7.png"), b"kept before").unwrap();
    settle(&mut w, &played, "the login", |w| studies(w, |s, _| s.shown().awaiting_login));
    studies(&mut w, Studies::begin);
    settle(&mut w, &played, "the end", |w| !runs(w));
    assert_eq!(root.files(&before).unwrap(), [format!("{before}/7.png")]);
    assert_eq!(root.files(&format!("{before}.part")).unwrap_or_default(), Vec::<String>::new());
    let two = course(&mut w).chapter(2).cloned().unwrap();
    assert!(!two.saved && two.error.contains("elsewhere.example"), "{two:?}");
    assert!(!played.0.seen.lock().unwrap().told.iter().any(|t| t.contains("Buy the whole guide")));
}

/// A page that asks to log in on a site that is none of the course's is named, before anything is typed there: as the browser is
/// opened for the login, and when the course asks again.
#[test]
fn a_login_on_another_site_is_named_to_the_person() {
    let says = "elsewhere.example, which is not the course's own site: log in there only if you know it";
    let (cards, mut given, _) = short(&[]);
    given["site"][TWO]["lands"] = ELSEWHERE.into();
    given["site"][TWO]["login"] = 9.into();
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the login asked for", |w| !runs(w));
    let c = course(&mut w);
    let shown = studies(&mut w, |s, _| s.shown());
    assert!(c.state == CourseState::Blocked && c.note.contains(says), "{}", c.note);
    assert!(shown.problem.as_deref().is_some_and(|why| why.contains(says)), "{shown:?}");

    let start = text(&given, "start").to_string();
    given["site"][start.as_str()]["lands"] = ELSEWHERE.into();
    let (played, mut w) = begun(&cards, &given, None);
    assert!(studies(&mut w, |s, app| s.prepare(app, &start)).is_some());
    settle(&mut w, &played, "it is said", |w| studies(w, |s, _| s.shown().problem.is_some()));
    let shown = studies(&mut w, |s, _| s.shown());
    assert!(shown.awaiting_login && shown.problem.as_deref().is_some_and(|why| why.contains(says)), "{shown:?}");
}

/// Everything of it from the window: its address, the login, Begin, what it wrote kept or undone, its exam and its copy.
#[test]
fn a_course_is_studied_from_its_window() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, None);
    hands::set_open(&mut w.hands.app, true);
    hands::teach(&mut w.hands.app, Some(MODE_COURSE));
    w.settled();
    w.click("ai:tune:address");
    w.typed("http://");
    w.click("ai:tune:start");
    w.settled();
    let problem = studies(&mut w, |s, _| s.shown().problem);
    assert!(problem.as_deref() == Some("That is not a course's address.") && w.has("ai:tune:start"));
    w.click("ai:tune:address");
    for _ in 0..7 {
        w.key("backspace");
    }
    w.typed(text(&given, "start"));
    w.click("ai:tune:start");
    w.settled();
    assert!(!w.has("ai:tune:start") && w.has("ai:course:begin"), "{:?}", w.said());
    assert!(w.says("Log in to the course in the browser window, then press Begin."));
    settle(&mut w, &played, "the login", |_| {
        played.0.seen.lock().unwrap().log.iter().any(|l| l["did"] == "opened the browser")
    });
    w.click("ai:course:begin");
    settle(&mut w, &played, "Pause", |w| w.has("ai:course:pause"));
    // A sync puts a line in the guide while it is studied: that is none of what the study wrote (B1719).
    let path = "ai/guides/lantern-deck.md";
    let stood = root_of(&w).read(path).map(|text| String::from_utf8(text).unwrap()).unwrap_or_default();
    root_of(&w).create_dir("ai/guides").unwrap();
    root_of(&w)
        .write(path, format!("{}\n- From the other desk\n", neue_core::kotlin::trim_end(&stood)).as_bytes())
        .unwrap();
    settle(&mut w, &played, "the review", |w| w.has("ai:review:keep"));
    assert!(!w.mentions("From the other desk"), "{:?}", w.said());
    settle(&mut w, &played, "the end", |w| !runs(w));
    let guide = |w: &Window| String::from_utf8(root_of(w).read("ai/guides/lantern-deck.md").unwrap()).unwrap();
    let (before, undo) = (guide(&w), "ai:review:undo:0:1:0");
    assert!(w.has(undo), "{:?}", w.said());
    w.click(undo);
    w.settled();
    assert!(guide(&w).len() < before.len(), "one entry is taken back alone");
    assert!(guide(&w).contains("From the other desk"));
    if w.has("ai:review:keep") {
        w.click("ai:review:keep");
    }
    w.settled();
    assert!(!w.has("ai:review:keep"), "it is offered once");
    settle(&mut w, &played, "the exam's word", |w| w.has("ai:course:exam"));
    w.click("ai:course:watch");
    assert!(w.mentions("Reading \u{b7} ") && !w.mentions("Nothing written yet"), "{:?}", w.said());
    w.click("ai:monitor:close");
    w.click("ai:course:exam");
    settle(&mut w, &played, "the exam's end", |w| !studies(w, |s, _| s.sits()));
    w.click("ai:monitor:close");
    w.settled();
    let line = studies(&mut w, |s, _| s.exam()).line;
    assert!(w.says(&line) && !line.contains("stopped"), "{line}");
    w.click("ai:course:copy");
    settle(&mut w, &played, "the copy", |w| !w.hands.app.asked.is_empty());
    assert!(matches!(&w.asked()[..], [Ask::KeepDocument { name, .. }] if name.strip_suffix(".html").is_some()));
}

/// Ai turned off closes the study's browser and stops it; on again, it goes on from where it was, and is shown and stopped.
#[test]
fn a_study_goes_off_and_on_with_ai() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, Some(6));
    study::goes_with_ai(&mut w.hands.app);
    w.settled();
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the cut", |_| played.0.seen.lock().unwrap().reached);
    hands::enable(&mut w.hands.app, false);
    settle(&mut w, &played, "its end", |w| !runs(w));
    assert_eq!(course(&mut w).state, CourseState::Studying, "it is not put on hold: it goes on");
    hands::set_open(&mut w.hands.app, true);
    hands::enable(&mut w.hands.app, true);
    hands::set_open(&mut w.hands.app, true);
    settle(&mut w, &played, "Stop", |w| runs(w) && w.has("ai:course:stop"));
    w.click("ai:course:stop");
    settle(&mut w, &played, "the stop", |w| !runs(w) && !w.has("ai:course:stop"));
    assert_eq!(course(&mut w).note, "Stopped.");
}

/// Who holds what is learned, as the app's crews do it: what it refuses with, what it was asked, and how to stop its crew's task.
#[derive(Default)]
struct Board {
    refuses: Mutex<Option<String>>,
    did: Mutex<Vec<String>>,
    ends: Mutex<Option<Ends>>,
}

struct Holds(Arc<Board>, &'static str);

impl Drop for Holds {
    fn drop(&mut self) {
        self.0.did.lock().unwrap().push(format!("{} let go", self.1));
    }
}

struct Holder(Arc<Board>);

impl Learns for Holder {
    fn sits(&self, _: &str, deck: &str) -> Result<Holding, String> {
        self.0.did.lock().unwrap().push(format!("exam of {deck}"));
        match self.0.refuses.lock().unwrap().clone() {
            Some(why) => Err(why),
            None => Ok(Box::new(Holds(Arc::clone(&self.0), "exam"))),
        }
    }

    fn studies(&self, _: &str, _: &str, deck: &str, until: &Until, body: Body) -> Studied {
        self.0.did.lock().unwrap().push(format!("study of {deck}"));
        if let Some(why) = self.0.refuses.lock().unwrap().clone() {
            return Studied::Waits(why);
        }
        let _holds = Holds(Arc::clone(&self.0), "study");
        let stopped = Arc::new(AtomicBool::new(false));
        let hears = Arc::clone(&stopped);
        let _own = until(Box::new(move || hears.store(true, Ordering::SeqCst)));
        let board = Arc::clone(&self.0);
        let crew: Until = Box::new(move |ends| {
            *board.ends.lock().unwrap() = Some(ends);
            Box::new(())
        });
        match body(Works { agent: None, until: crew, spent: Arc::new(|_| true) }) {
            Ok(()) => Studied::Ran,
            Err(_) if stopped.load(Ordering::SeqCst) => Studied::Stopped,
            Err(_) => Studied::Failed("Stopped from its swarm.".into()),
        }
    }
}

/// What is learned of the deck is held while it is studied and while its exam is sat, and waited for where another holds it. A
/// study stopped from its crew waits for the person; one they pause is only paused.
#[test]
fn a_study_and_its_exam_hold_what_is_learned() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, Some(6));
    let board = Arc::new(Board::default());
    let learns: Arc<dyn Learns> = Arc::new(Holder(Arc::clone(&board)));
    crews::runs(&mut w.hands.app, |_, _| Crews {
        engine: Arc::new(common::crews::Acts::default()),
        sleep: None,
        swarm: None,
        learns: Some(learns),
    });
    w.settled();
    let did = || std::mem::take(&mut *board.did.lock().unwrap());
    *board.refuses.lock().unwrap() = Some("a sleep holds it".into());
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the wait", |w| !runs(w));
    let shown = studies(&mut w, |s, _| s.shown());
    assert_eq!(shown.problem.as_deref(), Some("The study waits: a sleep holds it."));
    assert_eq!((course(&mut w).state, did()), (CourseState::Blocked, vec!["study of lantern-deck".to_string()]));
    *board.refuses.lock().unwrap() = None;
    studies(&mut w, Studies::resume);
    settle(&mut w, &played, "the cut", |_| played.0.seen.lock().unwrap().reached);
    studies(&mut w, Studies::pause);
    settle(&mut w, &played, "Paused", |w| !runs(w) && studies(w, |s, _| s.shown().line) == "Paused.");
    assert_eq!(did(), ["study of lantern-deck", "study let go"]);
    // Again as far as another of its answers, and stopped from its crew there.
    {
        let mut seen = played.0.seen.lock().unwrap();
        (seen.cut, seen.reached) = (Some(seen.points + 2), false);
    }
    studies(&mut w, Studies::resume);
    settle(&mut w, &played, "the second cut", |_| played.0.seen.lock().unwrap().reached);
    let ends = board.ends.lock().unwrap().take().expect("its crew may stop it");
    ends();
    settle(&mut w, &played, "its end", |w| !runs(w));
    let its = course(&mut w);
    assert_eq!((its.state, its.note.as_str()), (CourseState::Blocked, "Stopped from its swarm."));
    did();
    played.0.seen.lock().unwrap().cut = None;
    studies(&mut w, Studies::resume);
    settle(&mut w, &played, "the end", |w| !runs(w));
    let its = course(&mut w);
    assert_eq!((its.state, did()), (CourseState::Done, vec!["study of lantern-deck".into(), "study let go".into()]));
    *board.refuses.lock().unwrap() = Some("a sleep holds it".into());
    studies(&mut w, |s, app| s.sit(app, &its, false));
    let sat = studies(&mut w, |s, _| s.exam());
    assert_eq!((sat.running, sat.line.as_str()), (false, "The exam waits: a sleep holds it."));
    *board.refuses.lock().unwrap() = None;
    did();
    studies(&mut w, |s, app| s.sit(app, &its, false));
    settle(&mut w, &played, "the exam's end", |w| !studies(w, |s, _| s.sits()));
    assert_eq!(did(), ["exam of lantern-deck", "exam let go"]);
}

/// Stop pressed as soon as the address was given, before the browser's thread has begun or while it opens: none is left open.
#[test]
fn a_stop_before_the_browser_opens_leaves_none_open() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, None);
    for _ in 0..200 {
        assert!(studies(&mut w, |s, app| s.prepare(app, text(&given, "start"))).is_some());
        studies(&mut w, Studies::stop);
        // Whether it was closed as it opened or never opened, it says so once its thread is done.
        settle(&mut w, &played, "the browser's thread", |w| {
            studies(w, |s, _| s.shown().problem).as_deref() == Some("The browser was closed as it opened.")
                || played.0.seen.lock().unwrap().log.last().is_some_and(|l| l["did"] == "closed the browser")
        });
        settle(&mut w, &played, "the close", |_| {
            let seen = played.0.seen.lock().unwrap();
            let of = |what: &str| seen.log.iter().filter(|l| l["did"] == what).count();
            of("opened the browser") == of("closed the browser")
        });
    }
}

/// A step is offered no tool of a course's that its study cannot answer.
#[test]
fn every_tool_of_a_course_is_answered_by_the_study() {
    let answers = include_str!("../src/study/tools.rs");
    let names = neue_core::ai::course_tools::names();
    assert!(names.len() > 12, "{names:?}");
    for name in names {
        assert!(answers.contains(&format!("\"{name}\" => ")), "{name}");
    }
}

/// An exam under way ends with the deck it is of, and with Ai as it is turned off: nothing more is asked, and nothing is graded.
#[test]
fn an_exam_ends_with_its_deck_and_with_ai() {
    let (cards, all) = scenes();
    let given = &all.iter().find(|(s, _)| s["sits"][0]["stop"].is_u64()).expect("an exam").0;
    for what in ["its deck", "Ai"] {
        let (played, mut w) = begun(&cards, given, Some(1));
        study::goes_with_ai(&mut w.hands.app);
        w.settled();
        let its = course(&mut w);
        studies(&mut w, |s, app| s.sit(app, &its, false));
        settle(&mut w, &played, "the first position", |_| played.0.seen.lock().unwrap().reached);
        if what == "Ai" {
            hands::enable(&mut w.hands.app, false);
        } else {
            library::delete(&mut w.hands.app, "lantern-deck").expect("deleted");
        }
        settle(&mut w, &played, what, |w| !studies(w, |s, _| s.exam().running));
        assert!(studies(&mut w, |s, _| s.exam_results("lantern-deck")).is_empty(), "{what}");
    }
}

/// A course's record of this one's chapters, as it may come from another device.
fn recorded(chapters: &Value, more: &Value) -> Value {
    let mut of = json!({ "id": "c1", "start": "https://guides.example/ben/short", "title": "Short", "deckId": "lantern-deck",
        "deckName": "Lanterns", "state": "STUDYING", "listed": true, "examDrawn": true, "createdAt": 1, "updatedAt": 1, "chapters": chapters });
    of.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    json!({ "ai/courses/c1/course.json": of.to_string() })
}

/// What the course's own record names is judged as any other address is: a chapter on another site, and a replay named as one, are not opened.
#[test]
fn a_chapter_that_is_no_page_of_the_course_is_not_opened() {
    let replay = format!("{REPLAY}41001-70037037");
    let chapters = json!([
        { "n": 1, "title": "A shop", "url": ELSEWHERE, "state": "PENDING" },
        { "n": 2, "title": "A duel", "url": replay, "state": "PENDING" },
        { "n": 3, "title": "Kept", "url": "https://guides.example/checkout", "state": "NOTED", "depth": 9 },
    ]);
    let (cards, mut given, _) = short(&[]);
    given["files"] = recorded(&chapters, &json!({}));
    let (played, mut w) = begun(&cards, &given, None);
    studies(&mut w, Studies::reopen);
    settle(&mut w, &played, "the end", |w| !runs(w));
    let c = course(&mut w);
    let failed = |n| c.chapter(n).map(|ch| (ch.state, ch.error.clone())).unwrap();
    assert!(
        failed(1).0 == course::ChapterState::Failed && failed(1).1.contains("not one of this course's sites"),
        "{:?}",
        failed(1)
    );
    assert!(
        failed(2).0 == course::ChapterState::Failed && failed(2).1.contains("it is read as a replay"),
        "{:?}",
        failed(2)
    );
    let log = &played.0.seen.lock().unwrap().log;
    let away = |l: &&Value| [ELSEWHERE, &replay, "https://guides.example/checkout"].iter().any(|url| l["url"] == **url);
    assert_eq!(log.iter().filter(away).collect::<Vec<_>>(), Vec::<&Value>::new());
}

/// A study that was going goes on by itself only with Ai on and a connection to go on over; else it waits where it was.
#[test]
fn a_study_does_not_go_on_without_ai() {
    let chapters =
        json!([{ "n": 1, "title": "One", "url": "https://guides.example/ben/short/one", "state": "PENDING" }]);
    let (cards, mut given, _) = short(&[]);
    given["files"] = recorded(&chapters, &json!({}));
    for (off, alone) in [(true, false), (false, true)] {
        let (played, mut w) = begun(&cards, &given, None);
        w.hands.app.update_settings(|s| {
            s.ai.enabled = !off;
            if alone {
                s.ai.connections.clear();
            }
        });
        studies(&mut w, Studies::reopen);
        w.settled();
        assert!(!runs(&mut w) && played.0.seen.lock().unwrap().log.is_empty(), "off {off}, alone {alone}");
        assert_eq!(course(&mut w).state, CourseState::Studying, "and is not put on hold for it");
    }
}

/// A replay for the library is taken only from its own page, only when it is one, and never out of the study's hands.
#[test]
fn a_replay_is_added_only_as_its_own_page_sends_it() {
    let (cards, given, _) = short(&[]);
    let url = format!("{REPLAY}41001-70037037");
    let sent = given["site"][url.as_str()]["sent"].clone();
    let other = format!("{REPLAY}41003-70037111");
    for (page, says) in [
        (json!({ "sent": sent.clone(), "lands": other }), "That address led to another page"),
        (json!({ "sent": "<html>Checking your browser</html>" }), "DuelingBook sent something that is not a replay."),
        (json!({ "sent": sent }), ""),
    ] {
        let mut given = given.clone();
        given["site"][url.as_str()] = page;
        let (played, mut w) = begun(&cards, &given, None);
        w.hands.app.with(|s: &mut ReplayShelf, app| s.add(app, &url, ""));
        settle(&mut w, &played, "the library", |w| w.hands.app.with(|s: &mut ReplayShelf, _| s.adding().is_none()));
        let said = w.hands.app.with(|s: &mut ReplayShelf, _| s.said.clone()).unwrap_or_default();
        let there = ReplayShelf::entries(&w.hands.app).len();
        assert!(said.contains(says) && there == usize::from(says.is_empty()), "{said}: {there}");
    }
    // Waiting for a login, and studying, the browser is the study's.
    let (played, mut w) = begun(&cards, &given, Some(1));
    let start = text(&given, "start").to_string();
    assert!(studies(&mut w, |s, app| s.prepare(app, &start)).is_some());
    settle(&mut w, &played, "the login", |w| studies(w, |s, _| s.shown().awaiting_login));
    let refused = |w: &mut Window| studies(w, |s, app| s.receive_replay(app, &url).err()).unwrap_or_default();
    assert!(refused(&mut w).contains("waiting for you to log in"));
    studies(&mut w, Studies::begin);
    settle(&mut w, &played, "the study", |_| played.0.seen.lock().unwrap().reached);
    assert!(refused(&mut w).contains("A course is being studied"));
    study::shut(&mut w.hands.app);
    settle(&mut w, &played, "its end", |w| !runs(w));
}

/// What a study's step on `when` was answered as it asked `calls` a round each, the course as `files` leave it.
fn asked_in(when: &str, calls: &[Value], files: &Value) -> Vec<String> {
    let (cards, mut given, _) = short(&[]);
    given["files"] = files.clone();
    let rounds: Vec<Value> = calls.iter().map(|call| json!([call])).collect();
    given["model"].as_array_mut().unwrap().insert(0, json!({ "when": [when], "rounds": rounds, "say": "Done." }));
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    let log = played.0.seen.lock().unwrap().log.clone();
    let asks = |l: &Value| l["did"] == "a step" && l["brief"].as_str().is_some_and(|b| b.contains(when));
    let at = log.iter().position(asks).expect("the step");
    let its = log[at + 1..].iter().take_while(|l| l["did"] != "a step").filter(|l| l["did"] == "answered");
    its.map(|l| l["0"].as_str().unwrap_or_default().to_string()).collect()
}

/// A step that notes one chapter writes that one's notes alone, and never nothing in their place.
#[test]
fn a_step_writes_its_own_notes_and_no_empty_ones() {
    let notes = |chapter: i32, text: &str| call("course_notes", &json!({ "chapter": chapter, "notes": text }));
    let calls = [notes(1, " \n"), notes(2, "- Theirs (ch. 2 \u{a7}1)."), notes(1, "- Its own (ch. 1 \u{a7}1).")];
    let said = asked_in("master chapter 1 of", &calls, &Value::Null);
    assert!(said[0].contains("The notes are empty."), "{said:?}");
    assert!(said[1].contains("ch. 2's notes are not this step's to write"), "{said:?}");
    assert!(said[2].contains("Notes on chapter 1 kept"), "{said:?}");
}

/// What another deck's course holds out is no exam of this one's.
#[test]
fn another_decks_exam_is_not_this_ones() {
    let free = |n: &i32| !course_reading::replay_held(&format!("{REPLAY}{n}-1"));
    let url = format!("{REPLAY}{}-1", (51_000..52_000).find(free).unwrap());
    let mut files = beside(&url, true);
    let its = files["ai/courses/beside/course.json"].as_str().unwrap().replace("lantern-deck", "other-deck");
    files["ai/courses/beside/course.json"] = its.into();
    let (said, ..) = read_two(&json!({ "files": files }), &[call("browser_open", &json!({ "url": url }))]);
    assert!(!said[1].contains("held out for the exam"), "{said:?}");
}

/// What the recorder still held as the video ended is heard too: the end of a chapter is where it says what to do.
#[test]
fn the_last_of_a_videos_sound_is_heard() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let mut given = given.clone();
    given["hears"] = heard_words(0, 200, "spoken").into();
    let page = format!("{}/two", text(&given, "start"));
    given["site"][page.as_str()]["video"] = film(&json!({}));
    given["site"][page.as_str()]["last"] = "its last words".into();
    let (played, mut w) = begun(&cards, &given, None);
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    assert_eq!(asked_of(&played, "its last words"), 1);
}

/// A chapter's page read again to be kept whole takes the place of its words only while nothing rests on them: notes cite its sections by
/// their numbers.
#[test]
fn a_page_kept_again_changes_no_words_that_notes_rest_on() {
    let old = "# One\n\nThe old words.";
    let kept = |chapter: Value| {
        let (cards, mut given, _) = short(&[]);
        let mut one = json!({ "n": 1, "title": "One", "url": "https://guides.example/ben/short/one", "state": "NOTED", "depth": 1,
            "kind": "TEXT", "scanned": true, "videoChecked": true, "watched": true });
        one.as_object_mut().unwrap().extend(chapter.as_object().unwrap().clone());
        given["files"] = recorded(&json!([one]), &json!({}));
        let (played, mut w) = begun(&cards, &given, None);
        let its = course(&mut w);
        let path = format!("ai/{}", course::page_path(&its.id, 1));
        let root = root_of(&w);
        root.create_dir(path.rsplit_once('/').unwrap().0).expect("made");
        root.write(&path, old.as_bytes()).expect("written");
        // Notes that are there: with none the chapter fails, and is read again.
        let notes = format!("ai/{}", course::notes_path(&its.id, 1));
        root.create_dir(notes.rsplit_once('/').unwrap().0).expect("made");
        root.write(&notes, b"- Hold it (ch. 1 \xc2\xa71).").expect("written");
        studies(&mut w, Studies::reopen);
        settle(&mut w, &played, "the end", |w| !runs(w));
        let saved = course(&mut w).chapter(1).unwrap().saved;
        (saved, String::from_utf8(root.read(&path).unwrap()).unwrap() == old)
    };
    assert_eq!(kept(json!({ "state": "READ", "depth": 0 })), (true, false), "nothing rests on them yet");
    assert_eq!(kept(json!({})), (true, false), "and none that are to be taken again");
    for (what, rests) in [
        ("noted", json!({ "depth": 2 })),
        ("noted in part", json!({ "notedThrough": 1 })),
        ("being noted", json!({ "notesMark": 0 })),
        ("a video's", json!({ "kind": "VIDEO" })),
        ("with a video", json!({ "hasVideo": true })),
    ] {
        assert_eq!(kept(rests), (true, true), "{what}");
    }
}

/// The briefs of the steps on `when`, of a study whose course is as `files` leave it and whose model is asked `rule` first.
fn briefs(when: &str, rule: Option<Value>, files: &Value) -> (Vec<String>, Window) {
    let (cards, mut given, _) = short(&[]);
    given["files"] = files.clone();
    if let Some(rule) = rule {
        given["model"].as_array_mut().unwrap().insert(0, rule);
    }
    let (played, mut w) = begun(&cards, &given, None);
    if files.is_null() {
        begins(&mut w, &played, text(&given, "start"));
    } else {
        studies(&mut w, Studies::reopen);
    }
    settle(&mut w, &played, "the end", |w| !runs(w));
    let log = played.0.seen.lock().unwrap().log.clone();
    let of = log.iter().filter(|l| l["did"] == "a step").map(|l| l["brief"].as_str().unwrap().to_string());
    (of.filter(|b| b.contains(when)).collect(), w)
}

/// A part of the playbook or the guide cut short is taken once more, told that it was begun, and then stands: never left half made at the
/// first cut, and never paid for a third time. Cut at its length or out of its rounds.
#[test]
fn a_part_cut_short_is_taken_once_more_and_no_more_than_that() {
    let looks = json!([{ "name": "course_state", "input": {} }]);
    for when in ["this part is the principle entries", "this part is the notes of chapters"] {
        for rule in [
            json!({ "when": [when], "rounds": [], "say": "Cut.", "finish": "length" }),
            json!({ "when": [when], "rounds": vec![looks.clone(); 130], "say": "Done." }),
        ] {
            let (asked, mut w) = briefs(when, Some(rule), &Value::Null);
            assert_eq!(asked.len(), 2, "{when}");
            assert!(
                asked[1].starts_with(&asked[0]) && asked[1].len() > asked[0].len(),
                "told that it was begun: {}",
                asked[1]
            );
            assert_eq!(course(&mut w).state, CourseState::Done);
        }
        let (asked, _) = briefs(when, None, &Value::Null);
        assert_eq!(asked.len(), 1, "{when}, not cut");
    }
}

/// A chapter of two parts, the first of them noted: the notes there stay as the second is taken, and what no part cited is asked for once
/// more at the end.
#[test]
fn the_notes_of_a_first_part_stay_as_the_second_is_taken() {
    let body = |n: usize| format!("## Part {n}\n\n{}\n\n", "ward ".repeat(1_600));
    let page: String = (1..=3).map(body).collect();
    let chapters = json!([{ "n": 1, "title": "One", "url": "https://guides.example/ben/short/one", "state": "READ", "kind": "TEXT",
        "saved": true, "scanned": true, "videoChecked": true, "watched": true, "notedThrough": 1, "words": 4_800 }]);
    let notes = "- The first part's own (ch. 1 \u{a7}1).\n";
    let mut files = recorded(&chapters, &json!({}));
    let (page_at, notes_at) = (course::page_path("c1", 1), course::notes_path("c1", 1));
    files[format!("ai/{page_at}")] = page.into();
    files[format!("ai/{notes_at}")] = notes.into();
    let of = |rule: &str, notes: &str| {
        let add = call("course_notes", &json!({ "chapter": 1, "notes": notes, "append": true }));
        json!({ "when": [rule], "rounds": [[add]], "say": "Done." })
    };
    // The parts leave the third section out, though it was asked for by name.
    let (asked, mut w) = briefs("chapter 1 ", Some(of("master chapter 1 of", "- Another (ch. 1 \u{a7}2).")), &files);
    let kept = String::from_utf8(root_of(&w).read(&format!("ai/{notes_at}")).unwrap()).unwrap();
    assert!(kept.starts_with(notes) && kept.contains("- Another"), "{kept}");
    let left: Vec<_> = asked.iter().filter(|b| b.contains("the notes on chapter 1 ")).collect();
    assert_eq!(left.len(), 2, "as its part ends, and at the end of all: {asked:#?}");
    assert!(left.iter().all(|b| b.contains("\u{a7}3") && !b.contains("\u{a7}1 ")), "{left:#?}");
    assert_eq!(course(&mut w).chapter(1).unwrap().state, course::ChapterState::Noted);
}

/// A replay of which nothing was noted is no noted one.
#[test]
fn a_replay_with_no_notes_is_not_noted() {
    let rule = json!({ "when": ["notes on replay 1 of"], "rounds": [], "say": "Done." });
    let (_, mut w) = briefs("notes on replay 1 of", Some(rule), &Value::Null);
    let its = course(&mut w);
    let first = its.replay(1).unwrap();
    assert!(
        !first.exam && first.state == course::ChapterState::Failed && first.error == "No notes were written.",
        "{first:?}"
    );
}

/// Captions that a player loads as it plays are read again at its end, where nothing here can listen.
#[test]
fn captions_that_come_as_it_plays_are_kept() {
    let (cards, scenes) = scenes();
    let (given, _) = scenes.into_iter().find(|(given, _)| given["name"] == "videos that cannot be watched").unwrap();
    let cues = |n: usize| json!([[0.0, heard_words(0, n, "written")]]);
    for (first, after, more) in [(80, 200, true), (80, 70, false)] {
        let mut given = given.clone();
        let page = format!("{}/two", text(&given, "start"));
        given["site"][page.as_str()]["video"] = film(&json!({ "captions": cues(first), "after": cues(after) }));
        let (played, mut w) = begun(&cards, &given, None);
        begins(&mut w, &played, text(&given, "start"));
        settle(&mut w, &played, "the end", |w| !runs(w));
        let its = course(&mut w);
        let kept = root_of(&w).read(&format!("ai/{}", course::page_path(&its.id, 2))).unwrap();
        let many = String::from_utf8(kept).unwrap().matches("written").count();
        assert_eq!(many, if more { after } else { first });
    }
}

/// The notes of the parts before stay though a step forgets to say that it adds to them: of a chapter, and of a replay.
#[test]
fn a_part_that_does_not_say_it_adds_takes_no_notes_away() {
    let body = |n: usize| format!("## Part {n}\n\n{}\n\n", "ward ".repeat(1_600));
    let page: String = (1..=2).map(body).collect();
    let url = format!(
        "{REPLAY}{}-1",
        (51_000..52_000).find(|n: &i32| !course_reading::replay_held(&format!("{REPLAY}{n}-1"))).unwrap()
    );
    let one = json!({ "n": 1, "title": "One", "url": "https://guides.example/ben/short/one", "kind": "TEXT", "saved": true, "scanned": true,
        "videoChecked": true, "watched": true, "words": 3_200 });
    let with = |more: Value| {
        let mut of = one.clone();
        of.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!([of])
    };
    let replay = json!({ "replays": [{ "n": 1, "url": url, "chapter": 1, "state": "READ", "games": 1, "players": "A - B", "notedThrough": 1 }] });
    for (tool, unit, chapters, more, page_at, notes_at) in [
        (
            "course_notes",
            "ch. 1",
            with(json!({ "state": "READ", "notedThrough": 1 })),
            json!({}),
            course::page_path("c1", 1),
            course::notes_path("c1", 1),
        ),
        (
            "replay_notes",
            "replay 1",
            with(json!({ "state": "NOTED", "depth": 9 })),
            replay,
            course::replay_text_path("c1", 1),
            course::replay_notes_path("c1", 1),
        ),
    ] {
        let first = format!("- The first part's own ({unit} \u{a7}1).\n");
        let mut files = recorded(&chapters, &more);
        files[format!("ai/{page_at}")] = page.clone().into();
        files[format!("ai/{notes_at}")] = first.clone().into();
        let number = if tool == "course_notes" { "chapter" } else { "replay" };
        let says = call(tool, &json!({ number: 1, "notes": format!("- Another ({unit} \u{a7}2).") }));
        let rule = json!({ "when": [format!("{number} 1 ")], "rounds": [[says]], "say": "Done." });
        let (asked, w) = briefs(&format!("{number} 1 "), Some(rule), &files);
        let kept = String::from_utf8(root_of(&w).read(&format!("ai/{notes_at}")).unwrap()).unwrap();
        assert!(kept.starts_with(&first) && kept.contains("- Another"), "{tool}: {kept}\n{asked:#?}");
    }
}

/// A review that finds another before the person waits for the next opening, and what the study wrote is kept for it.
#[test]
fn a_review_that_finds_another_waiting_is_not_lost() {
    let (cards, given, _) = short(&[]);
    let (played, mut w) = begun(&cards, &given, None);
    let puts = |w: &mut Window, one: Option<neue_pages::study::Review>| {
        w.hands.app.with(|host: &mut Host, _| std::mem::replace(&mut *host.talk.review.lock().unwrap(), one))
    };
    let mine = neue_pages::study::Review { before: vec![("ai/other.md".into(), None)], changes: Vec::new() };
    puts(&mut w, Some(mine.clone()));
    begins(&mut w, &played, text(&given, "start"));
    settle(&mut w, &played, "the end", |w| !runs(w));
    assert!(!course(&mut w).reviewed, "it was shown to nobody");
    assert_eq!(puts(&mut w, None), Some(mine), "the other stands");
    studies(&mut w, |s, _| s.dismiss());
    studies(&mut w, Studies::reopen);
    let changes = puts(&mut w, None).expect("its own, now").changes;
    assert!(!changes.is_empty() && course(&mut w).reviewed);
}

/// Notes that cannot be read as a step adds to them are left as they are, and not taken for none.
#[test]
fn notes_that_do_not_read_are_not_written_over() {
    let (cards, mut given, _) = short(&[]);
    let chapters = json!([{ "n": 1, "title": "One", "url": "https://guides.example/ben/short/one", "state": "READ", "kind": "TEXT",
        "saved": true, "scanned": true, "videoChecked": true, "watched": true }]);
    given["files"] = recorded(&chapters, &json!({}));
    given["files"][format!("ai/{}", course::page_path("c1", 1))] = format!("# One\n\n{}", "ward ".repeat(60)).into();
    let add = call("course_notes", &json!({ "chapter": 1, "notes": "- New (ch. 1 \u{a7}1).", "append": true }));
    let rule = json!({ "when": ["master chapter 1 of"], "rounds": [[add]], "say": "Done." });
    given["model"].as_array_mut().unwrap().insert(0, rule);
    let (played, mut w) = begun(&cards, &given, None);
    played.0.seen.lock().unwrap().turns = Some((1, String::new()));
    studies(&mut w, Studies::reopen);
    settle(&mut w, &played, "its first step", |_| played.0.seen.lock().unwrap().points >= 1);
    // A folder stands where the file is looked for: it is there, and says nothing.
    let (path, root) = (format!("ai/{}", course::notes_path("c1", 1)), root_of(&w));
    let _ = root.remove_file(&path);
    root.create_dir(&path).expect("made");
    played.0.seen.lock().unwrap().turns = None;
    let said = "is there but could not be read just now";
    settle(&mut w, &played, "the refusal", |_| played.0.seen.lock().unwrap().told.iter().any(|t| t.contains(said)));
    assert!(root.file_path(&path).unwrap().is_dir());
    study::shut(&mut w.hands.app);
    settle(&mut w, &played, "its end", |w| !runs(w));
}

/// What a study wrote is put before the person at the next opening where the guide cannot be read as it ends: never marked as seen.
#[test]
fn a_review_whose_guide_does_not_read_waits() {
    let (cards, mut given, _) = short(&[]);
    given["files"] = recorded(&json!([]), &json!({ "state": "DONE", "guideBefore": "" }));
    let wrote = json!([{ "path": "guides/lantern-deck.md", "added": ["Hold the ward."], "removed": [] }]);
    given["files"]["ai/courses/c1/wrote.json"] = wrote.to_string().into();
    let (_played, mut w) = begun(&cards, &given, None);
    let (root, guide) = (root_of(&w), "ai/guides/lantern-deck.md");
    // A folder stands where the file is looked for: it is there, and says nothing.
    root.create_dir(guide).expect("made");
    let review = |w: &mut Window| {
        w.hands.app.with(|host: &mut Host, _| host.talk.review.lock().unwrap().take()).map(|r| r.changes)
    };
    studies(&mut w, Studies::reopen);
    assert!(review(&mut w).is_none() && !course(&mut w).reviewed, "it was shown to nobody");
    std::fs::remove_dir(root.file_path(guide).unwrap()).unwrap();
    root.write(guide, b"- Hold the ward.\n").expect("written");
    studies(&mut w, Studies::reopen);
    let changes = review(&mut w).expect("offered now");
    assert!(changes.len() == 1 && changes[0].added == ["Hold the ward."] && course(&mut w).reviewed, "{changes:?}");
}
