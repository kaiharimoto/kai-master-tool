//! Whether the search plays better reading the playbook, as a person asks it: why there is nothing to play, the plan and its
//! time before anything is played, Stop, and the switch that lets the table's search read the lines, only beside a pass on the
//! deck as it is.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use common::ai::window;
use common::place::{meets, synced};
use common::window::Window;
use neue_core::ai::evidence::ledger;
use neue_core::duel::matches::series::playbook_series_record::{self as record, PlaybookSeriesRecord};
use neue_core::kotlinx;
use neue_core::model::deck::Deck;
use neue_core::stored::generated::WebLibrary;
use neue_pages::ai::hands;
use neue_pages::ai::playbook_series::{self as series, PlaybookSeries};
use neue_pages::builder::Form;
use neue_pages::shell::Held;
use neue_pages::sync;
use neue_pages::webs::Webs;
use neue_store::decks;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 6000), 1.0);
const MINE: &str = "deck-mine";

fn put(w: &Window, path: &str, text: &str) {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
    root.write(path, text.as_bytes()).expect("written");
}

fn read(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.clone().expect("a folder");
    root.read(path).ok().map(|bytes| String::from_utf8(bytes).expect("words"))
}

fn until(w: &mut Window, what: &str, is: impl Fn(&Window) -> bool) {
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(20) {
        w.settled();
        if is(w) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("never {what}: {:?}", w.said());
}

/// So much later on the window's clock, what its threads found meanwhile heard.
fn later(w: &mut Window, milliseconds: i64) {
    for _ in 0..50 {
        w.settled();
        std::thread::sleep(Duration::from_millis(5));
    }
    w.hands.clock += milliseconds;
    w.settled();
}

fn press(w: &mut Window, name: &str) {
    w.click(name);
    w.settled();
}

fn running(w: &Window) -> bool {
    w.hands.app.held::<PlaybookSeries>().is_some_and(PlaybookSeries::running)
}

/// Two decks of forty, mine on the builder; in a web together where `web`, and mine with a playbook of one line, checked where
/// `checked`.
fn desk(web: bool, checked: bool) -> Window {
    let (mut w, _) = window(DESK);
    let forty = |from: usize| (0..40).map(|i| from + i / 3).collect::<Vec<usize>>();
    w.keep(MINE, "Lantern Parade", &forty(0), None);
    w.keep("deck-theirs", "Harbour Bells", &forty(2), None);
    // Another of the person's own in the web is no part of the field.
    w.keep("deck-other", "Paper Kites", &forty(4), None);
    if web {
        let text = r#"{"webs":[{"id":"w1","name":"Lake","entries":[{"deckId":"deck-mine","mine":true},{"deckId":"deck-other","mine":true},{"deckId":"deck-theirs","share":4}]}]}"#;
        let library = kotlinx::constant::<WebLibrary>(text);
        neue_store::prefs::save_webs(w.hands.app.library.as_deref().expect("a library"), &library).expect("saved");
        w.hands.app.with(|webs: &mut Webs, app| *webs = Webs::make(app));
    }
    let main = w.hands.app.with(|webs: &mut Webs, _| webs.deck(MINE).expect("kept").entry.deck.main.clone());
    let name = w.hands.app.builder.cards.by_id(main[0]).expect("a card").name.clone();
    w.hands.app.builder.deck_id = Some(MINE.into());
    w.hands.app.builder.deck = Deck { main, ..Deck::default() };
    // A check is of the deck as it was run: on another version it is none.
    let check = format!(r#","check":{{"tool":"playbook_check","at":1,"deck":"{}"}}"#, print(&w));
    let check = if checked { check } else { String::new() };
    let line = format!(
        r#"{{"id":"p1","kind":"LINE","title":"One line","needs":["{name}"],"steps":[{{"card":"{name}","action":"Normal Summon"}}]{check}}}"#
    );
    put(&w, "ai/playbooks/deck-mine.json", &format!(r#"{{"deckId":"{MINE}","entries":[{line}]}}"#));
    w
}

fn open(w: &mut Window) {
    hands::open_scores(&mut w.hands.app);
    until(w, "open", |w| w.has("ai:trust:open:0") && !w.mentions("Reading the"));
}

fn print(w: &Window) -> String {
    let builder = &w.hands.app.builder;
    ledger::fingerprint(&builder.deck, Some(&|c| builder.cards.by_id(c)))
}

fn judged(w: &Window, pass: bool, print: &str, in_use: bool) {
    let was = PlaybookSeriesRecord { in_use, ..record::after(None, MINE, print, pass, "ahead on 9 deals", 5) };
    put(w, &format!("ai/{}", record::path(MINE)), &record::write(&was));
}

fn kept(w: &Window) -> PlaybookSeriesRecord {
    record::read(read(w, &format!("ai/{}", record::path(MINE))).as_deref()).expect("a record")
}

#[test]
fn what_there_is_nothing_to_play_says_why() {
    let (mut w, _) = window(DESK);
    open(&mut w);
    assert!(w.says("Does the search play better reading the playbook") && w.says("Open a saved deck in the builder."));
    assert!(!w.has("ai:series:prepare"));
    for (web, checked, why) in [
        (false, true, "The deck is in no web with other decks: the series plays against the web's field."),
        (true, false, "No line of this deck's playbook is checked yet: there is nothing to order the search by."),
    ] {
        let mut w = desk(web, checked);
        open(&mut w);
        press(&mut w, "ai:series:prepare");
        until(&mut w, "answered", |w| w.says(why));
        assert!(w.has("ai:series:prepare") && !w.has("ai:series:start"));
    }
}

#[test]
fn its_plan_and_its_time_are_said_before_anything_is_played_and_stop_makes_no_verdict() {
    let mut w = desk(true, true);
    open(&mut w);
    press(&mut w, "ai:series:prepare");
    until(&mut w, "planned", |w| w.has("ai:series:start"));
    assert!(w.mentions("24 seeds from both openers (48 deals, each a best of three), against Harbour Bells \u{d7}24"));
    assert!(!w.mentions("Paper Kites"), "{:?}", w.said());
    assert!(
        w.mentions("the same search reading the deck's 1 checked lines") && w.mentions("attempt 1 on this version")
    );
    assert!(
        w.mentions("About 28 minutes on this desk (48 deals by both arms, about 2.5 games a match"),
        "{:?}",
        w.said()
    );
    assert!(!running(&w));
    press(&mut w, "ai:series:start");
    assert!(running(&w) && w.says("Playing") && w.mentions(" of 48 deals"), "{:?}", w.said());
    press(&mut w, "ai:series:stop");
    until(&mut w, "over", |w| !running(w));
    assert!(w.mentions("Stopped before every deal was played: no verdict"), "{:?}", w.said());
    assert!(read(&w, &format!("ai/{}", record::path(MINE))).is_none(), "nothing is kept of part of a run");
    assert!(w.has("ai:series:prepare") && !w.has("ai:series:start"), "a plan is played once");
    // Another deck on the builder has none of this one's.
    press(&mut w, "ai:trust:close");
    w.hands.app.builder.deck_id = Some("deck-theirs".into());
    open(&mut w);
    assert!(w.has("ai:series:prepare") && !w.mentions("Stopped before every deal"), "{:?}", w.said());
}

/// Another device deletes the deck, and a sync brings that here: the series goes no further, as it does for the person's own
/// press (B342, B350).
#[test]
fn a_deck_another_device_deletes_ends_its_series_too() {
    let place = tempfile::tempdir().expect("a folder");
    let mut w = desk(true, true);
    meets(&mut w.hands.app, "Desk", place.path());
    let mut other = Window::bare(Form::Desk, (1280, 800), 1.0);
    let theirs = &mut other.hands.app;
    meets(theirs, "Phone", place.path());
    open(&mut w);
    press(&mut w, "ai:series:prepare");
    until(&mut w, "planned", |w| w.has("ai:series:start"));
    press(&mut w, "ai:series:start");
    assert!(running(&w));
    decks::delete(theirs.library.as_ref().expect("a library"), MINE).expect("deleted");
    sync::sync_now(theirs);
    synced(theirs);
    let app = &mut w.hands.app;
    sync::sync_now(app);
    synced(app);
    assert_eq!(decks::by_id(app.library.as_deref().expect("a library"), MINE).expect("read"), None);
    until(&mut w, "over", |w| !running(w));
    assert!(read(&w, &format!("ai/{}", record::path(MINE))).is_none(), "nothing is kept of a deck nobody can open");
}

/// A plan's words and its bar are of what it was made from: another attempt since, or another playbook, and it is not played.
#[test]
fn a_plan_is_not_played_once_what_it_was_made_from_has_changed() {
    let mut w = desk(true, true);
    open(&mut w);
    for changes in [0, 1] {
        press(&mut w, "ai:series:prepare");
        until(&mut w, "planned", |w| w.has("ai:series:start"));
        if changes == 0 {
            judged(&w, false, &print(&w), false);
        } else {
            assert!(w.mentions("attempt 2 on this version"), "{:?}", w.said());
            put(&w, "ai/playbooks/deck-mine.json", &format!(r#"{{"deckId":"{MINE}","entries":[]}}"#));
        }
        press(&mut w, "ai:series:start");
        until(&mut w, "refused", |w| !running(w));
        let why = if changes == 0 { "changed since this was prepared" } else { "No line of this deck's playbook" };
        assert!(w.mentions(why) && w.has("ai:series:prepare") && !w.has("ai:series:start"), "{:?}", w.said());
        assert_eq!(kept(&w).words, "ahead on 9 deals", "nothing was judged");
    }
}

#[test]
fn the_table_reads_the_lines_only_beside_a_pass_and_when_the_person_says_so() {
    let mut w = desk(true, true);
    judged(&w, true, &print(&w), false);
    open(&mut w);
    assert!(w.mentions("It passed on this version of the deck.") && w.has("ai:series:use"), "{:?}", w.said());
    press(&mut w, "ai:series:use");
    assert!(kept(&w).in_use);
    press(&mut w, "ai:series:use");
    assert!(!kept(&w).in_use);
    press(&mut w, "ai:series:use");
    press(&mut w, "ai:trust:close");
    // The deck changes: the switch is off, and that is said.
    w.hands.app.builder.deck.main.pop();
    open(&mut w);
    assert!(!w.has("ai:series:use") && !kept(&w).in_use, "{:?}", w.said());
    assert!(kept(&w).pass, "the verdict stands for the version it was made on");
    // One that did not pass offers nothing.
    press(&mut w, "ai:trust:close");
    judged(&w, false, &print(&w), false);
    open(&mut w);
    assert!(!w.has("ai:series:use") && w.says("The last run did not pass: nothing to use."), "{:?}", w.said());
}

/// B1755: a pass won under earlier rules turns its switch off by itself. That is said once, as the app opens, with the deck's name;
/// after any other note and never in its place.
#[test]
fn a_switch_that_goes_off_by_the_rules_is_said_once_and_in_nobody_s_place() {
    let mut w = desk(true, true);
    judged(&w, true, &print(&w), true);
    let earlier = PlaybookSeriesRecord { pairing: 2, ..kept(&w) };
    put(&w, &format!("ai/{}", record::path(MINE)), &record::write(&earlier));
    w.hands.app.note("The deck could not be saved");
    series::opened(&mut w.hands.app);
    later(&mut w, 3_000);
    assert!(w.says("The deck could not be saved") && kept(&w).in_use, "{:?}", w.said());
    later(&mut w, 6_000);
    until(&mut w, "said", |w| {
        w.mentions(
            "\u{201c}Use it at the table\u{201d} is off for \u{201c}Lantern Parade\u{201d}. How a game is judged was mended, so its run \
             has to be made again.",
        )
    });
    assert!(!kept(&w).in_use && kept(&w).pass && w.says("Test scores"), "{:?}", w.said());
    // Not at the next start.
    later(&mut w, 30_000);
    series::opened(&mut w.hands.app);
    later(&mut w, 3_000);
    assert!(!w.mentions("Use it at the table"), "{:?}", w.said());
}

#[test]
fn a_record_that_cannot_be_read_is_left_and_nothing_is_played_over_it() {
    let mut w = desk(true, true);
    let path = format!("ai/{}", record::path(MINE));
    put(&w, &path, "a newer record");
    open(&mut w);
    press(&mut w, "ai:series:prepare");
    until(&mut w, "answered", |w| {
        w.has("ai:series:prepare") && w.mentions("could not be read, so it is left as it is")
    });
    assert_eq!(read(&w, &path).as_deref(), Some("a newer record"));
}

/// Heavy Swarm's run of `seeds`: why it did not begin, and what it is told.
fn declares(w: &mut Window, seeds: Vec<i64>) -> (Option<String>, Receiver<bool>) {
    let (to, told) = channel();
    let hears = Box::new(move |over: Option<_>| to.send(over.is_some()).expect("told"));
    (series::declared(&mut w.hands.app, MINE, seeds, hears), told)
}

fn told(from: &Receiver<bool>) -> bool {
    let first = from.recv_timeout(Duration::from_mins(1)).expect("told");
    assert!(from.recv_timeout(Duration::from_secs(1)).is_err(), "and told once");
    first
}

#[test]
fn heavy_swarm_plays_only_the_deals_it_declared_and_ends_with_its_switch() {
    let mut w = desk(true, true);
    let seeds = series::to_plan(&mut w.hands.app, MINE).expect("taken").seeds().expect("a plan");
    assert_eq!(seeds.len(), 48);
    assert_eq!(
        series::to_plan(&mut w.hands.app, MINE).expect("taken").seeds().as_ref(),
        Some(&seeds),
        "the same again"
    );
    assert_eq!(series::print_of(&w.hands.app, MINE), Some(print(&w)));
    assert!(series::to_plan(&mut w.hands.app, "nobody's").is_none() && !series::plays(&w.hands.app));
    // Other deals than there are now are not played, and nothing is kept of them.
    for other in [seeds[1..].to_vec(), seeds.iter().map(|seed| seed + 1).collect()] {
        let (why, from) = declares(&mut w, other);
        assert_eq!(why, None);
        assert!(!told(&from));
        until(&mut w, "over", |w| !running(w));
    }
    let (why, from) = declares(&mut w, seeds.clone());
    assert!(why.is_none() && running(&w));
    // One at a time, whoever asks.
    let (busy, never) = declares(&mut w, seeds.clone());
    assert_eq!(busy.as_deref(), Some("a series is already playing on this desk"));
    assert!(!told(&never));
    open(&mut w);
    assert!(w.mentions(" of 48 deals") && w.has("ai:series:stop"), "{:?}", w.said());
    series::stop_declared(&mut w.hands.app);
    assert!(!told(&from));
    until(&mut w, "over", |w| !running(w));
    assert!(read(&w, &format!("ai/{}", record::path(MINE))).is_none());
    // The person's own is none of the swarm's to stop.
    press(&mut w, "ai:series:prepare");
    until(&mut w, "planned", |w| w.has("ai:series:start"));
    press(&mut w, "ai:series:start");
    series::stop_declared(&mut w.hands.app);
    std::thread::sleep(Duration::from_millis(300));
    w.settled();
    assert!(running(&w));
    press(&mut w, "ai:series:stop");
    until(&mut w, "over", |w| !running(w));
}
