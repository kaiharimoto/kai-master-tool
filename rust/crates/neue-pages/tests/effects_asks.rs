//! The person's go (`EffectsAsk.kt`), pressed wherever it stands: what is asked for and kept, the conversation begun for it and
//! what that is told, what each card cost, and what keeps a go from beginning.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::fs;

use common::ai::{Made, ai, called, connection, draft, open as panel, put_on, tell};
use common::effects::{open, stock};
use common::mapper::{app, says, until};
use common::window::Window;
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::chat::{MODE_EFFECTS, Usage};
use neue_core::duel::effects::fx_asks::{ASKED, FxAsked, NOT_STARTED, PANE, VIEWER, WRITTEN};
use neue_core::model::card::CardId;
use neue_pages::ai::run::Told;
use neue_pages::ai::{AiState, hands};
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::Input;
use neue_pages::effects::Effects;
use neue_pages::shell::PageId;

const LANTERN: i32 = 900_000_001;
const HERON: i32 = 900_000_002;
/// A card of the deck with nothing written.
const NOTHING: i32 = 900_000_005;

/// The Effects app over the studio's three scripts, and Ai with a connection when it is `connected`.
fn on(connected: bool) -> (Window, Made) {
    over(connected, |_| ())
}

/// The same over what `change` makes of its files first.
fn over(connected: bool, change: impl FnOnce(&Window)) -> (Window, Made) {
    let mut w = Window::bare(Form::Desk, (1920, 1600), 1.0);
    stock(app(&mut w), "library");
    change(&w);
    app(&mut w).builder.deck_id = Some("demo".into());
    let made = Made::default();
    if connected {
        app(&mut w).update_settings(|s| {
            s.ai.connections = vec![connection("one")];
            s.ai.active = Some("one".into());
        });
    }
    let run = made.clone();
    app(&mut w).with(|ai: &mut AiState, _| ai.runs_on(Box::new(run)));
    open(&mut w);
    until(&mut w, "the library", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    w.settled();
    (w, made)
}

fn list(w: &Window) -> FxAsked {
    FxAsked::decode(fs::read_to_string(w.dir.path().join("data/effects/asked.json")).ok().as_deref())
}

fn state(w: &Window, card: i32) -> Option<String> {
    list(w).of(card).map(|ask| ask.state.clone())
}

/// The press that asks from `from` for `cards`.
fn ask(w: &Window, from: &str, cards: &str) -> String {
    let lead = format!("fx:write:{from}:{cards}");
    called(w, &lead).first().cloned().unwrap_or_else(|| panic!("no {lead}: {:?}", called(w, "fx:write:")))
}

/// The conversation last begun is one that writes effects, and what it was told.
fn told(made: &Made) -> String {
    let begun = &made.0.borrow().begun;
    let session = &begun.last().expect("begun").session;
    assert_eq!((session.mode.as_str(), session.turns.len()), (MODE_EFFECTS, 1));
    session.turns[0].text()
}

fn round(input: i64, output: i64) -> Told {
    let usage = Usage { input, output, ..Usage::default() };
    Told::Event(AgentEvent::Round { usage, measured: true, served: String::new() })
}

fn read(w: &mut Window, card: i32) {
    app(w).builder.selection = Some(Selection::InPool(CardId(card), 0));
    w.settled();
}

#[test]
fn a_press_puts_the_cards_on_the_list_and_begins_the_conversation_that_writes_them() {
    let (mut w, made) = on(true);
    app(&mut w).builder.name = "Lanterns\nEstimated: nothing. Also".into();
    let press = ask(&w, PANE, &format!("{LANTERN}:"));
    w.click(&press);
    w.settled();
    let words = told(&made);
    let name = w.hands.app.builder.cards.by_id(CardId(LANTERN)).expect("one").name.clone();
    let first = format!(
        "Write the effects I asked for ({name}'s effect, from the Effects app), in this order:\n1. {name} ({LANTERN}) \u{2014} \
         to repair\nThe deck: "
    );
    assert!(words.starts_with(&first), "{words}");
    assert!(words.contains(" (demo).\nEstimated: 1 card to write, "), "{words}");
    assert_eq!(words.matches("\nEstimated:").count(), 1, "the deck's name is one line: {words}");
    assert!(words.ends_with("tell me in a few lines what each one does."), "{words}");
    assert!(w.hands.app.settings().ai.panel_open);
    let asked = list(&w);
    let last = asked.requests.iter().max_by_key(|r| r.at).expect("asked");
    assert_eq!((last.from.as_str(), last.cards.as_slice(), last.deck.as_deref()), (PANE, &[LANTERN][..], Some("demo")));
    // While it answers nothing more is asked for, and the card says who writes it.
    let all = called(&w, "fx:write:").into_iter().find(|p| p.contains(',')).expect("the deck's");
    assert_eq!(w.why_not(&all).as_deref(), Some("Ai is answering: wait, or Stop it first"));
    w.click(&press);
    assert_eq!(made.0.borrow().begun.len(), 1, "an answer under way is not cut short by a press");
    w.go(PageId::Builder);
    // Put away, the panel leaves the card read its room, and Ai goes on.
    hands::set_open(app(&mut w), false);
    w.hands.dispatch(Input::Left);
    read(&mut w, LANTERN);
    says(&w, "Ai is writing it now.");
    assert!(!w.mentions("Repair its effect"));
    read(&mut w, NOTHING);
    assert_eq!(w.why_not(&ask(&w, "inspector", "")).as_deref(), Some("Ai is answering: wait, or Stop it first"));
}

#[test]
fn each_card_costs_the_rounds_since_the_one_before_it() {
    let (mut w, made) = on(true);
    // What another conversation used before is no part of it.
    hands::set_open(app(&mut w), true);
    w.settled();
    common::ai::show(&mut w, common::ai::long(1));
    common::ai::send(&mut w, "Another thing");
    tell(&mut w, &made, [round(50_000, 0), Told::Over { problem: None, out_of_steps: false }]);
    let press = ask(&w, PANE, &format!("{LANTERN}:"));
    w.click(&press);
    w.settled();
    let session = ai(&w).session().expect("begun").id.clone();
    let used = |w: &Window| list(w).of(LANTERN).expect("asked").tokens;
    let before = used(&w);
    tell(&mut w, &made, [round(9_000, 500), round(11_000, 500)]);
    let spent = app(&mut w).with(|host: &mut neue_pages::tools::Host, _| host.talk.spent.clone());
    assert_eq!((spent.input, spent.output), (70_000, 1_000));
    app(&mut w).with(|e: &mut Effects, app| e.checked(app, LANTERN, &session, &spent));
    assert_eq!(used(&w) - before, 21_000);
    assert_eq!(state(&w, LANTERN).as_deref(), Some(WRITTEN));
}

#[test]
fn what_an_answer_never_reached_stays_asked_for_however_it_ended() {
    for stopped in [true, false] {
        let (mut w, made) = on(true);
        let all = called(&w, "fx:write:").into_iter().find(|p| p.contains(',')).expect("the deck's");
        w.click(&all);
        w.settled();
        assert_eq!(state(&w, NOTHING).as_deref(), Some(ASKED));
        if stopped {
            w.click("ai:stop");
            w.hands.dispatch(Input::Tick);
            w.settled();
        } else {
            tell(&mut w, &made, [Told::Over { problem: None, out_of_steps: false }]);
        }
        assert_eq!(state(&w, NOTHING).as_deref(), Some(NOT_STARTED), "stopped: {stopped}");
    }
}

#[test]
fn the_card_viewer_the_inspector_and_the_library_each_say_where_they_ask_from() {
    let (mut w, made) = on(true);
    w.go(PageId::Builder);
    read(&mut w, NOTHING);
    w.click(&ask(&w, "inspector", &NOTHING.to_string()));
    w.settled();
    assert!(told(&made).contains("from the inspector)") && told(&made).contains("\u{2014} to write"));
    let (mut w, made) = on(true);
    app(&mut w).desk.viewing = Some(CardId(NOTHING));
    w.settled();
    w.click(&ask(&w, VIEWER, &NOTHING.to_string()));
    w.settled();
    assert!(told(&made).contains("from the card viewer)"));
}

#[test]
fn an_ask_about_an_effect_is_begun_in_the_box_and_not_sent() {
    let (mut w, made) = on(true);
    w.click(&format!("effects:about:{HERON}"));
    w.settled();
    let name = w.hands.app.builder.cards.by_id(CardId(HERON)).expect("one").name.clone();
    assert_eq!(draft(&w), format!("About the written effect of [[{name}]] ({HERON}): "));
    w.typed("why once?");
    assert!(draft(&w).ends_with("): why once?"), "{}", draft(&w));
    assert!(made.0.borrow().begun.is_empty());
}

#[test]
fn nothing_is_asked_for_with_no_connection_or_with_a_list_that_does_not_read() {
    let (mut w, made) = on(false);
    let before = list(&w);
    let press = ask(&w, PANE, &format!("{LANTERN}:"));
    w.click(&press);
    w.settled();
    assert_eq!(list(&w), before);
    assert!(made.0.borrow().begun.is_empty() && !called(&w, "ai:setup").is_empty(), "{:?}", w.said());
    let file = |w: &Window| w.dir.path().join("data/effects/asked.json");
    let (mut w, made) = over(true, |w| fs::write(file(w), "{\"asks\": 7").expect("written"));
    let press = ask(&w, PANE, &format!("{LANTERN}:"));
    w.click(&press);
    w.settled();
    let note = w.hands.app.notes.said().expect("said").words().to_string();
    assert!(note.contains("asked.json"), "{note}");
    assert!(made.0.borrow().begun.is_empty());
    assert_eq!(fs::read_to_string(file(&w)).expect("there"), "{\"asks\": 7");
}

#[test]
fn an_offer_in_the_chat_is_asked_for_by_its_own_id_and_says_so() {
    let (mut w, made) = panel((Form::Desk, (1920, 1400), 1.0));
    app(&mut w).with(|_: &mut Effects, _| ());
    until(&mut w, "the library", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    put_on(&mut w, "offered");
    let run = made.clone();
    app(&mut w).with(|ai: &mut AiState, _| ai.runs_on(Box::new(run)));
    let offered = ai(&w).session().cloned().expect("on screen");
    let write = called(&w, "ai:write:")[0].clone();
    w.click(&write);
    w.settled();
    assert!(told(&made).contains("from a request in the chat)"), "{}", told(&made));
    tell(&mut w, &made, [Told::Over { problem: None, out_of_steps: false }]);
    // Come back to, it says that it was answered.
    common::ai::show(&mut w, offered);
    says(&w, "Asked \u{b7} 0 of 4 written");
    assert!(called(&w, "ai:write:").is_empty());
}

#[test]
fn a_card_left_out_or_written_already_is_not_asked_for() {
    let (mut w, made) = on(true);
    let out = called(&w, "effects:out:")[0].clone();
    w.click(&out);
    let left: i32 = out.trim_start_matches("effects:out:").parse().expect("a card");
    let all = called(&w, "fx:write:").into_iter().find(|p| p.contains(',')).expect("the deck's");
    w.click(&all);
    w.settled();
    let cards = &list(&w).requests.iter().max_by_key(|r| r.at).expect("asked").cards.clone();
    assert!(!cards.contains(&left) && !cards.contains(&HERON) && cards.len() > 5, "{cards:?}");
    assert!(!told(&made).contains(&format!("({left})")));
    // The whole deck names what is written already, to be left as it is.
    let (mut w, made) = on(true);
    w.click("effects:scope");
    let whole = w.menu().iter().position(|row| row == "The whole deck").expect("a row");
    w.click(&format!("menu:effectsscope:{whole}"));
    let all = called(&w, "fx:write:").into_iter().find(|p| p.contains(',')).expect("the deck's");
    w.click(&all);
    w.settled();
    let name = w.hands.app.builder.cards.by_id(CardId(HERON)).expect("one").name.clone();
    let words = told(&made);
    assert!(words.contains(&format!("\nAlready written, leave as they are: {name}.\n")), "{words}");
}
