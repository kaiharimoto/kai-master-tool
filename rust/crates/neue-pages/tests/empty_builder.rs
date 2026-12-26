//! The builder as someone new first sees it, with nothing in it yet (`docs/usability/first-deck.md`).

use neue_pages_common as common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::builder::{self, Form};
use neue_pages::desk::Input;
use neue_pages::shell::PageId;

const PHONE: Form = Form::Phone { tall: true };

fn new_deck(form: Form, size: (i32, i32)) -> Window {
    let mut window = Window::over(form, size, 1.0, PageId::Builder);
    window.hands.app.builder.new_deck();
    window.settled();
    window
}

/// A deck being built is not at fault for being short: it says how far it is, and each empty deck its name.
#[test]
fn a_new_deck_says_what_it_needs_and_which_deck_is_which() {
    let mut window = new_deck(Form::Desk, (1920, 1080));
    let said = [
        "Needs 40 more",
        "Main Deck",
        "Right-click a card in the pool, or drag it here",
        "Extra Deck",
        "Fusion, Synchro, Xyz and Link monsters come here by themselves",
        "Side Deck",
        "Shift right-click a card in the pool, or drag it here",
    ];
    for said in said {
        assert!(window.says(said), "{said}: {:?}", window.said());
    }
    let card = window.hands.app.builder.cards.cards()[0].clone();
    assert!(window.hands.app.builder.add_card(&card, card.required_section()));
    window.settled();
    let main = window.hands.app.builder.deck.main.len();
    assert!(!window.says("1 issue") && window.says(&format!("Needs {} more", 40 - main)), "{:?}", window.said());
    assert_eq!(window.says("Main Deck"), main == 0, "a deck with cards in it is known on sight");
}

/// To a finger the Side Deck is the Side switch, and with it on the other two say so.
#[test]
fn a_finger_is_told_of_the_side_switch() {
    let mut phone = new_deck(PHONE, (390, 780));
    assert!(phone.says("Turn on Side, then double-tap a card"), "{:?}", phone.said());
    phone.tap(builder::TO_SIDE);
    assert!(phone.says("Turn off Side, then double-tap a card"), "{:?}", phone.said());
    let at = phone.hands.middle("card:pool:0");
    phone.hands.double_tap(at, at);
    phone.settled();
    let deck = &phone.hands.app.builder.deck;
    assert_eq!((deck.side.len(), deck.total_cards()), (1, 1));
}

/// A new deck says where the last one is.
#[test]
fn a_new_deck_says_that_the_last_is_kept() {
    let mut window = Window::over(Form::Desk, (1440, 900), 1.0, PageId::Builder);
    window.hands.app.builder.name = "Mine".into();
    window.hands.app.builder.dirty = true;
    window.hands.app.run(DeskAction::NewDeck);
    window.settled();
    assert!(window.mentions("Started a new deck. \u{201c}Mine\u{201d} is kept in Decks."), "{:?}", window.said());
}

/// What is searched for is emptied by a word beside it, by a mouse and by a finger, and the search keeps the keys.
#[test]
fn the_search_is_cleared_by_a_word() {
    for (form, size) in [(Form::Desk, (1440, 900)), (PHONE, (390, 780))] {
        let mut window = Window::over(form, size, 1.0, PageId::Builder);
        assert!(!window.has(builder::CLEAR));
        let press = |window: &mut Window, name: &str| if form.touch() { window.tap(name) } else { window.click(name) };
        press(&mut window, builder::SEARCH);
        let stood = window.hands.page.press_at(builder::FILTERS);
        window.typed("made-up l");
        assert!(window.has(builder::CLEAR));
        assert_eq!(window.hands.page.press_at(builder::FILTERS), stood, "{form:?}: nothing beside the search moves");
        press(&mut window, builder::CLEAR);
        assert!(window.hands.app.builder.query.is_empty() && !window.has(builder::CLEAR), "{form:?}");
        window.typed("heron");
        assert_eq!(window.hands.app.builder.query, "heron", "{form:?}: the keys are still the search's");
        if !form.touch() {
            window.hands.dispatch(Input::Key("escape", false, false, false));
            window.settled();
            assert!(!window.has(builder::CLEAR), "the key that comes here stands there again");
        }
    }
}
