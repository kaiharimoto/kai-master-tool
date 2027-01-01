//! Seminars, as Kotlin's app records, keeps and recovers them (`fixtures/seminars/`, written by `SeminarFixtureTest`), and what
//! `SeminarFilesTest` holds them to: a seminar the app closed on is kept whole, a failed write loses nothing, a deleted one is
//! never written back, and nobody's voice outlives it.

use neue_pages_common as common;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::said;
use common::window::Window;
use neue_core::ai::seminar::seminar::{self, DONE, PARTIAL, Seminar, SeminarEvent};
use neue_core::ai::seminar::seminar_codec;
use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::ai::seminar::seminar_recovery;
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::duel::action::DuelAction;
use neue_core::duel::log::{DuelCodec, DuelHeader};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry, DeckSection};
use neue_core::present::record::wav;
use neue_core::search::card_index::CardIndex;
use neue_core::sync::sha256;
use neue_pages::builder::{Form, Selection};
use neue_pages::library;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::seminars::files::{Entry, Files};
use neue_pages::seminars::wave::{bytes, raw_of, to_16k};
use neue_pages::seminars::ways::{Ear, Microphone, Ways};
use neue_pages::seminars::{self, Seminars};
use neue_pages::shell::{App, PageId};
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use serde_json::{Value, json};

#[path = "seminars/ended.rs"]
mod ended;
#[path = "seminars/small.rs"]
mod small;

const DECK: &str = "lantern-deck";
const BEGAN: i64 = 1_800_000_000_000;

/// A made-up computer: its clock, its microphone and its voice model.
struct Desk {
    now: AtomicI64,
    /// The microphone's blocks, in turn; none is no microphone.
    heard: Option<Vec<i16>>,
    /// How many of its blocks are still to come before it stops.
    blocks: Arc<AtomicUsize>,
    /// It is muted.
    muted: Arc<AtomicBool>,
    /// Someone else listens.
    taken: AtomicBool,
    /// After how many windows someone else begins to listen, as the model answers the last of them.
    taken_after: AtomicUsize,
    ear: Mutex<Ear>,
    /// What the model was asked: how long the sound was, and the hints.
    asked: Mutex<Vec<(usize, String, String)>>,
    /// Whether the model breaks.
    breaks: AtomicBool,
    /// Whether the model is still at the sound's last window.
    holds: AtomicBool,
    events: Mutex<Vec<String>>,
    opened: AtomicUsize,
    /// How long its microphone takes to open, by its clock, and which was asked for.
    slow: AtomicI64,
    chosen: Mutex<Vec<Option<String>>>,
    /// The loudest the model heard, in thousandths of the loudest there is.
    loudest: AtomicI64,
}

impl Desk {
    fn new(heard: Option<Vec<i16>>) -> Arc<Self> {
        Arc::new(Self {
            now: AtomicI64::new(BEGAN),
            heard,
            blocks: Arc::new(AtomicUsize::new(usize::MAX)),
            muted: Arc::default(),
            taken: AtomicBool::new(false),
            taken_after: AtomicUsize::new(usize::MAX),
            ear: Mutex::new(Ear::None),
            asked: Mutex::default(),
            breaks: AtomicBool::new(false),
            holds: AtomicBool::new(false),
            events: Mutex::default(),
            opened: AtomicUsize::new(0),
            slow: AtomicI64::new(0),
            chosen: Mutex::default(),
            loudest: AtomicI64::new(0),
        })
    }

    fn pass(&self, ms: i64) {
        self.now.fetch_add(ms, Ordering::SeqCst);
    }
}

struct Mic {
    block: Vec<i16>,
    left: Arc<AtomicUsize>,
    muted: Arc<AtomicBool>,
}

impl Microphone for Mic {
    fn rate(&self) -> i32 {
        48_000
    }

    fn channels(&self) -> i32 {
        1
    }

    fn hear(&mut self) -> Option<Vec<i16>> {
        std::thread::sleep(Duration::from_millis(1));
        let left = self.left.load(Ordering::SeqCst);
        if left == 0 {
            return None;
        }
        self.left.store(left - 1, Ordering::SeqCst);
        Some(if self.muted.load(Ordering::SeqCst) { vec![0; self.block.len()] } else { self.block.clone() })
    }
}

impl Ways for Desk {
    fn microphone(&self, chosen: Option<&str>) -> Option<Box<dyn Microphone>> {
        self.opened.fetch_add(1, Ordering::SeqCst);
        self.chosen.lock().unwrap().push(chosen.map(String::from));
        self.pass(self.slow.load(Ordering::SeqCst));
        let block = self.heard.clone()?;
        Some(Box::new(Mic { block, left: Arc::clone(&self.blocks), muted: Arc::clone(&self.muted) }))
    }

    fn taken(&self) -> bool {
        self.taken.load(Ordering::SeqCst)
    }

    fn ear(&self, _: &str) -> Ear {
        *self.ear.lock().unwrap()
    }

    fn segments(&self, _: &str, sound: &[f32], hints: &str, language: &str) -> Result<Vec<Raw>, String> {
        if self.breaks.load(Ordering::SeqCst) {
            return Err("the model fell over".into());
        }
        let loudest = sound.iter().fold(0.0, |most: f32, s| most.max(s.abs()));
        self.loudest.fetch_max((loudest * 1_000.0) as i64, Ordering::SeqCst);
        let mut asked = self.asked.lock().unwrap();
        asked.push((sound.len(), hints.into(), language.into()));
        if asked.len() >= self.taken_after.load(Ordering::SeqCst) {
            self.taken.store(true, Ordering::SeqCst);
        }
        self.pass(7);
        let nth = asked.len();
        drop(asked);
        while nth > 1 && self.holds.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(vec![Raw { t0: 0, t1: 100, text: format!("Window {nth}.") }])
    }

    fn event(&self, words: &str) {
        self.events.lock().unwrap().push(words.into());
    }

    fn now(&self) -> i64 {
        self.now.load(Ordering::SeqCst)
    }
}

fn fixture(name: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/seminars").join(name);
    serde_json::from_str(&std::fs::read_to_string(path).expect("the fixture")).expect("JSON")
}

fn cards() -> Vec<Card> {
    fixture("played.json")["cards"].as_array().unwrap().iter().map(said::card).collect()
}

fn text<'a>(of: &'a Value, key: &str) -> &'a str {
    of[key].as_str().unwrap_or_else(|| panic!("no {key} in {of}"))
}

