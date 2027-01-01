//! A deck copied from a chat or a website, brought in by a paste (`docs/usability/first-deck.md`).

use neue_pages_common as common;

use common::window::Window;
use neue_core::model::deck::Deck;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_pages::{imports, start};
use neue_store::decks;

const SEARCH: &str = "field:search";

fn desk() -> Window {
    Window::over(Form::Desk, (1440, 900), 1.0, PageId::Builder)
}

fn ctrl_v(window: &mut Window) {
    window.hands.dispatch(Input::Key("v", true, false, false));
    window.settled();
}

fn pasted(window: &mut Window, words: &str) -> Option<String> {
    let said = imports::pasted(&mut window.hands.app, words);
    window.settled();
    said
}

/// Import offers it at a desk and to a finger, and Ctrl V is the same, with the keys in the search or nowhere.
#[test]
fn import_and_ctrl_v_bring_in_what_was_copied() {
    let mut window = desk();
    window.click("action:import");
    assert_eq!(window.menu(), ["Open a deck file\u{2026} | .ydk, .ydkx", "Paste a deck | A code, or a list"]);
    window.click("menu:import:paste");
    assert_eq!(window.asked(), [Ask::PasteDeck]);
    ctrl_v(&mut window);
    window.click(SEARCH);
    ctrl_v(&mut window);
    assert_eq!(window.asked(), [Ask::PasteDeck, Ask::PasteDeck]);
    // Words are a name's or a filter's own.
    window.click("action:deck-name");
    ctrl_v(&mut window);
    assert_eq!(window.asked(), [Ask::PasteWords]);
    // Nowhere else is a paste a deck.
    window.go(PageId::Prep);
    ctrl_v(&mut window);
    assert!(!window.asked().contains(&Ask::PasteDeck));
}

/// One's own code pasted back makes no second deck.
#[test]
fn the_deck_that_is_open_is_not_brought_in_again() {
    let mut window = desk();
    let code = neue_core::ydk::deck_exports::ydke_encode(&window.hands.app.builder.deck);
    let name = window.hands.app.builder.name.clone();
    let said = pasted(&mut window, &code).expect("a deck");
    assert_eq!(said, format!("That is the deck you have open: {} cards.", window.hands.app.builder.deck.total_cards()));
    assert_eq!(window.hands.app.builder.name, name);
}

/// A deck pasted never takes the place of one not saved yet, and two friends' decks are not called the same.
#[test]
fn a_pasted_deck_is_kept_before_the_next_one() {
    let mut window = desk();
    window.hands.app.builder.new_deck();
    pasted(&mut window, "#main\n900000001\n").expect("a deck");
    pasted(&mut window, "#main\n900000001\n900000002\n").expect("a deck");
    assert_eq!(window.hands.app.builder.name, "Pasted deck 2");
    let library = window.hands.app.library.as_ref().expect("a library");
    let kept = decks::all(library).expect("the decks").into_iter().find(|deck| deck.entry.name == "Pasted deck");
    assert_eq!(kept.expect("the first").entry.deck.total_cards(), 1);
}

/// A list with far more cards than a deck has takes nobody's place, and says why.
#[test]
fn a_list_far_longer_than_a_deck_is_not_brought_in() {
    let mut window = desk();
    let (name, deck) = (window.hands.app.builder.name.clone(), window.hands.app.builder.deck.clone());
    let long = format!("#main\n{}", "900000001\n".repeat(Deck::MOST + 1));
    let said = pasted(&mut window, &long).expect("an answer");
    assert_eq!(said, "That holds 1001 cards, far more than a deck can. It was not opened.");
    assert_eq!((window.hands.app.builder.name.clone(), window.hands.app.builder.deck.clone()), (name, deck));
}

/// In the first setup the deck is brought in under it, and the setup goes on.
#[test]
fn a_copied_deck_is_pasted_from_the_setup() {
    let mut window = desk();
    start::show(&mut window.hands.app, vec![neue_core::start::start_steps::StartStep::Decks], 0);
    window.settled();
    window.click("start:paste");
    ctrl_v(&mut window);
    assert_eq!(window.asked(), [Ask::PasteDeck, Ask::PasteDeck]);
    pasted(&mut window, "#main\n900000001\n900000002\n").expect("a deck");
    assert!(start::open(&window.hands.app));
    assert_eq!(
        (window.hands.app.builder.name.as_str(), window.hands.app.builder.deck.total_cards()),
        ("Pasted deck", 2)
    );
}
