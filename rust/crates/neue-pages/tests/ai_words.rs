//! Words of Ai's conversation chosen by hand and copied: with the mouse by a drag, a double-click and Shift, by the menu of a
//! right-click and of a finger held still, and let go by a press anywhere else.

use neue_pages_common as common;

use common::ai::{DESK, called, open, show};
use common::window::Window;
use neue_core::ai::chat::SESSION_JSON;
use neue_core::kotlinx;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use serde_json::json;

const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);
const ANSWER: &str = "Paper lanterns glow.\n\nThey float [[Made-up Heron]] away.";

fn put(w: &mut Window, id: &str) {
    let of = json!({"id": id, "createdAt": 0, "updatedAt": 0, "connection": "one", "turns": [
        {"role": "USER", "at": 0, "parts": [{"type": "text", "text": "Why do they glow?"}]},
        {"role": "ASSISTANT", "at": 0, "parts": [{"type": "text", "text": ANSWER}]},
    ]});
    show(w, kotlinx::decode(&of.to_string(), &SESSION_JSON).expect("a conversation"));
}

/// Where `words` stand: left, top, right and foot.
fn stand(w: &Window, words: &str) -> [f32; 4] {
    let read = w.hands.page.readings().into_iter().find(|r| r.value == words);
    let [left, top, right, foot] = read.unwrap_or_else(|| panic!("{words}: {:?}", w.said())).exact;
    [left, top, right, foot]
}

fn at_start(w: &Window, words: &str) -> (f32, f32) {
    let [left, top, _, foot] = stand(w, words);
    (left + 1.0, f32::midpoint(top, foot))
}

fn drag(w: &mut Window, from: (f32, f32), to: (f32, f32), shift: bool) {
    w.point(from);
    w.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, shift));
    w.hands.dispatch(Input::Moved(to.0, to.1));
    w.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    w.hands.clock += 1_000;
}

/// What `Ctrl C` copies.
fn copied(w: &mut Window) -> Option<String> {
    w.asked();
    w.hands.dispatch(Input::Key("c", true, false, false));
    w.asked().into_iter().find_map(|ask| if let Ask::Copy { text, .. } = ask { Some(text) } else { None })
}

fn area(of: [f32; 4]) -> [i32; 4] {
    of.map(|at| at as i32)
}

#[test]
fn a_drag_chooses_words_and_ctrl_c_copies_them() {
    let (mut w, _) = open(DESK);
    put(&mut w, "a");
    assert_eq!(copied(&mut w), None, "nothing is chosen yet");
    let first = at_start(&w, "Paper lanterns glow.");
    let on = area(stand(&w, "Paper lanterns glow."));
    let plain = w.dark(on);
    let past = (stand(&w, "Paper lanterns glow.")[2] + 60.0, first.1);
    drag(&mut w, first, past, false);
    assert_eq!(copied(&mut w).as_deref(), Some("Paper lanterns glow."));
    assert!(w.dark(on) != plain, "what is chosen has the selection's ground");
    // On through the answer, to a line of its own.
    let below = (past.0, first.1 + 4_000.0);
    drag(&mut w, first, below, false);
    let all = copied(&mut w).expect("words");
    assert!(all.starts_with("Paper lanterns glow.\n") && all.ends_with("away."), "{all:?}");
    // Backwards is the same words, and it stays in the answer it began in.
    drag(&mut w, (past.0 - 62.0, past.1), (first.0 - 1.0, 0.0), false);
    assert!(copied(&mut w).is_some_and(|words| words.starts_with("Paper lanterns") && !words.contains("Why")));
    // A press anywhere else lets go of it, and the words are drawn as they were.
    w.click_at((past.0, 3.0), Button::Primary);
    assert_eq!((copied(&mut w), w.dark(on)), (None, plain));
    // Another page beside the panel does not: they are in sight still.
    drag(&mut w, first, past, false);
    let page = w.hands.shell.page();
    w.go(if page == PageId::Decks { PageId::Builder } else { PageId::Decks });
    assert_eq!(copied(&mut w).as_deref(), Some("Paper lanterns glow."));
    w.go(page);
    // So does another conversation, whose words were never chosen.
    drag(&mut w, first, past, false);
    put(&mut w, "b");
    assert_eq!(w.dark(on), plain);
}