/// A window with the made-up cards, the deck opened, and the computer's ways handed over.
fn window(computer: &Arc<Desk>) -> Window {
    let mut w = Window::bare(Form::Desk, (1600, 1000), 1.0);
    let app = &mut w.hands.app;
    let cards = cards();
    let deck = Deck { main: vec![cards[1].id, cards[2].id], ..Deck::default() };
    app.builder.renew_pool(CardIndex::build(cards));
    let (at, name) = (library::now(), "Lanterns".to_string());
    let entry = DeckEntry { id: DECK.into(), name, deck, created_at: at, updated_at: at, notes: String::new() };
    decks::put(app.library.as_deref().unwrap(), &StoredDeck { entry, extended: None }).expect("kept");
    assert!(library::load(app, DECK));
    seminars::opened_by(app, Arc::clone(computer) as Arc<dyn Ways>);
    w.settled();
    w
}

fn with<R>(w: &mut Window, does: impl FnOnce(&mut Seminars, &mut App) -> R) -> R {
    w.hands.app.with(does)
}

fn its(w: &Window) -> &Seminars {
    w.hands.app.held::<Seminars>().expect("begun")
}

/// What the list reads.
fn listed(w: &Window) -> Vec<Entry> {
    let files = its(w).files().expect("files");
    files.sweep();
    files.all()
}

fn root(w: &Window) -> DataRoot {
    w.hands.app.folder.clone().unwrap()
}

/// The window ticks until `done`.
fn until(w: &mut Window, what: &str, done: impl Fn(&mut Window) -> bool) {
    let begun = Instant::now();
    while !done(w) {
        assert!(begun.elapsed() < Duration::from_mins(1), "{what} never came");
        std::thread::sleep(Duration::from_millis(3));
        w.settled();
    }
}

fn one(root: &DataRoot, deck: &str) -> Seminar {
    let files = root.files(&format!("ai/seminars/{deck}")).expect("a folder");
    let [file] = &files[..] else { panic!("{files:?}") };
    let text = String::from_utf8(root.read(file).unwrap()).unwrap();
    seminar_codec::read(Some(&text)).expect("a seminar")
}

fn puts(root: &DataRoot, path: &str, bytes: &[u8]) {
    let at = root.file_path(path).expect("inside");
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, bytes).unwrap();
}

fn has(root: &DataRoot, path: &str) -> bool {
    root.size(path).is_ok()
}

fn written(s: &Seminar) -> String {
    seminar_codec::write(s).expect("written")
}

/// Sound as the fixture makes it.
fn sound(rate: i32, channels: i32, frames: i64, told: i64) -> Vec<u8> {
    let samples: Vec<i16> =
        (0..frames * i64::from(channels)).map(|i| i16::try_from((i * 7919) % 20011 - 10005).unwrap()).collect();
    [wav::header(rate, channels, told).to_vec(), bytes(&samples)].concat()
}

fn a_sound(path: &str) -> bool {
    path.strip_suffix(".wav").is_some()
}

