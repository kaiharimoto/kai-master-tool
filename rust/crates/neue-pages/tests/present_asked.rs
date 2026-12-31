//! Every dialog and menu of the editor opened, and everything in each pressed: what the press took away, what it brought,
//! and what of the talk it changed. A line a press in `present_asked.txt`, read against Kotlin's dialogs as it was written.
//! Linux only: the keys are said as a desk's. `NEUE_ASKED_WRITE=1` writes it again; a line that moved is to be read against Kotlin before it is kept.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::sweep::{changes, talk};
use common::window::Window;
use neue_core::ai::report::book::guide_book::{self, Chapter, GuideBook};
use neue_core::kotlinx::{Config, Typed};
use neue_core::model::card::Card;
use neue_core::present::present_model::Presentation;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::PresentPrefs;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::library;
use neue_pages::present::holder::{Presentations, Tab};
use neue_pages::shell::PageId;

const KEPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/present_asked.txt");
/// What the presses of the dialogs start with.
const ASKED: &[&str] = &[
    "present:asked:",
    "present:foot:",
    "presentnew:",
    "presentai:",
    "present:frame:",
    "present:ask:",
    "present:cards:done",
    "present:cards:clear",
];

fn present(window: &Window) -> &Presentations {
    window.hands.app.held::<Presentations>().expect("Present")
}

