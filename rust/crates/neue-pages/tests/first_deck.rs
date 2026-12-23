//! The first deck, as someone new builds it with a mouse and a keyboard (`docs/usability/first-deck.md`).

mod common;

use common::window::Window;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::imports;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;

const SEARCH: &str = "field:search";

fn desk() -> Window {
    Window::over(Form::Desk, (1440, 900), 1.0, PageId::Builder)
}

fn query(window: &Window) -> &str {
    &window.hands.app.builder.query
}

fn typed(window: &mut Window, words: &str) {
    window.hands.dispatch(Input::Typed(words));
    window.settled();
}

fn ctrl(window: &mut Window, key: &str) {
    window.hands.dispatch(Input::Key(key, true, false, false));
    window.settled();
}

/// A press on the search gives it the keys: what is typed next is a search, never the page's own keys.
#[test]
fn the_search_is_pressed_typed_in_and_typed_over() {
    let mut window = desk();
    assert!(!window.has("search:clear"));
    window.click(SEARCH);
    typed(&mut window, "made-up l");
    assert_eq!(query(&window), "made-up l");
    ctrl(&mut window, "a");
    typed(&mut window, "heron");
    assert_eq!(query(&window), "heron", "all of it is marked, and typed over");
    typed(&mut window, "s");
    window.key("backspace");
    assert_eq!(query(&window), "heron", "and only once");
    ctrl(&mut window, "a");
    window.key("backspace");
    assert!(query(&window).is_empty() && !window.has("search:clear"));
    typed(&mut window, "kettle");
    ctrl(&mut window, "a");
    window.key("escape");
    window.click(SEARCH);
    typed(&mut window, "s");
    assert_eq!(query(&window), "kettles", "Esc lets go of the mark with the keys");
    window.click("search:clear");
    typed(&mut window, "anchor");
    assert_eq!(query(&window), "anchor", "emptied, it keeps the keys");
}

/// What is copied goes where it is meant to: a deck to the builder, words to the search while it has the keys.
#[test]
fn a_paste_in_the_search_is_a_deck_or_words() {
    let mut window = desk();
    window.click(SEARCH);
    ctrl(&mut window, "v");
    assert_eq!(window.asked(), [Ask::PasteDeck]);
    let cards = window.hands.app.builder.deck.total_cards();
    imports::pasted(&mut window.hands.app, "  made-up heron\nand more");
    assert_eq!((query(&window), window.hands.app.builder.deck.total_cards()), ("made-up heron", cards));
    imports::pasted(&mut window.hands.app, "#main\n900000001\n");
    assert_eq!((query(&window), window.hands.app.builder.deck.total_cards()), ("made-up heron", 1));
}
