//! An event's day that has gone by decides nothing any more: decks are checked by today's list again, and that is said once (B1870).

use neue_pages_common as common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlinx;
use neue_core::stored::generated::PrepDoc;
use neue_pages::desk::Input;
use neue_pages::shell::{App, PageId};

const DAY: &str = "2026-10-17";
const SAID: &str = "17 October is past, so decks are checked against today's list again.";

/// A window on `today` in which `DAY` is the day of an event being prepared for.
fn window(today: &str) -> Window {
    let mut w = Window::desk(PageId::Builder);
    let mut doc: PrepDoc = kotlinx::constant("{}");
    doc.events = vec![kotlinx::constant(&format!(r#"{{"id":"e","name":"Made-up Regional","date":"{DAY}"}}"#))];
    doc.active = Some("e".into());
    w.prepare(doc);
    goes_on(&mut w, today);
    w
}

/// The day is `today`, and the window looks at it as it does after every input.
fn goes_on(w: &mut Window, today: &str) {
    w.hands.app.builder.today = today.to_string();
    w.hands.app.follow_rules();
    w.settled();
}

fn day(app: &App) -> &str {
    &app.settings().legal_as_of
}

/// The event's day chosen in the drawer.
fn chooses(w: &mut Window, which: &str) {
    w.hands.app.run(DeskAction::Issues);
    w.hands.dispatch(Input::Tick);
    w.settled();
    w.click(&format!("rules:on:{which}"));
    w.key("escape");
}

fn said(w: &Window) -> Option<&str> {
    w.hands.app.notes.said().map(neue_pages::shell::Note::words)
}

#[test]
fn the_day_after_the_event_decks_are_checked_by_todays_list_again() {
    let mut w = window("2026-10-01");
    chooses(&mut w, "event");
    goes_on(&mut w, DAY);
    assert_eq!((day(&w.hands.app), said(&w)), (DAY, None), "the day itself");
    // The app stays open over night.
    goes_on(&mut w, "2026-10-18");
    assert_eq!((day(&w.hands.app), said(&w)), ("", Some(SAID)));
    assert_eq!(w.hands.app.builder.rules().words(), "TCG");
    // Undone it was meant, and stays.
    w.click("shell:note");
    assert_eq!(day(&w.hands.app), DAY);
    goes_on(&mut w, "2027-01-01");
    assert_eq!((day(&w.hands.app), said(&w)), (DAY, None));
}

#[test]
fn it_is_said_once_whatever_the_clock_does() {
    let mut w = window("2026-10-01");
    chooses(&mut w, "event");
    goes_on(&mut w, "2026-11-01");
    assert_eq!(said(&w), Some(SAID));
    w.hands.wait(30_000);
    // The clock is set back, and another device brings the day by sync once more.
    goes_on(&mut w, "2026-10-01");
    w.hands.app.update_settings(|settings| settings.legal_as_of = DAY.into());
    goes_on(&mut w, "2026-11-01");
    assert_eq!((day(&w.hands.app), said(&w)), ("", None));
}

#[test]
fn a_past_day_chosen_by_hand_stays_and_one_from_before_this_was_known_goes_by_the_events() {
    let mut w = window("2027-01-01");
    chooses(&mut w, "event");
    goes_on(&mut w, "2027-01-02");
    assert_eq!((day(&w.hands.app), said(&w)), (DAY, None));
    // As an older app left it: the day alone.
    let mut w = window("2026-10-01");
    w.hands.app.update_settings(|settings| settings.legal_as_of = DAY.into());
    goes_on(&mut w, "2027-01-01");
    assert_eq!((day(&w.hands.app), said(&w)), ("", Some(SAID)));
    let mut w = window("2026-10-01");
    w.hands.app.update_settings(|settings| settings.legal_as_of = "2024-04-01".into());
    goes_on(&mut w, "2027-01-01");
    assert_eq!((day(&w.hands.app), said(&w)), ("2024-04-01", None), "a past format");
}

/// What stands until it is answered is not pushed aside for it: it waits.
#[test]
fn it_waits_for_a_note_that_is_to_stay() {
    let mut w = window("2026-10-01");
    chooses(&mut w, "event");
    w.hands.app.notes.say(neue_pages::shell::Note::new("Made up.").lasting(60_000).staying());
    goes_on(&mut w, "2026-10-18");
    assert_eq!((day(&w.hands.app), said(&w)), ("", Some("Made up.")));
    w.hands.wait(61_000);
    goes_on(&mut w, "2026-10-18");
    assert_eq!(said(&w), Some(SAID));
}

/// With no network for months a deck is not said to be legal as if by today's list (B1873).
#[test]
fn a_list_not_looked_at_for_a_while_says_so_wherever_a_deck_is_legal() {
    const OLD: &str = "by the list last looked at on 1 October";
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1920, 1080), 1.0);
    w.hands.app.builder.deck = neue_core::model::deck::Deck::default();
    let now = |w: &Window| w.hands.app.builder.standing().0;
    // Noon of the first of October.
    w.hands.app.pool.looked = Some(1_790_856_000_000);
    goes_on(&mut w, "2026-10-15");
    let lately = now(&w);
    assert!(!lately.contains("looked"), "{lately}");
    goes_on(&mut w, "2026-10-16");
    let rules = w.hands.app.builder.rules();
    assert_eq!((rules.legal(), rules.legal_short(None, false)), (OLD.into(), OLD.into()));
    w.hands.app.run(DeskAction::Issues);
    w.hands.dispatch(Input::Tick);
    w.settled();
    assert!(w.says("The list last looked at on 1 October, and the cards released by then."), "{:?}", w.said());
    w.key("escape");
    // Looked at again, it is the list.
    let found = neue_store::pool::PoolCheck::Current { version: None, cards: 1, checked_at: 1_792_152_000_000 };
    neue_pages::offline::checked(&mut w.hands.app, found);
    goes_on(&mut w, "2026-10-16");
    assert_eq!(w.hands.app.builder.rules().legal(), "in TCG");
}