fn waited(window: &mut Window) {
    let until = Instant::now() + Duration::from_mins(1);
    loop {
        window.settled();
        let present = present(window);
        let at_it = ["Checking slides", "Checking sources", "The audience copy leaves out notes and the camera feed."];
        let checks = at_it.iter().any(|words| window.says(words));
        if present.loaded && present.job.is_none() && present.made.is_none() && !checks {
            return window.settled();
        }
        assert!(Instant::now() < until, "Present never ended what it was at");
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// One thing done to come to a dialog or a menu.
#[derive(Clone, Copy)]
enum Step {
    /// What is called this pressed.
    Press(&'static str),
    /// The same with the other button.
    Right(&'static str),
    /// The canvas pressed with the other button, over this place of the slide.
    Over(f32, f32),
    /// The row of the menu that says this.
    Row(&'static str),
    /// What the dialog reads as this pressed.
    Say(&'static str),
    /// The second resolution's own first choice.
    Second,
    /// The slide in view, with this picked on it.
    On(&'static str, &'static [&'static str]),
    /// The presentation let go of: the library.
    Library,
}
use Step::{Library, On, Over, Press, Right, Row, Say, Second};

const PROFILE: [Step; 2] = [Press("present:tool:2"), Row("Profile slide")];

struct State {
    called: &'static str,
    steps: &'static [Step],
}

macro_rules! states {
    ($($called:literal: [$($step:expr),*]),* $(,)?) => { &[$(State { called: $called, steps: &[$($step),*] }),*] };
}

const MODULE: Step = Press("present:tool:8");
const CHECK: Step = Press("present:tool:9");

const STATES: &[State] = states! {
    "new slide": [Press("present:tool:2")],
    "shapes": [Press("present:tool:4")],
    "insert": [Press("present:tool:7")],
    "modules": [MODULE],
    "style": [Press("present:tool:10")],
    "export": [Press("present:bar:export")],
    "ways": [Press("present:bar:ways")],
    "words": [Over(500.0, 280.0)],
    "two in a group": [On("one", &["first", "second"]), Over(200.0, 700.0)],
    "the slide's paper": [On("three", &[]), Over(700.0, 500.0)],
    "the camera": [On("two", &[]), Over(300.0, 200.0)],
    "a slide listed": [Right("present:row:two")],
    "a slide with a section": [Right("present:row:three")],
    "card choice": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Card choice")],
    "group": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Group")],
    "spread": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Deck spread")],
    "pair": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Opening pair")],
    "pair of three": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Opening pair"), Say("Add partner")],
    "sequence": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Play sequence")],
    "longer sequence": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Play sequence"), Say("Add step")],
    "side": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Side swap")],
    "side with one": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Side swap"), Say("Add a card"), Row("Made-up Heron")],
    "cannons": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Equation Cannons")],
    "a second cannons": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Equation Cannons"), Second],
    "totals": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Cannons totals")],
    "extra deck": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Extra Deck example")],
    "chapter": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Guide chapter")],
    "link": [PROFILE[0], PROFILE[1], Say("Card choice"), Row("Guide link")],
    "siding": [MODULE, Row("Siding profile")],
    "matchups": [MODULE, Row("Matchup report")],
    "performers": [MODULE, Row("Strong and weak performers")],
    "performer": [MODULE, Row("Strong and weak performers"), Say("Made-up Lantern")],
    "tournament": [MODULE, Row("Tournament report")],
    "shoutouts": [MODULE, Row("Shoutouts")],
    "a shoutout": [MODULE, Row("Shoutouts"), Say("Add someone to thank")],
    "odds": [MODULE, Row("Opening odds")],
    "ratios": [MODULE, Row("The deck by job")],
    "tech": [MODULE, Row("Tech choices"), Say("Made-up Lantern")],
    "combo": [MODULE, Row("A combo, step by step"), Say("Made-up Lantern"), Say("Made-up Heron")],
    "get the deck": [MODULE, Row("Get the deck")],
    "decklist": [MODULE, Row("Decklist")],
    "check": [CHECK],
    "outline": [CHECK, Say("Outline")],
    "guide": [CHECK, Say("Guide")],
    "library": [Library, Press("present:new")],
    "library, animated": [Library, Press("present:new"), Press("presentnew:structure"), Row("Animated deck")],
    "library, a tour": [Library, Press("present:new"), Press("presentnew:tour"), Press("presentnew:chapters")],
    "library, a camera": [Library, Press("present:new"), Press("presentnew:camera"), Press("presentnew:themes")],
};

/// Whatever reads `label` in the dialog.
fn reads(window: &Window, label: &str) -> String {
    let page = &window.hands.page;
    let read = page.readings().into_iter().filter(|r| r.value.trim_end_matches('\u{2026}') == label).map(|r| r.exact);
    let mut on = read.flat_map(|r| {
        page.presses().into_iter().filter(move |(press, b)| {
            let of = ASKED.iter().any(|start| press.name.starts_with(start));
            of && b[0] <= r[0] + 1.0 && b[1] <= r[1] + 1.0 && b[2] >= r[2] - 1.0 && b[3] >= r[3] - 1.0
        })
    });
    on.next().unwrap_or_else(|| panic!("nothing reads {label:?}: {:#?}", window.said())).0.name.clone()
}

/// The names of the rows of the menu open.
fn rows(window: &Window) -> Vec<(String, String)> {
    let Some(menu) = window.hands.app.menu.as_ref() else { return Vec::new() };
    let names = menu.rows.iter().map(|row| (format!("menu:{}:{}", menu.name, row.key), row.entry.separator_before));
    // One with room before it has a line before its words.
    let said = window.menu().into_iter();
    names.zip(said).map(|((name, apart), said)| (name, if apart { format!("_ {said}") } else { said })).collect()
}

fn come(window: &mut Window, steps: &[Step]) {
    for step in steps {
        match *step {
            Press(name) => window.click(name),
            Right(name) => window.right_click(name),
            Over(x, y) => {
                let on = window.hands.page.whole("present:canvas").expect("the canvas");
                let present = present(window);
                let (wide, high) = present.view;
                let scale = present.zoom.scale(wide, high);
                let at = (on[0] + present.zoom.origin_x(wide, high), on[1] + present.zoom.origin_y(wide, high));
                window.click_at((at.0 + x * scale, at.1 + y * scale), Button::Secondary);
            }
            Row(words) => {
                let all = rows(window);
                let row = all.iter().find(|(_, said)| said.trim_start_matches("_ ").split(" | ").next() == Some(words));
                let name = row.unwrap_or_else(|| panic!("no {words:?} in {all:?}")).0.clone();
                window.click(&name);
            }
            Say(label) => {
                let name = reads(window, label);
                window.click(&name);
            }
            Second => {
                let name = reads(window, "Show only the first");
                window.click(&name);
                let row = rows(window)[1].0.clone();
                window.click(&row);
            }
            On(slide, picked) => {
                window.hands.app.with(|present: &mut Presentations, _| {
                    present.turn_to(Some(slide));
                    present.selection = picked.iter().map(ToString::to_string).collect();
                });
                window.settled();
            }
            Library => {
                window.hands.app.with(|present: &mut Presentations, _| present.close());
                window.settled();
            }
        }
    }
}

struct Thing {
    name: String,
    words: String,
    why: Option<String>,
    field: bool,
}

/// What there is to press: the rows of the menu open, or what is in the dialog.
fn things(window: &Window) -> Vec<Thing> {
    if window.hands.app.menu.is_some() {
        let all = rows(window).into_iter();
        let off = |name: &str, words: &str| {
            words.trim_start_matches("_ ").starts_with('[').then(|| window.why_not(name).unwrap_or_default())
        };
        return all.map(|(name, words)| Thing { why: off(&name, &words), name, words, field: false }).collect();
    }
    let page = &window.hands.page;
    let readings = page.readings();
    let mut out: Vec<Thing> = Vec::new();
    for (press, b) in page.presses() {
        if !ASKED.iter().any(|start| press.name.starts_with(start)) || b[2] <= b[0] || b[3] <= b[1] {
            continue;
        }
        let inside =
            |r: &[f32; 4]| r[0] >= b[0] - 1.0 && r[1] >= b[1] - 1.0 && r[2] <= b[2] + 1.0 && r[3] <= b[3] + 1.0;
        let said = readings.iter().find(|r| inside(&r.exact)).map(|r| r.value.clone());
        let words = press.label.clone().or(said).unwrap_or_default().replace('\n', " / ");
        let why = press.off.then(|| press.reason.clone().unwrap_or_default());
        out.push(Thing { name: press.name.clone(), words, why, field: press.text });
    }
    // A gallery's cards are pressed alike: its first two stand for them.
    let mut cards = 0;
    out.retain(|thing| {
        cards += usize::from(thing.words.starts_with("Made-up "));
        !thing.words.starts_with("Made-up ") || cards <= 2
    });
    out
}

/// The words that are no longer said, and those that are now.
fn turned(before: &[String], after: &[String]) -> String {
    let mut left = after.to_vec();
    let gone: Vec<&String> = before
        .iter()
        .filter(|words| match left.iter().position(|own| own == *words) {
            Some(at) => {
                left.remove(at);
                false
            }
            None => true,
        })
        .collect();
    let each = |all: Vec<&String>| {
        let cut = all.len().saturating_sub(12);
        let mut said = all.iter().take(12).map(|words| words.replace('\n', " / ")).collect::<Vec<_>>().join(" | ");
        if cut > 0 {
            let _ = write!(said, " | and {cut} more");
        }
        said
    };
    match (gone.is_empty(), left.is_empty()) {
        (true, true) => String::new(),
        (true, false) => format!("+ {}", each(left.iter().collect())),
        (false, true) => format!("- {}", each(gone)),
        (false, false) => format!("- {} + {}", each(gone), each(left.iter().collect())),
    }
}

/// The dialog's own words: what stands behind it is read as well, and is the same.
fn put(window: &mut Window, p: &Arc<Presentation>, prefs: &PresentPrefs, state: &State) {
    for _ in 0..4 {
        window.key("escape");
    }
    (window.hands.app.menu, window.hands.app.asked) = (None, Vec::new());
    window.hands.app.update_settings(|s| s.present = prefs.clone());
    if present(window).playing.is_some() {
        window.key("escape");
    }
    window.hands.app.with(|present: &mut Presentations, _| {
        if !present.open().is_some_and(|open| Arc::ptr_eq(open, p)) {
            present.open_it(p);
        }
        present.turn_to(Some("one"));
        present.selection.clear();
        present.picked.clear();
        present.slides_window = false;
        (present.camera_picked, present.naming_section, present.writing, present.tab) = (false, None, None, Tab::Slide);
        present.zoom_by(None);
    });
    // Whatever was said of the last press is gone by now.
    for _ in 0..2 {
        window.hands.clock += 60_000;
        window.settled();
    }
    // What the last press changed is in its file: on a slow disk "Saving here\u{2026}" stood among the words of the next.
    let until = Instant::now() + Duration::from_mins(1);
    while present(window).saving() {
        assert!(Instant::now() < until, "{}: what was changed before never reached its file", state.called);
        std::thread::sleep(Duration::from_millis(2));
        window.settled();
    }
    assert!(!window.hands.app.dialog_open(), "{}: {:#?}", state.called, window.said());
    come(window, state.steps);
    waited(window);
}

fn beside(window: &Window) -> Vec<String> {
    let (present, app) = (present(window), &window.hands.app);
    let mut out = Vec::new();
    if present.slide().is_none_or(|slide| slide.id != "one") {
        out.push(format!("slide {}", present.slide_index() + 1));
    }
    if !present.selection.is_empty() {
        out.push(format!("{} picked", present.selection.len()));
    }
    if present.camera_picked {
        out.push("the camera picked".into());
    }
    if present.tab != Tab::Slide {
        out.push(format!("tab {:?}", present.tab));
    }
    for (is, words) in [
        (present.writing.is_some(), "writes"),
        (present.naming_section.is_some(), "names the section"),
        (present.playing.is_some(), "shows it"),
        (present.slides_window, "slides in a window"),
        (app.dialog_open(), "asks"),
    ] {
        if is {
            out.push(words.into());
        }
    }
    out.extend(app.asked.iter().map(|ask| {
        let said = format!("{ask:?}");
        format!("wants {}", said.split([' ', '(', '{']).next().unwrap_or_default())
    }));
    out
}

/// What [`brief`] cut short, whole, by its sum: said where a line is not as it is kept, or nobody could tell what moved.
static WHOLE: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());

/// Words too many to read, cut short, and what the whole of them comes to (FNV-1a), so that none of it moves unseen.
fn brief(words: &str) -> String {
    const LONG: usize = 260;
    if words.len() <= LONG {
        return words.to_string();
    }
    let sum =
        words.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, b| (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    let head: String = words.chars().take(LONG).collect();
    WHOLE.lock().expect("a list").insert(format!("{sum:016x}"), words.to_string());
    format!("{head}\u{2026} {{{sum:016x}}}")
}

/// What the dialog makes as it now stands: its last word pressed, when it can be.
fn made(window: &mut Window, p: &Presentation) -> String {
    let page = &window.hands.page;
    let foot = page.presses().into_iter().rfind(|(press, _)| press.name.starts_with("present:foot:"));
    let Some((name, off)) = foot.map(|(press, _)| (press.name.clone(), press.off)) else { return String::new() };
    if off {
        return format!("not yet: {}", window.why_not(&name).unwrap_or_default());
    }
    window.click(&name);
    waited(window);
    match changes(p, present(window).open().expect("one")) {
        words if words.is_empty() => String::new(),
        words => format!("makes {}", brief(&words)),
    }
}

/// The same of a new presentation, and which of its choices are kept.
fn made_new(window: &mut Window, p: &Presentation) -> String {
    if window.has("presentnew:make") {
        window.click("presentnew:make");
        waited(window);
    }
    let Some(open) = present(window).open().filter(|open| open.id != p.id).cloned() else { return String::new() };
    let kept = PresentPrefs { open: None, ..window.hands.app.settings().present.clone() };
    let titles: Vec<&str> = open.slides.iter().map(|slide| slide.title.as_str()).collect();
    let rest = brief(&format!("{kept:?} {titles:?} {:?}", open.webcam));
    format!("{:?}, {} slides, {} by {:?}; {rest}", open.name, titles.len(), open.theme, open.creator)
}

fn pressed(
    window: &mut Window,
    thing: &Thing,
    state: &State,
    (p, row): (&Presentation, usize),
) -> (String, Vec<String>) {
    let before = window.said();
    assert!(window.has(&thing.name), "{}: {:?} is gone from {before:#?}", state.called, thing.words);
    window.click(&thing.name);
    if thing.field {
        window.hands.dispatch(Input::Query("Made up"));
        window.key("enter");
    }
    let was_menu = thing.name.starts_with("menu:");
    let choices = if was_menu { Vec::new() } else { rows(window) };
    if let Some((name, _)) = choices.get(row) {
        let name = name.clone();
        window.click(&name);
    }
    waited(window);
    let mut came = beside(window);
    if window.has("presentai:cancel") && present(window).open().is_some_and(|open| open.id != p.id) {
        // Made to be filled in by Ai: what is asked next is `present_with_ai.rs`'s.
        came.push("asks how Ai is to build it".to_string());
        window.click("presentai:cancel");
        waited(window);
    }
    if window.hands.app.dialog_open() && !was_menu {
        came.push(brief(&turned(&before, &window.said())));
    } else if window.hands.app.dialog_open() {
        came.push(format!("+ {}", window.said().iter().rev().take(6).rev().cloned().collect::<Vec<_>>().join(" | ")));
    } else if let Some(open) = present(window).open() {
        let same = if state.steps.iter().any(|step| matches!(step, Library)) {
            String::new()
        } else {
            brief(&changes(p, open))
        };
        came.push(same);
    }
    if state.steps.iter().any(|step| matches!(step, Library)) {
        came.push(made_new(window, p));
    } else if !was_menu && window.hands.app.dialog_open() {
        came.push(made(window, p));
    }
    came.extend(window.hands.app.notes.said().map(|note| format!("says {:?}", note.words())));
    came.retain(|words| !words.is_empty());
    (came.join("; "), choices.into_iter().map(|(_, words)| words).collect())
}

fn swept(window: &mut Window, (p, prefs): (&Arc<Presentation>, &PresentPrefs), state: &State) -> String {
    put(window, p, prefs, state);
    let mut said = format!("== {}\n", state.called);
    for thing in things(window) {
        let words = &thing.words;
        if let Some(why) = &thing.why {
            let _ = writeln!(said, "{words}: not now. {why}");
            continue;
        }
        let (came, choices) = pressed(window, &thing, state, (p, 0));
        put(window, p, prefs, state);
        let Some(first) = choices.first() else {
            let _ = writeln!(said, "{words}: {came}");
            continue;
        };
        let _ = writeln!(said, "{words} \u{203a} {first}: {came}");
        for (i, row) in choices.iter().enumerate().skip(1).take(3) {
            let (came, _) = pressed(window, &thing, state, (p, i));
            let _ = writeln!(said, "{words} \u{203a} {row}: {came}");
            put(window, p, prefs, state);
        }
    }
    said
}

fn begun() -> (Window, Arc<Presentation>) {
    // Places in Settings as Kotlin says them (B950).
    neue_pages::places::as_the_studio(true);
    let mut window = Window::over(Form::Desk, (1920, 3000), 1.0, PageId::Present);
    neue_pages::present::takes::recorded_with(&mut window.hands.app, Arc::new(common::present::NoDevices));
    // An Extra Deck that pays: three of Rank 4, and a Fusion of Level 4 beside those there are.
    let mut cards: Vec<Card> = window.hands.app.builder.cards.cards().to_vec();
    for card in &mut cards {
        if card.type_name == "XYZ Monster" || card.name == "Made-up Ivory" {
            card.level = Some(4);
        }
    }
    window.hands.app.builder.cards = CardIndex::build(cards).into();
    library::save_builder(&mut window.hands.app).expect("the deck is saved");
    let id = window.hands.app.builder.deck_id.clone().expect("a deck");
    let chapter = |id: &str, title: &str, says: &str| Chapter { summary: says.into(), ..Chapter::new(id, title) };
    let book = GuideBook {
        chapters: vec![chapter("c1", "Ebb", "Slow water."), chapter("c2", "Flood", "Quick water.")],
        ..GuideBook::new("The tide")
    };
    let root = window.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/guides").expect("made");
    let text = neue_core::json::write(&book.write(&Config::DEFAULT).expect("a tree")).expect("its text");
    root.write(&format!("ai/{}", guide_book::path(&id)), text.as_bytes()).expect("a guide");
    waited(&mut window);
    window.click("present:new");
    window.click("presentnew:make");
    waited(&mut window);
    window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |p, _| {
            let was = p.deck.clone();
            let mut p = talk(p);
            // The deck is one of the library's, and its guide is read.
            if let (Some(deck), Some(was)) = (&mut p.deck, was) {
                deck.deck_id = was.deck_id;
            }
            p
        });
        present.seal();
    });
    waited(&mut window);
    let p = Arc::clone(present(&window).open().expect("one open"));
    (window, p)
}

#[test]
fn every_dialog_and_menu_does_what_kotlins_does() {
    let (next, all) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                let (mut window, p) = begun();
                let prefs = window.hands.app.settings().present.clone();
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(state) = STATES.get(i) else { return };
                    let said = swept(&mut window, (&p, &prefs), state);
                    all.lock().expect("a list").insert(i, said);
                }
            });
        }
    });
    let said: String = all.into_inner().expect("a list").into_values().collect();
    if std::env::var("NEUE_ASKED_WRITE").is_ok() {
        std::fs::write(KEPT, &said).expect("written");
    }
    let kept = std::fs::read_to_string(KEPT).expect("what was read");
    let moved = kept.lines().zip(said.lines()).find(|(kept, said)| kept != said);
    let whole = WHOLE.lock().expect("a list");
    let cut: Vec<&String> = moved
        .iter()
        .flat_map(|(_, said)| whole.iter().filter(|(sum, _)| said.contains(*sum)))
        .map(|(_, all)| all)
        .collect();
    assert_eq!(moved, None, "kept, and pressed now; whole, what was pressed now: {cut:#?}");
    assert_eq!(kept.lines().count(), said.lines().count());
}