#[test]
fn a_second_press_takes_a_word_a_third_all_of_it_and_shift_goes_on() {
    let (mut w, _) = open(DESK);
    put(&mut w, "a");
    let at = at_start(&w, "Why do they glow?");
    let press = |w: &mut Window, shift: bool, at: (f32, f32)| {
        w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, shift));
        w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        w.hands.clock += 80;
    };
    w.point(at);
    press(&mut w, false, at);
    assert_eq!(copied(&mut w), None, "a press alone chooses nothing");
    press(&mut w, false, at);
    assert_eq!(copied(&mut w).as_deref(), Some("Why"));
    press(&mut w, false, at);
    assert_eq!(copied(&mut w).as_deref(), Some("Why do they glow?"));
    w.hands.clock += 1_000;
    press(&mut w, false, at);
    w.hands.clock += 1_000;
    let end = (stand(&w, "Why do they glow?")[2] - 1.0, at.1);
    press(&mut w, true, end);
    assert_eq!(copied(&mut w).as_deref(), Some("Why do they glow?"));
}

#[test]
fn a_menu_copies_what_is_chosen_or_the_word_under_it() {
    let (mut w, _) = open(DESK);
    put(&mut w, "a");
    let at = at_start(&w, "Paper lanterns glow.");
    w.click_at(at, Button::Secondary);
    assert_eq!(w.menu(), ["Copy", "Select all"]);
    w.asked();
    w.click("menu:words:copy");
    assert!(matches!(&w.asked()[..], [Ask::Copy { text, .. }] if text == "Paper"));
    w.click_at(at, Button::Secondary);
    w.click("menu:words:all");
    let all = copied(&mut w).expect("all of it");
    assert!(all.starts_with("Paper lanterns glow.\n") && all.ends_with("away."), "{all:?}");
    // Its menu again is of all of it still.
    w.click_at(at, Button::Secondary);
    w.asked();
    w.click("menu:words:copy");
    assert!(matches!(&w.asked()[..], [Ask::Copy { text, .. }] if *text == all));
}

#[test]
fn a_card_named_in_an_answer_is_still_pressed() {
    let (mut w, _) = open(DESK);
    put(&mut w, "a");
    let cards = called(&w, "ai:card:");
    assert!(!cards.is_empty());
    w.click(&cards[0]);
    assert_eq!(copied(&mut w), None);
}

#[test]
fn a_finger_held_still_opens_the_menu_and_one_that_moves_scrolls() {
    let (mut w, _) = open(PHONE);
    put(&mut w, "a");
    let at = at_start(&w, "Paper lanterns glow.");
    w.hands.finger(0, FingerPhase::Down, at);
    w.hands.wait(1_000);
    assert_eq!(w.menu(), ["Copy", "Select all"]);
    w.hands.finger(0, FingerPhase::Up, at);
    assert_eq!(copied_by_menu(&mut w), "Paper");
    // A tap lets it go.
    w.hands.clock += 1_000;
    w.hands.tap(at);
    assert_eq!(copied(&mut w), None);
    w.hands.drag(at, (at.0, at.1 - 80.0), 5);
    assert!(w.menu().is_empty() && copied(&mut w).is_none());
}

fn copied_by_menu(w: &mut Window) -> String {
    w.asked();
    w.tap("menu:words:copy");
    match &w.asked()[..] {
        [Ask::Copy { text, .. }] => text.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_double_clicks_hand_that_moves_keeps_its_word_and_shift_begins_anew_in_another_box() {
    let (mut w, _) = open(DESK);
    put(&mut w, "a");
    let at = at_start(&w, "Why do they glow?");
    w.click_at(at, Button::Primary);
    w.hands.clock -= 960;
    w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    w.hands.dispatch(Input::Moved(at.0 + 60.0, at.1));
    w.hands.dispatch(Input::Released(at.0 + 60.0, at.1, Button::Primary));
    assert_eq!(copied(&mut w).as_deref(), Some("Why"));
    w.hands.clock += 1_000;
    // From the end of the question, Shift in the answer begins there: nothing is chosen between two boxes.
    let end = (stand(&w, "Why do they glow?")[2] - 1.0, at.1);
    w.click_at(end, Button::Primary);
    let answer = at_start(&w, "Paper lanterns glow.");
    w.hands.dispatch(Input::Pressed(answer.0, answer.1, Button::Primary, true));
    w.hands.dispatch(Input::Released(answer.0, answer.1, Button::Primary));
    assert_eq!(copied(&mut w), None);
}
