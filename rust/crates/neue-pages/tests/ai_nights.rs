//! Whether a night made Ai play better, as the app does it: begun while nobody is there, kept deal by deal, aside for whatever
//! else is at work, never the person's own games, and never against the person's no.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::ai::window;
use common::window::Window;
use neue_core::ai::evidence::ledger;
use neue_core::duel::matches::series::match_series::SeriesGame;
use neue_core::duel::matches::series::night_rest::Load;
use neue_core::duel::matches::series::nights::{self as form, Nights, Switch};
use neue_core::kotlinx;
use neue_core::model::deck::Deck;
use neue_core::stored::generated::WebLibrary;
use neue_pages::ai::hands;
use neue_pages::ai::nights::{self, NightRuns};
use neue_pages::builder::Form;
use neue_pages::prep::Prep;
use neue_pages::shell::Held;
use neue_pages::webs::Webs;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 7000), 1.0);
const MINE: &str = "deck-mine";
const HOUR: i64 = 3_600_000;

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("written");
}

fn read(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.read(path).ok().map(|bytes| String::from_utf8(bytes).expect("words"))
}

fn file() -> String {
    format!("ai/{}", form::path(MINE))
}

fn kept(w: &Window) -> Option<Nights> {
    read(w, &file()).map(|text| form::read(&text).expect("nights"))
}