/// Every file of the seminars by its path: a text whole, a sound by its sum.
fn kept(root: &DataRoot) -> BTreeMap<String, String> {
    fn walk(root: &DataRoot, dir: &str, out: &mut BTreeMap<String, String>) {
        for name in root.list(dir).unwrap_or_default() {
            let path = format!("{dir}/{name}");
            match root.read(&path) {
                Ok(bytes) if a_sound(&path) => {
                    out.insert(path, sha256::hex(&bytes));
                }
                Ok(bytes) => {
                    out.insert(path, String::from_utf8_lossy(&bytes).into_owned());
                }
                Err(_) => walk(root, &path, out),
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, "seminar-audio", &mut out);
    walk(root, "ai/seminars", &mut out);
    out
}

fn groups(of: &Value) -> DeckGroups {
    let group = |(n, g): (usize, &Value)| DeckGroup {
        id: text(g, "id").into(),
        name: text(g, "name").into(),
        color: 0,
        order: i32::try_from(n).unwrap(),
    };
    let card = |c: &Value| (CardId(i32::try_from(c[0].as_i64().unwrap()).unwrap()), c[1].as_str().unwrap().to_string());
    DeckGroups {
        groups: of["groups"].as_array().unwrap().iter().enumerate().map(group).collect(),
        assignments: of["cards"].as_array().unwrap().iter().map(card).collect(),
        ..DeckGroups::default()
    }
}

#[test]
fn a_seminar_is_said_in_kotlins_words() {
    let (asked, played) = (fixture("asked.json"), fixture("played.json"));
    let all = |key: &str| asked[key].as_array().unwrap().clone();
    let clocks: Value = all("clocks").iter().map(|ms| json!(seminars::clock(ms.as_i64().unwrap()))).collect();
    assert_eq!(clocks, played["clocks"]);
    let said = |of: &Value| {
        let s = seminar_codec::read(Some(&of.to_string())).expect("a seminar");
        [json!(seminars::state(&s, true)), json!(seminars::state(&s, false))]
    };
    assert_eq!(all("states").iter().flat_map(said).collect::<Value>(), played["states"]);
    let words = |of: &Value| json!(seminars::group_words(&groups(&of["before"]), &groups(&of["after"])));
    assert_eq!(all("groups").iter().map(words).collect::<Value>(), played["groups"]);
}

#[test]
fn what_an_app_left_behind_is_kept_and_what_is_nobodys_is_swept() {
    let (asked, played) = (fixture("asked.json"), fixture("played.json"));
    for (scene, theirs) in asked["left"].as_array().unwrap().iter().zip(played["left"].as_array().unwrap()) {
        let dir = tempfile::tempdir().unwrap();
        let root = DataRoot::open_at(&dir.path().join("data")).unwrap();
        for of in scene["files"].as_array().unwrap() {
            let n = |key: &str| of[key].as_i64().unwrap();
            let bytes = of["text"].as_str().map_or_else(
                || {
                    sound(
                        i32::try_from(n("rate")).unwrap(),
                        i32::try_from(n("channels")).unwrap(),
                        n("frames"),
                        n("told"),
                    )
                },
                |text| text.as_bytes().to_vec(),
            );
            puts(&root, text(of, "path"), &bytes);
        }
        let files = Files::new(root.clone(), Desk::new(None));
        files.recover();
        files.sweep();
        for of in scene["delete"].as_array().into_iter().flatten() {
            files.delete(text(of, "deck"), text(of, "id"), of["sound"].as_bool().unwrap());
        }
        let name = text(scene, "name");
        assert_eq!(json!(kept(&root)), theirs["files"], "{name}");
        let listed = files
            .all()
            .into_iter()
            .map(|e| format!("{}/{} {} {}", e.seminar.deck, e.seminar.id, e.sound, e.duels.join(" ")));
        let mut listed: Vec<String> = listed.collect();
        listed.sort();
        assert_eq!(json!(listed), theirs["listed"], "{name}");
    }
}

/// The same with what differs from one run to the next taken out: when it was.
fn plainly(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if let Some(key) =
            ["\"at\":", "\"saved\":"].into_iter().find(|k| rest.starts_with(k) && digits(&rest[k.len()..]) > 0)
        {
            out += &format!("{key}0");
            rest = &rest[key.len() + digits(&rest[key.len()..])..];
        } else if rest.starts_with("s1") && digits(&rest[1..]) == 13 {
            out += "s<ms>";
            rest = &rest[14..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn does(w: &mut Window, cards: &[Card], step: &Value) {
    let app = &mut w.hands.app;
    let nth = |of: &Value| cards[usize::try_from(of.as_i64().unwrap()).unwrap() - 1].clone();
    let card = |of: &Value| of.is_number().then(|| nth(of).id);
    let section = |of: &str| match of {
        "MAIN" => DeckSection::Main,
        "SIDE" => DeckSection::Side,
        _ => DeckSection::Extra,
    };
    let (kind, what) =
        step.as_object().unwrap().iter().find(|(k, _)| !["to", "from", "by", "name"].contains(&k.as_str())).unwrap();
    match kind.as_str() {
        "page" => {
            let page = PageId::ALL.into_iter().find(|page| page.title() == what.as_str().unwrap()).unwrap();
            app.go(page, None);
        }
        "add" => assert!(app.builder.add_card(&nth(what), section(text(step, "to")))),
        "remove" => {
            let (id, section) = (nth(what).id, section(text(step, "from")));
            let at = app.builder.deck.section(section).iter().rposition(|c| *c == id).unwrap();
            assert!(app.builder.remove_at(&nth(what), section, i32::try_from(at).unwrap()));
        }
        "read" => app.desk.viewing = card(what),
        "pick" => app.builder.selection = card(what).map(|id| Selection::InPool(id, 0)),
        "assign" => app.builder.assign_card_to_group(nth(what).id, Some(text(step, "group"))),
        "group" => {
            let id = what.as_str().unwrap().to_string();
            let groups = &mut app.builder.groups.groups.groups;
            groups.retain(|g| g.id != id);
            groups.push(DeckGroup { id, name: text(step, "name").into(), color: 0, order: 0 });
        }
        "mark" => app.with(|s: &mut Seminars, app| s.mark(app)),
        "pause" => app.with(|s: &mut Seminars, app| s.pause(app)),
        "resume" => app.with(|s: &mut Seminars, _| s.resume()),
        "deal" => {
            let header: DuelHeader = said::stored(&what.to_string());
            app.with(|d: &mut Duels, app| d.start(app, &header));
        }
        "act" => {
            let by = i32::try_from(step["by"].as_i64().unwrap()).unwrap();
            let action = action(what);
            assert!(app.with(|d: &mut Duels, app| d.act(app, &[action], Some(by))), "{what}");
        }
        "undo" => app.with(|d: &mut Duels, app| d.undo(app)),
        "new" => {
            // What was changed is kept first, as the page does.
            library::save_builder(app).expect("kept");
            app.builder.new_deck();
        }
        "save" => assert!(library::save_builder(app).is_ok()),
        "called" => app.builder.name = what.as_str().expect("a name").into(),
        "load" => assert!(library::load(app, DECK)),
        _ => panic!("no step {kind}"),
    }
}

/// An action by the words a log keeps it in.
fn action(of: &Value) -> DuelAction {
    let record = json!({ "header": {}, "entries": [{ "i": 0, "action": of }] });
    DuelCodec::decode(&record.to_string()).expect("a record").entries[0].action.clone()
}

#[test]
fn what_the_person_does_is_written_as_kotlin_writes_it() {
    let (asked, played) = (fixture("asked.json"), fixture("played.json"));
    let desk = Desk::new(None);
    let mut w = window(&desk);
    let cards = cards();
    with(&mut w, Seminars::start);
    assert!(its(&w).recording());
    for step in asked["taught"].as_array().unwrap() {
        desk.pass(40);
        does(&mut w, &cards, step);
        w.settled();
    }
    with(&mut w, Seminars::stop);
    let root = root(&w);
    let refs =
        |e: &SeminarEvent| e.refs.0.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<serde_json::Map<_, _>>();
    let mut ours: Vec<Value> =
        one(&root, DECK).events.iter().map(|e| json!({ "kind": e.kind, "words": e.words, "refs": refs(e) })).collect();
    let files: BTreeMap<String, String> =
        kept(&root).into_iter().map(|(path, text)| (plainly(&path), plainly(&text))).collect();
    ours.extend(files.iter().filter(|(path, _)| path.contains("duels/")).map(|(path, text)| json!({ path: text })));
    ours.push(json!({ "paths": files.keys().collect::<Vec<_>>() }));
    let theirs = played["taught"].as_array().unwrap();
    for (n, (ours, theirs)) in ours.iter().zip(theirs).enumerate() {
        assert_eq!(ours, theirs, "line {n}");
    }
    assert_eq!(ours.len(), theirs.len());
    // Its log is the one place its seed is, on this device alone.
    let text = written(&one(&root, DECK));
    assert!(!text.contains("77120396450"), "the duel's seed was told");
}

/// A tenth of a second at 48 kHz, loud enough to be read.
fn voice() -> Vec<i16> {
    (0..4_800).map(|i| if i % 96 < 48 { 9_000 } else { -9_000 }).collect()
}

fn working(w: &Window) -> Option<Seminar> {
    let dir = format!("seminar-audio/{DECK}");
    let path = root(w).list(&dir).ok()?.into_iter().find(|name| name.ends_with(seminar::WORKING))?;
    seminar_codec::read(String::from_utf8(root(w).read(&format!("{dir}/{path}")).ok()?).ok().as_deref())
}

fn raw(w: &Window) -> Option<u64> {
    let dir = format!("seminar-audio/{DECK}");
    let name = root(w).list(&dir).ok()?.into_iter().find(|name| name.ends_with(".raw.wav"))?;
    root(w).size(&format!("{dir}/{name}")).ok()
}

fn note(w: &mut Window) -> String {
    w.settled();
    w.said().join("\n")
}

/// Recording, its sound heard by the microphone's thread and its first second written.
fn records(desk: &Arc<Desk>) -> Window {
    let mut w = window(desk);
    with(&mut w, Seminars::start);
    until(&mut w, "the sound", |w| raw(w).is_some_and(|long| long > 44));
    w
}

#[test]
fn only_the_working_copy_is_written_while_it_records_and_the_whole_when_it_stops() {
    let desk = Desk::new(Some(voice()));
    let mut w = records(&desk);
    let text = format!("ai/seminars/{DECK}/s{BEGAN}.json");
    assert_eq!(working(&w).map(|s| s.duration_ms), Some(0), "at once, for a crash in the first seconds");
    desk.pass(19_999);
    w.settled();
    assert_eq!(working(&w).unwrap().duration_ms, 0);
    with(&mut w, Seminars::mark);
    desk.pass(1);
    w.settled();
    assert_eq!(working(&w).unwrap().duration_ms, 20_000);
    assert!(!has(&root(&w), &text), "sync stays quiet");

    with(&mut w, Seminars::pause);
    assert!(its(&w).paused());
    assert_eq!(one(&root(&w), DECK).duration_ms, 20_000);
    desk.pass(5_000);
    assert_eq!(its(&w).elapsed(), 20_000, "a pause stops the clock");
    with(&mut w, Seminars::mark);
    // What is heard while it is paused is not written: the sound stands still, once what was on its way is down.
    until(&mut w, "a sound that stands still", |w| {
        let long = raw(w);
        std::thread::sleep(Duration::from_millis(120));
        raw(w) == long
    });
    let long = raw(&w);
    with(&mut w, |s, _| s.resume());
    until(&mut w, "the sound again", |w| raw(w) > long);
    desk.pass(1_000);
    with(&mut w, Seminars::stop);
    assert!(!its(&w).recording());
    let s = one(&root(&w), DECK);
    let marks: Vec<i64> = s.events.iter().filter(|e| e.kind == seminar::MARK).map(|e| e.at).collect();
    assert_eq!((s.duration_ms, marks), (21_000, vec![19_999]));
    assert!(!seminar_recovery::interrupted(&s) && working(&w).is_none());
    let kept = format!("seminar-audio/{DECK}/{}.wav", s.id);
    until(&mut w, "the sound kept", |w| has(&root(w), &kept) && raw(w).is_none());
    let info = root(&w).read(&kept).unwrap();
    let info = wav::read(&info, info.len() as i64).unwrap();
    assert_eq!((info.rate, info.channels), (16_000, 1));
    until(&mut w, "the word", |w| w.said().iter().any(|said| said == "Seminar kept: 0:21"));
    assert_eq!(desk.asked.lock().unwrap().len(), 0, "nothing here writes it out");
}

#[test]
fn without_a_microphone_it_goes_on_and_says_so() {
    let desk = Desk::new(None);
    let mut w = window(&desk);
    with(&mut w, Seminars::start);
    until(&mut w, "the word", |w| its(w).trouble.is_some());
    assert!(note(&mut w).contains("No microphone could be opened: the seminar is recording without your voice"));
    assert_eq!(desk.opened.load(Ordering::SeqCst), 2, "tried once more");
    assert!(its(&w).recording() && its(&w).holds_the_microphone() && raw(&w).is_none());
    with(&mut w, Seminars::pause);
    with(&mut w, |s, _| s.resume());
    with(&mut w, Seminars::stop);
    assert_eq!(one(&root(&w), DECK).events.len(), 2);

    // One that stops by itself is said too, and what it heard is kept.
    let desk = Desk::new(Some(voice()));
    let mut w = records(&desk);
    desk.blocks.store(0, Ordering::SeqCst);
    until(&mut w, "the word", |w| its(w).trouble.is_some());
    assert!(note(&mut w).contains("The microphone stopped"));
    with(&mut w, Seminars::stop);
    until(&mut w, "the sound", |w| kept(&root(w)).keys().any(|path| path.ends_with("00.wav")));
}

#[test]
fn a_seminar_needs_a_saved_deck_and_there_is_one_at_a_time() {
    let desk = Desk::new(None);
    let mut w = window(&desk);
    w.hands.app.builder.new_deck();
    with(&mut w, Seminars::start);
    assert!(!its(&w).recording());
    assert!(note(&mut w).contains("Save the deck first: a seminar belongs to a saved deck"));
    assert!(library::load(&mut w.hands.app, DECK));
    w.hands.app.guest = true;
    with(&mut w, Seminars::start);
    assert!(!its(&w).recording(), "nor a guest's browser");
    w.hands.app.guest = false;
    for refused in [true, false] {
        w.hands.app.android = refused;
        with(&mut w, Seminars::start);
        assert_eq!(its(&w).recording(), !refused, "the desk alone records");
    }
    desk.pass(500);
    with(&mut w, Seminars::start);
    assert_eq!(its(&w).elapsed(), 500, "the one recording goes on");
    // Two begun in the same moment are two.
    with(&mut w, Seminars::stop);
    desk.pass(-500);
    with(&mut w, Seminars::start);
    with(&mut w, Seminars::stop);
    let mut names = root(&w).files(&format!("ai/seminars/{DECK}")).unwrap();
    names.sort();
    let of = |tail: &str| format!("ai/seminars/{DECK}/s{BEGAN}{tail}.json");
    assert_eq!(names, [of("-1"), of("")]);
}

#[test]
fn an_app_that_closes_on_one_keeps_it_and_the_next_says_where_it_closed() {
    let desk = Desk::new(Some(voice()));
    let mut w = records(&desk);
    desk.pass(3_000);
    seminars::shut(&mut w.hands.app);
    let root = root(&w);
    let (synced, copy) = (one(&root, DECK), working(&w).expect("a copy"));
    assert_eq!((synced.duration_ms, copy.duration_ms), (3_000, 3_000));
    assert!(!seminar_recovery::interrupted(&synced));
    let long = raw(&w).expect("the recording as it stands");
    assert!(long > 44);

    // The next start, on the same folder.
    seminars::opened_by(&mut w.hands.app, Desk::new(None));
    until(&mut w, "the recording kept", |w| raw(w).is_none() && working(w).is_none());
    let s = one(&root, DECK);
    assert!(seminar_recovery::interrupted(&s) && s.duration_ms == 3_000);
    let kept = root.size(&format!("seminar-audio/{DECK}/{}.wav", s.id)).expect("its sound");
    assert_eq!((kept - 44) / 2, (long - 44) / 6, "a third of the samples, every one of them");
}

/// A copy that cannot be read just now is no copy of nothing: it stays, and so does what was kept of it before. One whose bytes
/// are not all letters is a seminar all the same.
#[test]
fn a_copy_that_cannot_be_read_is_never_removed() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open_at(&dir.path().join("data")).unwrap();
    let desk = Desk::new(None);
    let files = Files::new(root.clone(), Arc::clone(&desk) as Arc<dyn Ways>);
    let mut said = br#"{"id":"s41","deck":"odd-deck","deckName":"Lanterns"#.to_vec();
    said.push(0xff);
    said.extend(br#"","durationMs":5000}"#);
    let copy = seminar::working("odd-deck", "s41");
    puts(&root, &copy, &said);
    // A folder stands where another's copy is looked for: it is there, and says nothing.
    let held = seminar::working("odd-deck", "s42");
    puts(&root, &format!("{held}/in-the-way"), b"x");
    // And one that was read, and is no seminar.
    let none = seminar::working("odd-deck", "s43");
    puts(&root, &none, b"nothing");
    // The sound of the one stays with it, though its words are nowhere else; that of what is no seminar goes.
    let sounds = ["s42", "s43"].map(|id| seminar::audio("odd-deck", id));
    for path in &sounds {
        puts(&root, path, b"a sound");
    }
    files.recover();
    files.sweep();
    assert_eq!(files.read("odd-deck", "s41").expect("kept").deck_name, "Lanterns\u{fffd}");
    assert_eq!(files.all().len(), 1);
    assert!(!has(&root, &copy) && !has(&root, &none) && root.size(&format!("{held}/in-the-way")).is_ok());
    assert_eq!(sounds.map(|path| has(&root, &path)), [true, false]);
    let events = desk.events.lock().unwrap();
    assert!(events.iter().any(|e| e.starts_with("A seminar could not be recovered (s42): ")), "{events:?}");
}

#[test]
fn a_failed_write_keeps_the_working_copy_to_recover() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open_at(&dir.path().join("data")).unwrap();
    let s = seminar_codec::read(Some(r#"{"id":"s40","deck":"fail-deck","durationMs":5000}"#)).unwrap();
    let copy = seminar::working(&s.deck, &s.id);
    puts(&root, &copy, written(&s).as_bytes());
    // A folder with something in it stands where the synced file goes.
    let text = format!("ai/{}", seminar::path(&s.deck, &s.id));
    puts(&root, &format!("{text}/in-the-way"), b"x");
    let desk = Desk::new(None);
    let files = Files::new(root.clone(), Arc::clone(&desk) as Arc<dyn Ways>);
    files.recover();
    files.sweep();
    assert!(has(&root, &copy), "kept for the next start");
    assert!(desk.events.lock().unwrap()[0].starts_with("A seminar could not be recovered (s40): "));
    std::fs::remove_dir_all(root.file_path(&text).unwrap()).unwrap();
    files.recover();
    assert!(!has(&root, &copy) && files.read(&s.deck, &s.id).is_some());

    // The same of one that is stopped: the person is told, and the copy stays.
    let mut w = window(&desk);
    with(&mut w, Seminars::start);
    // Its one note at a time: that there is no microphone here has been said before the next is looked for.
    until(&mut w, "the microphone's word", |w| {
        w.said().iter().any(|said| said.starts_with("No microphone could be opened"))
    });
    puts(&self::root(&w), &format!("ai/seminars/{DECK}/s{BEGAN}.json/in-the-way"), b"x");
    with(&mut w, Seminars::pause);
    assert!(note(&mut w).contains("The seminar could not be written now"));
    with(&mut w, Seminars::stop);
    until(&mut w, "the word", |w| {
        w.said().iter().any(|said| said.starts_with("The seminar could not be written: it is"))
    });
    assert!(working(&w).is_some());
}

/// Where the folder will not say of any name whether it is free, one is looked for no longer than it takes to see that, and the working
/// copy stays (B1422).
#[cfg(unix)]
#[test]
fn a_seminar_where_nothing_can_be_looked_at_begins_and_is_not_looked_for_without_end() {
    let mut w = window(&Desk::new(None));
    let elsewhere = tempfile::tempdir().expect("another folder");
    root(&w).create_dir("ai").expect("made");
    std::os::unix::fs::symlink(elsewhere.path(), w.dir.path().join("data/ai/seminars")).expect("linked");
    with(&mut w, Seminars::start);
    assert!(its(&w).recording());
    with(&mut w, Seminars::stop);
    until(&mut w, "the word", |w| {
        w.said().iter().any(|said| said.starts_with("The seminar could not be written: it is"))
    });
    assert!(working(&w).is_some());
    assert_eq!(std::fs::read_dir(elsewhere.path()).expect("listed").count(), 0);
}

#[test]
fn a_seminar_deleted_while_it_is_written_out_is_not_written_back() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open_at(&dir.path().join("data")).unwrap();
    let files = Files::new(root, Desk::new(None));
    let of = |id: &str, deck: &str| Seminar { id: id.into(), deck: deck.into(), ..blank() };
    let (one, two) = (of("s20", "gone-deck"), of("s21", "kept-deck"));
    assert!(!files.keep(&two, true), "one that is not there is not brought back");
    assert!(files.keep(&one, false) && files.keep(&two, false) && files.keep(&two, true));
    files.forget(&one.deck, Some(&one.id));
    files.delete(&one.deck, &one.id, false);
    assert!(!files.keep(&one, true) && !files.keep(&one, false) && files.read(&one.deck, &one.id).is_none());
    files.forget(&two.deck, None);
    assert!(!files.keep(&two, true) && !files.keep(&two, false));
}

#[test]
fn a_deck_deleted_takes_the_seminar_recording_with_it() {
    let desk = Desk::new(Some(voice()));
    let mut w = records(&desk);
    library::delete(&mut w.hands.app, DECK).expect("deleted");
    assert!(!its(&w).recording());
    until(&mut w, "nothing left", |w| kept(&root(w)).is_empty());
    std::thread::sleep(Duration::from_millis(100));
    w.settled();
    assert_eq!(kept(&root(&w)), BTreeMap::new());
}

/// A kept seminar with `seconds` of sound at 16 kHz: loud, but for a quiet tenth each five seconds.
fn spoken(w: &Window, id: &str, seconds: usize) -> Seminar {
    let s = Seminar {
        id: id.into(),
        deck: DECK.into(),
        deck_name: "Lanterns".into(),
        duration_ms: seconds as i64 * 1000,
        sound_from: 250,
        ..blank()
    };
    let samples: Vec<i16> =
        (0..seconds * 16_000).map(|i| if i % 80_000 >= 78_400 { 0 } else { [9_000, -9_000][i / 20 % 2] }).collect();
    let header = wav::header(16_000, 1, samples.len() as i64 * 2);
    puts(&root(w), &format!("seminar-audio/{DECK}/{id}.wav"), &[header.to_vec(), bytes(&samples)].concat());
    puts(&root(w), &format!("ai/seminars/{DECK}/{id}.json"), written(&s).as_bytes());
    s
}

fn blank() -> Seminar {
    seminar_codec::read(Some(r#"{"id":"s","deck":"d"}"#)).expect("a seminar")
}

fn writes_out(w: &mut Window, id: &str, again: bool) {
    with(w, |s, app| s.transcribe(app, DECK, id, again));
}

fn quiet(w: &mut Window) {
    until(w, "the end", |w| its(w).listening().is_none());
}

#[test]
fn a_seminar_is_written_out_on_its_own_clock_and_goes_on_from_where_it_stopped() {
    let desk = Desk::new(None);
    let mut w = window(&desk);
    spoken(&w, "s1", 60);
    writes_out(&mut w, "s1", false);
    assert!(its(&w).listening().is_none(), "nothing here can");
    *desk.ear.lock().unwrap() = Ear::NeedsModel;
    writes_out(&mut w, "s1", false);
    assert!(note(&mut w).contains("download the speech model first"));

    *desk.ear.lock().unwrap() = Ear::Ready;
    // Whoever listens at the microphone goes first.
    desk.taken.store(true, Ordering::SeqCst);
    writes_out(&mut w, "s1", false);
    until(&mut w, "how long it is", |w| its(w).listening().is_some_and(|at| at.total == 60_000));
    writes_out(&mut w, "s1", true);
    std::thread::sleep(Duration::from_millis(80));
    assert_eq!(desk.asked.lock().unwrap().len(), 0);
    desk.taken.store(false, Ordering::SeqCst);
    until(&mut w, "the word", |w| w.said().iter().any(|said| said.starts_with("Seminar written out: ")));
    quiet(&mut w);
    let s = one(&root(&w), DECK);
    // Cut in the quiet of the 25th second, then of the 50th, then at the end.
    let lines: Vec<(i64, i64)> = s.speech.iter().map(|l| (l.from, l.to)).collect();
    assert_eq!(lines, [(250, 1_250), (25_250, 26_250), (50_250, 51_250)]);
    assert_eq!((s.transcription.state.as_str(), s.transcription.up_to_ms), (DONE, 60_000));
    assert_eq!(s.transcription.model, "base.en");
    let asked = desk.asked.lock().unwrap().clone();
    assert_eq!(asked.iter().map(|a| a.0).collect::<Vec<_>>(), [400_000, 400_000, 160_000]);
    assert_eq!(desk.loudest.load(Ordering::SeqCst), 274, "as loud as it was said: 9,000 of 32,768");
    assert_eq!(asked[0].1, "A Yu-Gi-Oh! deck seminar about Lanterns. Lantern Keeper, Ember, the First Light");
    let said = desk
        .events
        .lock()
        .unwrap()
        .iter()
        .any(|e| e == "A seminar written out (s1, base.en): 3 windows, 7 ms each, the longest 7 ms");
    assert!(said, "{:?}", desk.events.lock().unwrap());
    assert!(has(&root(&w), &format!("seminar-audio/{DECK}/s1.wav")), "the sound is kept unless the person says not");

    // Again from the start, and broken off in the second window: what was there before stands past it.
    let read = AtomicUsize::new(0);
    desk.asked.lock().unwrap().clear();
    let before = s.speech[1].text.clone();
    let mut half = s.clone();
    (half.transcription.state, half.transcription.up_to_ms) = (PARTIAL.into(), 25_000);
    puts(&root(&w), &format!("ai/seminars/{DECK}/s1.json"), written(&half).as_bytes());
    writes_out(&mut w, "s1", false);
    until(&mut w, "the end", |w| read.fetch_add(1, Ordering::SeqCst) > 0 && its(w).listening().is_none());
    assert_eq!(desk.asked.lock().unwrap().len(), 2, "what was read is not read again");
    let s = one(&root(&w), DECK);
    assert_eq!(s.speech.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Window 1.", "Window 1.", "Window 2."]);
    assert_eq!((s.speech.len(), before.as_str()), (3, "Window 2."));

    desk.breaks.store(true, Ordering::SeqCst);
    writes_out(&mut w, "s1", true);
    quiet(&mut w);
    assert!(note(&mut w).contains("The seminar could not be written out: the model fell over"));
    assert_eq!(one(&root(&w), DECK), s, "nothing read, nothing lost");
}

#[test]
fn a_new_reading_stopped_early_loses_none_of_the_old() {
    let desk = Desk::new(None);
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = window(&desk);
    let mut s = spoken(&w, "s1", 60);
    s.speech = [(300, "One"), (30_000, "Two"), (52_000, "Three")]
        .map(|(from, text)| said::stored(&json!({ "from": from, "to": from + 100, "text": text }).to_string()))
        .to_vec();
    s.transcription.state = DONE.into();
    puts(&root(&w), &format!("ai/seminars/{DECK}/s1.json"), written(&s).as_bytes());
    writes_out(&mut w, "s1", true);
    // Stopped once the first window is in: the rest is held up by another who listens.
    until(&mut w, "a window", |_| {
        let one = !desk.asked.lock().unwrap().is_empty();
        desk.taken.store(one, Ordering::SeqCst);
        one
    });
    with(&mut w, |s, _| s.stop_transcribing());
    quiet(&mut w);
    let now = one(&root(&w), DECK);
    let n = desk.asked.lock().unwrap().len();
    let mut expected: Vec<&str> = ["Window 1.", "Window 2.", "Window 3."][..n].to_vec();
    expected.extend(&["One", "Two", "Three"][n..]);
    assert_eq!(now.speech.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), expected);
}

#[test]
fn what_is_read_is_kept_each_few_windows_and_done_only_at_the_end() {
    let desk = Desk::new(None);
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = window(&desk);
    // Held up by another who listens after `n` windows, as the file then stands, and stopped there.
    let after = |w: &mut Window, seconds: usize, n: usize| {
        desk.asked.lock().unwrap().clear();
        desk.taken.store(false, Ordering::SeqCst);
        desk.taken_after.store(n, Ordering::SeqCst);
        spoken(w, "s1", seconds);
        writes_out(w, "s1", true);
        until(w, "the windows", |w| its(w).listening().map_or(0, |at| at.done) / 25_000 >= n as i64);
        let stood = one(&root(w), DECK).transcription;
        with(w, |s, _| s.stop_transcribing());
        quiet(w);
        (stood.up_to_ms, one(&root(w), DECK).transcription)
    };
    let (stood, now) = after(&mut w, 230, 8);
    assert!(stood >= 200_000, "the eighth is written before anything stops it: {stood}");
    assert_eq!(now.state, PARTIAL);
    // The rest of the sound is read into memory with the second window, and is not yet written out.
    let (_, now) = after(&mut w, 54, 1);
    assert!(now.state == PARTIAL && now.up_to_ms < 54_000, "{now:?}");
}

#[test]
fn a_silent_stretch_is_not_read_for_the_words_after_it() {
    let desk = Desk::new(None);
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = window(&desk);
    spoken(&w, "s1", 40);
    let samples: Vec<i16> = (0..40 * 16_000).map(|i| if i < 30 * 16_000 { 0 } else { 9_000 }).collect();
    let header = wav::header(16_000, 1, samples.len() as i64 * 2);
    puts(&root(&w), &format!("seminar-audio/{DECK}/s1.wav"), &[header.to_vec(), bytes(&samples)].concat());
    writes_out(&mut w, "s1", false);
    quiet(&mut w);
    let s = one(&root(&w), DECK);
    assert_eq!((desk.asked.lock().unwrap().len(), s.speech.len()), (1, 1));
    assert!(s.speech[0].from >= 28_000 && s.transcription.state == DONE);
}

#[test]
fn a_seminar_is_written_out_by_itself_and_its_sound_goes_when_the_person_keeps_none() {
    let desk = Desk::new(Some(voice()));
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = records(&desk);
    w.hands.app.update_settings(|s| s.ai.seminar.keep_audio = false);
    with(&mut w, Seminars::stop);
    until(&mut w, "it written out", |w| one(&root(w), DECK).transcription.state == DONE);
    until(&mut w, "its sound gone", |w| !kept(&root(w)).keys().any(|path| a_sound(path)));
    assert!(!one(&root(&w), DECK).speech.is_empty());
}

#[test]
fn the_list_shows_what_is_kept_and_a_seminar_goes_with_all_that_is_beside_it() {
    let desk = Desk::new(None);
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = window(&desk);
    let (old, new) = (spoken(&w, "s1", 1), spoken(&w, "s2", 60));
    let root = root(&w);
    puts(&root, &format!("ai/seminars/{DECK}/s2.json"), written(&Seminar { started_at: 9, ..new }).as_bytes());
    puts(&root, &seminar::duel(DECK, "s2", "d1"), b"{}");
    let all = listed(&w);
    let entry = &all[0];
    assert_eq!((entry.seminar.id.as_str(), entry.duels.as_slice()), ("s2", &["d1".to_string()][..]));
    assert_eq!(entry.sound, 44 + 60 * 32_000);
    assert!(!with(&mut w, |s, app| s.open_duel(app, &old, "d9")));
    assert!(note(&mut w).contains("That duel is not kept on this computer"));

    // Deleted while it is written out: it stays gone.
    desk.taken.store(true, Ordering::SeqCst);
    writes_out(&mut w, "s2", false);
    until(&mut w, "it begun", |w| its(w).listening().is_some_and(|at| at.total > 0));
    with(&mut w, |s, app| s.delete(app, DECK, "s2", false));
    desk.taken.store(false, Ordering::SeqCst);
    with(&mut w, |s, app| s.delete(app, DECK, "s1", true));
    let left = listed(&w);
    assert!(left.len() == 1 && left[0].sound == 0);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(kept(&root).into_keys().collect::<Vec<_>>(), [format!("ai/seminars/{DECK}/s1.json")]);
}

/// The person's voice: gone when its text is, and never for a folder that would not be read just then.
#[test]
fn a_sound_goes_only_when_its_text_is_gone_for_certain() {
    let w = window(&Desk::new(None));
    let root = root(&w);
    let files = Files::new(root.clone(), Desk::new(None));
    let sound = seminar::audio(DECK, "s1");
    let duel = seminar::duel(DECK, "s1", "d1");
    let puts_all =
        || [&sound, &raw_of(&sound), &format!("{sound}.part"), &duel].map(|path| puts(&root, path, b"voice"));
    let left = || kept(&root).into_keys().filter(|path| path.starts_with("seminar-audio")).collect::<Vec<_>>();
    // What stands where its folder should be cannot be listed.
    puts_all();
    let folder = format!("ai/seminars/{DECK}");
    puts(&root, &folder, b"not a folder");
    files.sweep();
    assert_eq!(left().len(), 4, "{:?}", left());
    // Read, and it is not in it.
    root.remove_file(&folder).expect("removed");
    root.create_dir(&folder).expect("a folder");
    files.sweep();
    assert_eq!(left(), Vec::<String>::new());
    // Nor does what is left of making it small outlive it, by itself or as its sound alone is deleted.
    puts(&root, &format!("{}.part", seminar::audio(DECK, "s2")), b"voice");
    files.sweep();
    assert_eq!(left(), Vec::<String>::new());
    puts_all();
    assert!(files.delete(DECK, "s1", true));
    assert_eq!(left(), [duel.as_str()]);
    // Its deck's whole folder gone is an answer as well.
    root.remove_file(&folder).ok();
    std::fs::remove_dir_all(root.file_path("ai/seminars").expect("inside")).expect("removed");
    files.sweep();
    assert_eq!(left(), Vec::<String>::new());
}

#[test]
fn the_seminar_recording_is_neither_deleted_nor_written_out_and_another_may_be() {
    let desk = Desk::new(voice().into());
    *desk.ear.lock().unwrap() = Ear::Ready;
    let mut w = records(&desk);
    spoken(&w, "old", 1);
    let id = format!("s{BEGAN}");
    with(&mut w, |s, app| s.delete(app, DECK, &id, false));
    assert!(raw(&w).is_some() && working(&w).is_some() && its(&w).recording());
    with(&mut w, Seminars::pause);
    writes_out(&mut w, &id, false);
    assert!(its(&w).listening().is_none() && raw(&w).is_some(), "its sound is still being written");
    with(&mut w, |s, app| s.delete(app, DECK, "old", false));
    until(&mut w, "the other gone", |w| !kept(&root(w)).keys().any(|path| path.contains("/old.")));
    with(&mut w, Seminars::stop);
    until(&mut w, "it kept", |w| one(&root(w), DECK).transcription.state == DONE);
}

#[test]
fn a_duel_it_played_opens_as_a_replay_that_is_not_kept() {
    let desk = Desk::new(None);
    let mut w = window(&desk);
    let cards = cards();
    with(&mut w, Seminars::start);
    let taught = fixture("asked.json")["taught"].as_array().unwrap().clone();
    let deal = taught.iter().find(|step| step["deal"].is_object()).unwrap();
    does(&mut w, &cards, deal);
    w.settled();
    does(&mut w, &cards, &json!({ "act": { "t": "phase", "phase": "MAIN1" }, "by": 0 }));
    w.settled();
    with(&mut w, Seminars::stop);
    let s = one(&root(&w), DECK);
    assert!(with(&mut w, |all, app| all.open_duel(app, &s, "duel-1")));
    w.settled();
    let duels = w.hands.app.held::<Duels>().unwrap();
    let replay = duels.replay.as_ref().expect("a replay");
    assert!(!replay.kept);
    assert_eq!(replay.record.name, "Seminar \u{b7} Lanterns");
    assert_eq!(w.hands.shell.page(), PageId::Duel);
    // One that came without its deck's name.
    let s = Seminar { deck_name: " ".into(), ..s };
    assert!(with(&mut w, |all, app| all.open_duel(app, &s, "duel-1")));
    let duels = w.hands.app.held::<Duels>().unwrap();
    assert_eq!(duels.replay.as_ref().expect("a replay").record.name, "Seminar \u{b7} a deck");
}

#[test]
fn a_sound_is_brought_to_16_khz_whole_and_once() {
    let dir = tempfile::tempdir().unwrap();
    let root = DataRoot::open_at(&dir.path().join("data")).unwrap();
    let kept = seminar::audio("convert-deck", "s42");
    assert_eq!(raw_of(&kept), "seminar-audio/convert-deck/s42.raw.wav");
    puts(&root, &raw_of(&kept), &sound(48_000, 1, 192_000, 0));
    // One a crash left half written is not added to.
    puts(&root, &format!("{kept}.part"), &[7; 1_000]);
    let files = Files::new(root.clone(), Desk::new(None));
    std::thread::scope(|all| (0..3).for_each(|_| drop(all.spawn(|| files.convert("convert-deck", "s42")))));
    assert_eq!(root.size(&kept).unwrap(), 44 + 2 * 64_000);
    assert!(!files.is_converting("convert-deck", "s42"));
    assert!(!has(&root, &raw_of(&kept)) && !has(&root, &format!("{kept}.part")));
    // Under 16 kHz it is not a sound this reads, and stays.
    puts(&root, "seminar-audio/convert-deck/no.raw.wav", b"nothing");
    assert!(to_16k(&root, "seminar-audio/convert-deck/no.raw.wav", "seminar-audio/convert-deck/no.wav").is_err());
    assert!(has(&root, "seminar-audio/convert-deck/no.raw.wav"));
}

/// The library has the deck again under its own id, as a restored backup or a sync leaves it.
fn deck_again(w: &mut Window) {
    let app = &mut w.hands.app;
    let deck = Deck { main: vec![cards()[1].id], ..Deck::default() };
    let (id, name) = (DECK.to_string(), "Lanterns".to_string());
    let entry = DeckEntry { id, name, deck, created_at: 1, updated_at: 1, notes: String::new() };
    decks::put(app.library.as_deref().unwrap(), &StoredDeck { entry, extended: None }).expect("kept");
    assert!(library::load(app, DECK));
    w.settled();
}

/// A deck deleted and brought back in the same run is taught as any other (B344).
#[test]
fn a_deck_that_came_back_is_taught_and_nothing_of_it_is_lost() {
    let desk = Desk::new(Some(voice()));
    let mut w = records(&desk);
    library::delete(&mut w.hands.app, DECK).expect("deleted");
    assert!(!its(&w).recording());
    deck_again(&mut w);
    desk.pass(1_000);
    with(&mut w, Seminars::start);
    until(&mut w, "the sound", |w| raw(w).is_some_and(|long| long > 44));
    // What was discarded with the deck is let go of by now, and takes nothing of this one with it.
    std::thread::sleep(Duration::from_millis(100));
    assert!(working(&w).is_some(), "a working copy at once");
    // A second at a time: a minute without a look is sleep.
    for _ in 0..61 {
        desk.pass(1_000);
        w.settled();
    }
    with(&mut w, Seminars::stop);
    until(&mut w, "the word", |w| w.said().iter().any(|said| said == "Seminar kept: 1:01"));
    let s = one(&root(&w), DECK);
    assert_eq!(s.duration_ms, 61_000);
    let left: Vec<String> = kept(&root(&w)).into_keys().filter(|path| a_sound(path)).collect();
    assert_eq!(left, [format!("seminar-audio/{DECK}/{}.wav", s.id)]);
    // One that a backup brought back is written out, and what it says is kept.
    let desk = Desk::new(None);
    let mut w = window(&desk);
    spoken(&w, "s7", 3);
    with(&mut w, |s, app| s.delete(app, DECK, "s7", false));
    library::delete(&mut w.hands.app, DECK).expect("deleted");
    deck_again(&mut w);
    spoken(&w, "s7", 3);
    *desk.ear.lock().unwrap() = Ear::Ready;
    writes_out(&mut w, "s7", false);
    quiet(&mut w);
    assert_eq!(one(&root(&w), DECK).transcription.state, DONE);
}

/// A sound deleted as it is made small stays deleted, with its deck, with its seminar or alone (B345).
#[test]
fn a_sound_deleted_as_it_is_made_small_is_not_put_back() {
    let samples: Vec<i16> = (0..40 * 48_000).map(|i| if i % 96 < 48 { 9_000 } else { -9_000 }).collect();
    let long = [wav::header(48_000, 1, samples.len() as i64 * 2).to_vec(), bytes(&samples)].concat();
    for with_it in ["its deck", "its seminar", "nothing"] {
        let desk = Desk::new(None);
        let mut w = window(&desk);
        with(&mut w, Seminars::start);
        until(&mut w, "no microphone", |w| its(w).trouble.is_some());
        let sound = format!("seminar-audio/{DECK}/s{BEGAN}.wav");
        puts(&root(&w), &raw_of(&sound), &long);
        with(&mut w, Seminars::stop);
        let (files, begun) = (root(&w), Instant::now());
        while !has(&files, &format!("{sound}.part")) {
            assert!(begun.elapsed() < Duration::from_mins(1), "never made small");
            std::thread::sleep(Duration::from_millis(1));
        }
        match with_it {
            "its deck" => library::delete(&mut w.hands.app, DECK).expect("deleted"),
            "its seminar" => with(&mut w, |s, app| s.delete(app, DECK, &format!("s{BEGAN}"), false)),
            _ => with(&mut w, |s, app| s.delete(app, DECK, &format!("s{BEGAN}"), true)),
        }
        until(&mut w, "the end", |w| !its(w).files().unwrap().is_converting(DECK, &format!("s{BEGAN}")));
        std::thread::sleep(Duration::from_millis(50));
        w.settled();
        let left: Vec<String> = kept(&root(&w)).into_keys().collect();
        let text = format!("ai/seminars/{DECK}/s{BEGAN}.json");
        assert_eq!(left, if with_it == "nothing" { vec![text] } else { Vec::new() }, "deleted with {with_it}");
        let told = w.said().iter().any(|said| said.starts_with("Seminar kept"));
        assert!(with_it == "nothing" || !told, "it is not kept, with {with_it}");
    }
}

/// Time goes by for the seminar, a second at a time, and its microphone listens meanwhile.
fn listens(w: &mut Window, computer: &Desk, seconds: i64) {
    for _ in 0..seconds {
        computer.pass(1_000);
        std::thread::sleep(Duration::from_millis(12));
        w.settled();
    }
}

const NOTHING: &str = "The microphone hears nothing";

/// Improvements 4 and 21: a microphone that is muted is said while there is still time to do something about it.
#[test]
fn a_microphone_that_hears_nothing_is_said_while_it_records() {
    let computer = Desk::new(Some(vec![6_000, -6_000, 6_000, -6_000]));
    computer.muted.store(true, Ordering::SeqCst);
    let mut w = window(&computer);
    with(&mut w, Seminars::start);
    until(&mut w, "it open", |_| computer.opened.load(Ordering::SeqCst) == 1);
    listens(&mut w, &computer, 15);
    assert!(!its(&w).hears_nothing(), "a moment's quiet is no trouble");
    listens(&mut w, &computer, 10);
    until(&mut w, "it said", |w| its(w).hears_nothing());
    assert!(w.mentions("is it muted, or the wrong one?") && w.says(NOTHING), "{:?}", w.said());
    // Unmuted, the bar says so no more.
    computer.muted.store(false, Ordering::SeqCst);
    until(&mut w, "it heard", |w| !its(w).hears_nothing());
    listens(&mut w, &computer, 30);
    assert!(!its(&w).hears_nothing());
    // Muted later on, the bar says it again; paused, there is nothing to hear.
    computer.muted.store(true, Ordering::SeqCst);
    listens(&mut w, &computer, 25);
    until(&mut w, "it said again", |w| its(w).hears_nothing());
    with(&mut w, Seminars::pause);
    w.settled();
    assert!(!its(&w).hears_nothing() && !w.says(NOTHING));
}
