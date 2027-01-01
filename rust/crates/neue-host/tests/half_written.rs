//! What is half written in a dialog, or in a guide, as a desk's window closes over it (B1794): it stands there when the same thing is opened
//! again, whichever way the app was closed, and a disk that will not take it is asked about before. What each dialog hands over is held by
//! `neue-pages/tests/drafts.rs`.

use neue_core::ai::report::book::guide_book;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::ai::crew::start;
use neue_pages::ai::{face::hold_still, hands};
use neue_pages::desk::{Button, Input};
use neue_pages::reader::page;
use neue_pages::reader::shelf::{self, Books};
use neue_profile::DataRoot;

const DECK: &str = "made-up-deck";
const SKILL: &str = "skills/tune-siding/SKILL.md";
const BOOK: &str = r#"{"title":"Guide","chapters":[{"id":"ch","title":"Timing","sections":[{"id":"s","title":"Window","blocks":[
    {"type":"text","id":"a","text":"I keep a copy."},{"type":"text","id":"b","text":"At 50% of hands."}]}]}]}"#;

fn open(root: &DataRoot) -> Host {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.set_window(1920, 1400, 1.0);
    host
}

fn settles(host: &mut Host) {
    for _ in 0..4 {
        host.invalidate();
        host.lay_out();
        host.dispatch(Input::Tick);
        host.tick();
    }
}

fn press(host: &mut Host, name: &str) {
    settles(host);
    let layout = host.lay_out().expect("a page");
    let at = layout.placed.press_at(name).unwrap_or_else(|| panic!("no {name}"));
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    host.dispatch(Input::Moved(x, y));
    host.dispatch(Input::Pressed(x, y, Button::Primary, false));
    host.dispatch(Input::Released(x, y, Button::Primary));
    settles(host);
}

fn says(host: &mut Host, words: &str) -> bool {
    settles(host);
    host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value.contains(words))
}

fn until(host: &mut Host, what: &str, is: impl Fn(&mut Host) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_mins(1);
    while !is(host) {
        assert!(std::time::Instant::now() < end, "never: {what}");
        settles(host);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

// ---- where something may be half written: each opened as a person opens it, and the field it is written in --------------------------------

type Place = (&'static str, fn(&mut Host), &'static str);

fn reads(host: &mut Host) {
    page::open(&mut host.app, Some(DECK));
    settles(host);
}

fn reviews(host: &mut Host) {
    reads(host);
    host.app.with(|books: &mut Books, _| books.asked = Some("reader:reviews".into()));
    press(host, "reviews:passage:b");
}

const PLACES: [Place; 5] = [
    (
        "the guide's editor",
        |host| {
            reviews(host);
            press(host, "reviews:edit");
        },
        "editor:field:text",
    ),
    ("a review's reason", reviews, "reviews:reason"),
    (
        "a note in the guide",
        |host| {
            reads(host);
            host.app.with(|books: &mut Books, _| books.jump = Some("a".into()));
            settles(host);
            // It is there to press while the pointer is on its passage.
            let marks = host.lay_out().expect("the guide").placed.whole("reader:marks:a").expect("the marks' room");
            host.dispatch(Input::Moved(marks[0] + 40.0, marks[1] + 6.0));
            // One that is half written stands open by itself.
            if host.lay_out().expect("the guide").placed.press_at("reader:note:a").is_some() {
                press(host, "reader:note:a");
            }
        },
        "reader:note-field:a",
    ),
    ("a crew's brief", |host| start::open(&mut host.app, None), "ai:start:brief"),
    (
        "Ai's memory",
        |host| {
            hands::open_brain(&mut host.app, SKILL);
            until(host, "it is read", |host| !says(host, "Reading\u{2026}"));
            press(host, "ai:memory:edit");
        },
        "ai:memory:text",
    ),
];

type Way = (&'static str, fn(&mut Host));

/// Every way out of a desk's window there is: its X or a Mac's Quit, an update's hand-over, and the system's end, which waits for nobody.
const WAYS: [Way; 3] = [
    ("the X", |host| {
        assert!(host.closes(), "nothing is asked where all of it is kept");
        host.keeps_first();
        host.closing();
    }),
    ("an update", |host| {
        assert!(host.keeps_the_deck());
        host.leaving();
        host.closing();
    }),
    ("the system's end", |host| {
        host.keeps_first();
        host.closing();
    }),
];

fn folder() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let host = open(&root);
    shelf::write(&host.app, &guide_book::path(DECK), BOOK).expect("a guide");
    shelf::write(&host.app, SKILL, "Look first.\n").expect("a skill");
    (dir, root)
}

#[test]
fn what_is_half_written_as_the_window_closes_stands_there_when_it_is_opened_again() {
    for (place, opens, field) in PLACES {
        for (way, leaves) in WAYS {
            let (_dir, root) = folder();
            let mut host = open(&root);
            opens(&mut host);
            press(&mut host, field);
            host.dispatch(Input::Typed("Lantern first"));
            assert!(says(&mut host, "Lantern first"), "{place}");
            leaves(&mut host);
            drop(host);
            let mut host = open(&root);
            assert!(!says(&mut host, "Lantern first"), "{place}: nothing opens by itself after {way}");
            opens(&mut host);
            assert!(says(&mut host, "Lantern first"), "{place}: lost by {way}");
        }
    }
}

/// A disk with no room takes no draft either: the person is asked before it is gone, by what it is, and is told once it is kept.
#[test]
fn what_is_half_written_is_asked_about_where_the_disk_takes_none_of_it() {
    let (_dir, root) = folder();
    let mut host = open(&root);
    let (_, opens, field) = PLACES[0];
    opens(&mut host);
    press(&mut host, field);
    host.dispatch(Input::Typed("Lantern first"));
    root.refuse_place("ai/run/drafts.json", true);
    assert!(!host.closes());
    assert!(says(&mut host, "What you were writing could not be saved"));
    press(&mut host, "unkept:keep");
    assert!(says(&mut host, "Lantern first"), "it is open still");
    root.refuse_place("ai/run/drafts.json", false);
    until(&mut host, "said to be saved", |host| says(host, "Everything is saved now."));
    assert!(host.closes());
    host.closing();
    let mut host = open(&root);
    opens(&mut host);
    assert!(says(&mut host, "Lantern first"));
}