fn until(w: &mut Window, what: &str, is: impl Fn(&Window) -> bool) {
    let since = Instant::now();
    while since.elapsed() < Duration::from_mins(1) {
        w.settled();
        if is(w) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never {what}: {:?}", kept(w).map(|n| n.running.map(|r| r.done())));
}

/// The playbook of mine, with a line for each of `cards` by its place in the deck, each proved on the deck as it is.
fn learns(w: &Window, cards: &[usize]) {
    let builder = &w.hands.app.builder;
    let print = ledger::fingerprint(&builder.deck, Some(&|c| builder.cards.by_id(c)));
    let line = |at: &usize| {
        let name = &builder.cards.by_id(builder.deck.main[*at]).expect("a card").name;
        format!(
            r#"{{"id":"p{at}","kind":"LINE","title":"Line {at}","needs":["{name}"],"steps":[{{"card":"{name}","action":"Normal Summon"}}],"check":{{"tool":"playbook_check","at":1,"deck":"{print}"}}}}"#
        )
    };
    let lines = cards.iter().map(line).collect::<Vec<_>>().join(",");
    put(w, "ai/playbooks/deck-mine.json", &format!(r#"{{"deckId":"{MINE}","entries":[{lines}]}}"#));
}

/// A computer at rest with two decks in a web, mine on the builder with a playbook of one line.
fn desk() -> Window {
    let (mut w, _) = window(DESK);
    let forty = |from: usize| (0..40).map(|i| from + i / 3).collect::<Vec<usize>>();
    w.keep(MINE, "Lantern Parade", &forty(0), None);
    w.keep("deck-theirs", "Harbour Bells", &forty(2), None);
    let text = r#"{"webs":[{"id":"w1","name":"Lake","entries":[{"deckId":"deck-mine","mine":true},{"deckId":"deck-theirs","share":4}]}]}"#;
    let library = kotlinx::constant::<WebLibrary>(text);
    neue_store::prefs::save_webs(w.hands.app.library.as_deref().expect("a library"), &library).expect("saved");
    w.hands.app.with(|webs: &mut Webs, app| *webs = Webs::make(app));
    let main = w.hands.app.with(|webs: &mut Webs, _| webs.deck(MINE).expect("kept").entry.deck.main.clone());
    w.hands.app.builder.deck_id = Some(MINE.into());
    w.hands.app.builder.deck = Deck { main, ..Deck::default() };
    w.hands.app.load = Some(Arc::new(|| Some(Load { others: 0.1, cores: 8 })));
    learns(&w, &[0]);
    w
}

fn at_work(w: &Window) -> bool {
    w.hands.app.held::<NightRuns>().is_some_and(NightRuns::busy)
}

/// A minute at `now` with nobody there, and all it began that ends by itself.
fn minute(w: &mut Window, now: i64) {
    nights::minute(&mut w.hands.app, true, false, now);
}

/// The first look done: what is known now is what the next night is held against.
fn looked(w: &mut Window) {
    minute(w, 0);
    until(w, "looked at", |w| !at_work(w) && kept(w).is_some());
}

/// Every deal of the run but the last as played, alike for both.
fn all_but_one(w: &Window) {
    let mut nights = kept(w).expect("a run");
    let game = |winner| SeriesGame { first: 0, winner: Some(winner), how: "lp".into(), turns: 4 };
    let run = nights.running.as_mut().expect("a run");
    let last = run.deals.len() - 1;
    for deal in &mut run.deals[..last] {
        deal.before = vec![game(1), game(1)];
        deal.after = vec![game(0), game(0)];
    }
    put(w, &file(), &form::write(&nights));
}

fn open(w: &mut Window) {
    hands::open_scores(&mut w.hands.app);
    until(w, "open", |w| w.has("ai:trust:open:0") && !w.mentions("Reading the"));
}

/// The first look plays nothing. Once a run proved another line, the night is played, and what it was cut short in goes on from the
/// deals it kept; its answer is said with its count and its range, and none of its games is the person's.
#[test]
fn a_night_goes_on_where_it_was_cut_and_is_said_in_the_morning() {
    let mut w = desk();
    looked(&mut w);
    let first = kept(&w).expect("kept");
    assert_eq!((first.base.as_ref().map(|b| b.lines.len()), &first.running), (Some(1), &None));
    open(&mut w);
    assert!(
        w.mentions("Nothing is weighed for this deck on this computer yet") && w.mentions("no model is asked"),
        "{:?}",
        w.said()
    );

    learns(&w, &[0, 6]);
    minute(&mut w, HOUR / 2);
    assert!(!at_work(&w), "a round no oftener than an hour");
    minute(&mut w, HOUR);
    until(&mut w, "one deal kept", |w| kept(w).is_some_and(|n| n.running.is_some_and(|r| r.done().0 > 0)));
    assert!(w.mentions("of 48 deals"), "{:?}", w.said());
    // Ai is at something: the night steps aside for it.
    nights::minute(&mut w.hands.app, true, true, HOUR);
    assert!(!at_work(&w));
    all_but_one(&w);
    let was = kept(&w).expect("kept");
    // Not while somebody uses the app; then at once, for its deck is still the next.
    nights::minute(&mut w.hands.app, false, false, HOUR + 60_000);
    assert!(!at_work(&w));
    minute(&mut w, HOUR + 120_000);
    until(&mut w, "judged", |w| !at_work(w) && kept(w).is_some_and(|n| n.last().is_some()));
    let now = kept(&w).expect("kept");
    let night = now.last().expect("a night");
    assert_eq!((now.declared, night.at), (1, was.running.expect("a run").at), "the same run");
    assert!(night.ahead >= 47, "{night:?}");
    assert_eq!(
        (night.came.as_slice(), now.base.as_ref().map(|b| b.lines.len())),
        (["Line 6".to_string()].as_slice(), Some(2))
    );
    until(&mut w, "said", |w| w.mentions("Better: over the same 48 deals"));
}

/// With somebody back at the app the section says nothing of a game being played, since none is, and the night goes on once they have
/// been gone for as long as at first. With Ai off it ends at once, which is said, and none is begun; what was played is kept, and goes on.
#[test]
fn a_night_makes_way_for_the_person_and_ends_with_ai() {
    let mut w = desk();
    looked(&mut w);
    open(&mut w);
    learns(&w, &[0, 6]);
    minute(&mut w, HOUR);
    until(&mut w, "playing", |w| w.mentions("of 48 deals"));
    nights::somebody(&w.hands.app);
    let said = std::cell::Cell::new(false);
    until(&mut w, "at rest", |w| {
        let plays = w.mentions("of 48 deals");
        assert_eq!(plays, w.mentions("It ends the game it is at"), "{:?}", w.said());
        said.set(said.get() || plays);
        !plays
    });
    assert!(said.get(), "a game takes a while, and what is still at work is said");
    assert!(at_work(&w) && w.mentions("While nobody uses the app"), "{:?}", w.said());
    let done = |w: &Window| kept(w).expect("kept").running.expect("a run").done().0;
    let was = done(&w);
    // A minute after, and nobody has gone for long enough.
    nights::minute(&mut w.hands.app, false, false, HOUR + 60_000);
    std::thread::sleep(Duration::from_millis(400));
    w.settled();
    assert!(at_work(&w) && done(&w) == was && !w.mentions("of 48 deals"));
    minute(&mut w, HOUR + 660_000);
    until(&mut w, "going on", |w| w.mentions("of 48 deals") && done(w) > was);
    assert!(!w.mentions("It ends the game it is at"));

    w.hands.app.update_settings(|s| s.ai.enabled = false);
    w.settled();
    assert!(!at_work(&w));
    assert_eq!(
        w.hands.app.notes.said().map(neue_pages::shell::Note::words),
        Some("Ai is off, which stopped a night\u{2019}s play.")
    );
    let was = done(&w);
    minute(&mut w, 3 * HOUR);
    assert!(!at_work(&w), "none is begun");
    w.hands.app.update_settings(|s| s.ai.enabled = true);
    w.settled();
    minute(&mut w, 3 * HOUR + 60_000);
    until(&mut w, "going on", |w| done(w) > was);
}

/// Everything in the data folder, but the nights' own files and what a library that is open keeps beside it.
fn everything(w: &Window) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walks(at: &Path, all: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for file in std::fs::read_dir(at).expect("listed").flatten().map(|file| file.path()) {
            if file.is_dir() {
                walks(&file, all);
            } else if !file.to_string_lossy().contains(".db") {
                all.insert(file.clone(), std::fs::read(&file).expect("read"));
            }
        }
    }
    let root = w.hands.app.folder.clone().expect("a folder");
    let ai = root.file_path("ai").expect("Ai's");
    let mut all = BTreeMap::new();
    walks(ai.parent().expect("the folder"), &mut all);
    all.retain(|file, _| !file.starts_with(ai.join("brain")));
    assert!(all.len() > 1, "there is a playbook at least");
    all
}

/// While nobody looks at it a night draws nothing, however many deals it tells of; and when it is over, nothing else the app keeps is
/// other than before: no record, no replay, no review, no game of an event's and nothing in the ledger they are counted by.
#[test]
fn a_night_draws_nothing_unseen_and_is_nobodys_games() {
    let mut w = desk();
    looked(&mut w);
    learns(&w, &[0, 6]);
    let games = |w: &mut Window| w.hands.app.with(|prep: &mut Prep, _| prep.doc().games.len());
    let (before, was) = (everything(&w), games(&mut w));
    minute(&mut w, HOUR);
    let since = Instant::now();
    while kept(&w).is_none_or(|n| n.running.is_none_or(|r| r.done().0 < 2)) {
        assert!(since.elapsed() < Duration::from_mins(1), "two deals");
        assert!(!hands::hear(&mut w.hands.app), "it is drawn for nobody");
        std::thread::sleep(Duration::from_millis(2));
    }
    nights::minute(&mut w.hands.app, true, true, HOUR);
    all_but_one(&w);
    minute(&mut w, HOUR + 60_000);
    while at_work(&w) {
        assert!(since.elapsed() < Duration::from_mins(1), "the last deal");
        assert!(!hands::hear(&mut w.hands.app), "nor as it ends");
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(kept(&w).is_some_and(|n| n.last().is_some()));
    let after = everything(&w);
    let other = |file: &&PathBuf| after.get(*file) != before.get(*file);
    let changed: Vec<_> = after.keys().chain(before.keys()).filter(other).collect();
    assert_eq!(changed, Vec::<&PathBuf>::new());
    assert_eq!(games(&mut w), was);
}

/// A no is kept, an unreadable one is still a no, and it outlives Ai's forgetting everything.
#[test]
fn nothing_is_played_against_the_persons_no() {
    let mut w = desk();
    open(&mut w);
    w.click("ai:nights:on");
    w.settled();
    let switch = format!("ai/{}", form::SWITCH);
    assert_eq!(read(&w, &switch).and_then(|t| Switch::read(Some(&t))), Some(Switch { on: false }));
    for text in [r#"{"on":false}"#, "not a switch"] {
        put(&w, &switch, text);
        minute(&mut w, 0);
        assert!(!at_work(&w), "{text}");
    }
    put(&w, &switch, r#"{"on":true}"#);
    // And where nothing says what the computer is at, nor in a friend's browser.
    let load = w.hands.app.load.take();
    minute(&mut w, 0);
    assert!(!at_work(&w));
    w.hands.app.load = load;
    minute(&mut w, 0);
    assert!(at_work(&w));
}

/// Forgetting everything ends the night and takes what it kept, but the person's word about this computer is no memory of Ai's.
#[test]
fn a_no_outlives_forgetting_everything() {
    let mut w = desk();
    looked(&mut w);
    let switch = format!("ai/{}", form::SWITCH);
    put(&w, &switch, &Switch { on: false }.write());
    hands::ask_to_forget(&mut w.hands.app);
    w.settled();
    w.click("ai:forget:everything");
    w.settled();
    assert_eq!(read(&w, &file()), None);
    assert_eq!(read(&w, &switch).and_then(|t| Switch::read(Some(&t))), Some(Switch { on: false }));
}

/// What is kept and does not read is left as it is.
#[test]
fn nights_that_do_not_read_are_never_written_over() {
    let mut w = desk();
    put(&w, &file(), "half a fi");
    minute(&mut w, 0);
    until(&mut w, "over", |w| !at_work(w));
    assert_eq!(read(&w, &file()).as_deref(), Some("half a fi"));
    open(&mut w);
    assert!(w.mentions("could not be read, so they are left as they are"), "{:?}", w.said());
}

/// Another version of the app may search otherwise: what is left of a run is not played by it, and the run is begun with anew.
#[test]
fn a_run_is_never_half_of_one_version_and_half_of_another() {
    let mut w = desk();
    looked(&mut w);
    learns(&w, &[0, 6]);
    minute(&mut w, HOUR);
    until(&mut w, "declared", |w| kept(w).is_some_and(|n| n.running.is_some()));
    nights::minute(&mut w.hands.app, true, true, HOUR);
    all_but_one(&w);
    w.hands.app.version = "9.9.9".into();
    minute(&mut w, HOUR + 60_000);
    until(&mut w, "begun anew", |w| kept(w).is_some_and(|n| n.declared == 2));
    assert!(kept(&w).and_then(|n| n.running).is_some_and(|r| r.search.contains(" 9.9.9 ") && r.done().0 < 47));
}

/// A deck deleted takes its nights with it, and the one being played writes nothing after.
#[test]
fn a_deleted_decks_night_ends_with_it() {
    let mut w = desk();
    looked(&mut w);
    learns(&w, &[0, 6]);
    minute(&mut w, HOUR);
    until(&mut w, "declared", |w| kept(w).is_some_and(|n| n.running.is_some()));
    neue_pages::library::delete(&mut w.hands.app, MINE).expect("deleted");
    assert!(!at_work(&w));
    std::thread::sleep(Duration::from_secs(2));
    w.settled();
    assert_eq!(read(&w, &file()), None);
}
