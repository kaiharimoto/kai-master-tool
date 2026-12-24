//! The duel's table and the pages round it by what a screen reader is told alone: every card says what it is and where it lies
//! and can be pressed, the hands are read in their order, the arrows' place is told, and a dialog takes the reader in and gives
//! them back (`docs/usability/by-ear.md`).
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

mod common;

use common::table::Table;
use common::window::Window;
use neue_kit::reader::{Does, Said, What};
use neue_pages::builder::Form;
use neue_pages::desk::{Ask, Input};
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;

const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

/// Everything told, in order.
fn told(w: &Window) -> Vec<Said> {
    w.hands.page.said().all().into_iter().cloned().collect()
}

fn names(w: &Window, what: What) -> Vec<String> {
    told(w).into_iter().filter(|said| said.what == what).map(|said| said.name).collect()
}

fn thing(w: &Window, name: &str) -> Said {
    let all = told(w);
    let found = all.iter().find(|said| said.name.starts_with(name) && said.does != Does::Nothing);
    found.cloned().unwrap_or_else(|| panic!("nothing to press called {name:?}: {:?}", names(w, What::Item)))
}

fn ask(w: &mut Window, name: &str, ask: Ask) {
    let said = thing(w, name);
    w.hands.clock += 1_000;
    assert!(w.hands.dispatch(Input::Asked(&said.does, ask)).handled, "{name}");
    w.hands.lay_out();
    w.settled();
}

fn key(w: &mut Window, name: &str) {
    w.hands.clock += 500;
    w.hands.dispatch(Input::Key(name, false, false, false));
    w.hands.lay_out();
    w.settled();
}

/// The name of what the reader is told the keys are on.
fn on(w: &Window) -> Option<String> {
    let name = w.hands.shell.reads_on(&w.hands.app, &w.hands.page)?;
    let is = |does: &Does| matches!(does, Does::Press(own) | Does::Hands(own) if *own == name);
    told(w).into_iter().find(|said| is(&said.does)).map(|said| said.name)
}

/// The cards of the hand as they are told, in the order they are.
fn hand(w: &Window, whose: &str) -> Vec<String> {
    let mark = format!(", in {whose}hand, ");
    names(w, What::Item).into_iter().filter(|name| name.contains(&mark)).collect()
}

#[test]
fn a_hand_is_told_in_its_order_and_played_by_ear() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), PHONE] {
        let mut t = Table::bare(form, size, density);
        ask(&mut t.window, "Test hand", Ask::Press);
        t.still();
        t.pass(50);
        let cards = t.hand(0);
        let n = cards.len();
        let want: Vec<String> =
            cards.iter().enumerate().map(|(i, uid)| format!("{}, in hand, {} of {n}", t.name(*uid), i + 1)).collect();
        assert_eq!(hand(&t.window, ""), want);
        // Pressed, its verbs come right after it, and each is called by its words and not by its key.
        ask(&mut t.window, &want[1], Ask::Press);
        assert_eq!(t.duel().inspected, Some(cards[1]));
        let all = told(&t.window);
        let at = all.iter().position(|said| said.name == want[1]).expect("the card");
        let verbs: Vec<&Said> = all[at + 1..].iter().filter(|said| matches!(said.does, Does::Press(_))).collect();
        assert!(verbs.iter().take(3).any(|said| said.name == "Set"), "{form:?}: {:?}", &all[at..at + 6]);
        ask(&mut t.window, "Set", Ask::Press);
        t.still();
        t.pass(50);
        assert_eq!(hand(&t.window, "").len(), n - 1);
        let set = thing(&t.window, &format!("{}, Set, ", t.name(cards[1])));
        assert!(set.name.contains("Zone "), "{}", set.name);
    }
}

#[test]
fn the_piles_say_what_they_are_and_what_is_in_them() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    ask(&mut t.window, "Test hand", Ask::Press);
    t.still();
    t.pass(50);
    let left = |t: &Table| t.duel().state().expect("a table").seat(0).expect("a seat").deck.len();
    let before = left(&t);
    let deck = thing(&t.window, &format!("Deck, {before}"));
    assert_eq!(deck.also.as_deref(), Some("Draw"));
    assert_eq!(thing(&t.window, "GY, empty").what, What::Item);
    ask(&mut t.window, "Deck, ", Ask::Other);
    t.still();
    t.pass(50);
    assert_eq!(left(&t), before - 1);
    ask(&mut t.window, "Deck, ", Ask::Press);
    assert!(t.duel().strip.is_some());
    assert!(names(&t.window, What::Item).iter().any(|name| name.contains(&format!("in Deck, 1 of {}", before - 1))));
}

