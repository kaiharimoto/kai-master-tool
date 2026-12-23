//! The first deck, as someone new builds it with a mouse and a keyboard (`docs/usability/first-deck.md`).

mod common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::imports;
use neue_pages::library;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_store::decks;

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

/// A name is typed where it stands, and is a change to be saved with no card changed: Auto save says Saved and means it.
#[test]
fn a_deck_is_named_where_it_stands_and_the_name_is_kept() {
    let mut window = desk();
    window.hands.app.builder.new_deck();
    window.hands.app.builder.dirty = false;
    window.settled();
    window.click("action:name");
    typed(&mut window, "Friday night");
    let builder = &window.hands.app.builder;
    assert_eq!((builder.name.as_str(), builder.dirty), ("Friday night", true), "written over Untitled Deck");
    assert!(builder.query.is_empty() && window.says("Save"));
    library::save_builder(&mut window.hands.app).expect("saved");
    let kept = decks::all(window.hands.app.library.as_ref().expect("a library")).expect("the decks");
    assert!(kept.iter().any(|deck| deck.entry.name == "Friday night"));
    window.key("enter");
    typed(&mut window, "z");
    assert_eq!(window.hands.app.builder.name, "Friday night", "Enter is the end of it");
    // Taken up again its own name is there to change, and a name taken away whole is none.
    window.click("action:name");
    typed(&mut window, "s");
    assert_eq!(window.hands.app.builder.name, "Friday nights");
    for _ in 0.."Friday nights".len() {
        window.key("backspace");
    }
    window.key("escape");
    assert_eq!(window.hands.app.builder.name, "Untitled Deck");
}

/// Another deck never takes the place of one Auto save still owes, however soon it is asked for; and two friends' decks
/// are not called the same.
#[test]
fn a_deck_just_edited_is_kept_before_another_takes_its_place() {
    let mut window = desk();
    let kept = |window: &Window| -> Vec<(String, usize)> {
        let library = window.hands.app.library.as_ref().expect("a library");
        let mut all: Vec<_> = decks::all(library)
            .expect("the decks")
            .into_iter()
            .map(|deck| (deck.entry.name, deck.entry.deck.total_cards()))
            .filter(|(name, _)| name.starts_with("Pasted") || name.starts_with("Mine"))
            .collect();
        all.sort();
        all
    };
    window.hands.app.builder.new_deck();
    imports::pasted(&mut window.hands.app, "#main\n900000001\n");
    imports::pasted(&mut window.hands.app, "#main\n900000001\n900000002\n");
    assert_eq!(window.hands.app.builder.name, "Pasted deck 2");
    window.hands.app.builder.rename("Mine");
    window.hands.app.run(DeskAction::NewDeck);
    window.settled();
    assert_eq!(kept(&window), [("Mine".to_string(), 2), ("Pasted deck".to_string(), 1)]);
    assert_eq!(window.hands.app.builder.deck.total_cards(), 0);
    // With Auto save off nothing is written that was not asked for.
    window.hands.app.update_settings(|s| s.auto_save_on = false);
    imports::pasted(&mut window.hands.app, "#main\n900000001\n");
    window.hands.app.builder.rename("Mine too");
    window.hands.app.run(DeskAction::NewDeck);
    window.settled();
    assert_eq!(kept(&window).len(), 2);
}