#[test]
fn what_one_seat_cannot_see_is_hidden_from_its_ears_too() {
    let mut t = Table::desk();
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.window.settled();
    t.still();
    t.pass(50);
    let me = t.duel().bottom;
    let theirs = t.hand(1 - me);
    let seen = t.duel().viewers(&t.window.hands.app);
    let heard = hand(&t.window, "their ");
    assert_eq!(heard.len(), theirs.len());
    if seen.contains(&(1 - me)) {
        return;
    }
    assert!(heard.iter().all(|name| name.starts_with("A hidden card, ")), "{heard:?}");
}

#[test]
fn the_arrows_on_the_table_are_told() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    ask(&mut t.window, "Test hand", Ask::Press);
    t.still();
    t.pass(50);
    assert_eq!(on(&t.window), None, "what was pressed is gone with the empty table");
    key(&mut t.window, "down");
    let first = on(&t.window).expect("a place");
    assert!(first.contains(", in hand, "), "{first}");
    key(&mut t.window, "right");
    let second = on(&t.window).expect("a place");
    assert!(second != first && second.contains(", in hand, "), "{second}");
    key(&mut t.window, "up");
    let zone = on(&t.window).expect("a place");
    assert!(zone.ends_with(", empty"), "{zone}");
    key(&mut t.window, "down");
    key(&mut t.window, "enter");
    let verb = on(&t.window).expect("a verb");
    assert!(!verb.contains(", in hand, "), "{verb}");
}

#[test]
fn a_dialog_takes_the_reader_in_and_gives_them_back() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Format);
    let first = w.ids()[0].clone();
    w.hands.app.with(|webs: &mut neue_pages::webs::Webs, app| webs.side(app, &first, None));
    w.settled();
    ask(&mut w, "New opponent", Ask::Press);
    assert!(w.hands.app.dialog_open());
    assert_eq!(on(&w), None, "and so the dialog itself");
    key(&mut w, "tab");
    assert!(on(&w).is_some_and(|name| name != "New opponent"));
    key(&mut w, "tab");
    key(&mut w, "escape");
    while w.hands.app.dialog_open() {
        key(&mut w, "escape");
    }
    assert_eq!(on(&w).as_deref(), Some("New opponent"));
}

#[test]
fn prep_s_fields_are_called_by_what_stands_over_them() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    common::demo::prep(&mut w.hands.app);
    w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Plan);
    w.go(PageId::Prep);
    w.settled();
    let fields = names(&w, What::Field);
    for name in ["Event", "Date", "Players", "Decklist due", "Check-in", "Match win against the rest, percent"] {
        assert!(fields.iter().any(|own| own == name), "{name}: {fields:?}");
    }
    let heads = names(&w, What::Heading);
    assert!(heads.len() >= 4, "{heads:?}");
    // Each way out of the log says which game it takes out.
    w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Practice);
    w.settled();
    let mut out: Vec<String> = names(&w, What::Button).into_iter().filter(|name| name.starts_with("Remove")).collect();
    assert!(out.len() > 3 && out.iter().all(|name| name.len() > "Remove ".len()), "{out:?}");
    let all = out.len();
    out.sort();
    out.dedup();
    assert!(out.len() * 2 > all, "{out:?}");
    // And each switch of the day is in a group called by what it is of.
    w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Day);
    w.settled();
    let page = w.hands.page.said();
    let all = page.all();
    let groups: Vec<_> =
        all.iter().filter(|s| s.what == What::List && s.inside.iter().any(|i| i.name == "On")).collect();
    assert!(groups.len() > 3 && groups.iter().all(|s| !s.name.is_empty() && s.inside.len() == 2), "{groups:?}");
}

#[test]
fn a_phone_says_which_page_is_on_show() {
    let (form, size, density) = PHONE;
    let w = Window::over(form, size, density, PageId::Decks);
    assert!(names(&w, What::Heading).iter().any(|name| name == "Decks"));
    let on: Vec<Said> = told(&w).into_iter().filter(|s| s.what == What::Choice && s.on == Some(true)).collect();
    assert!(on.iter().any(|said| said.name == "Decks"), "{on:?}");
    assert_eq!(thing(&w, "Prep").on, Some(false));
}

#[test]
fn a_note_is_called_by_its_words() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Decks);
    w.hands.app.note("The deck was not saved");
    w.settled();
    assert_eq!(names(&w, What::Note), ["The deck was not saved"]);
}
