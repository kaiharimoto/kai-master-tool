//! The builder left by a key with the pointer over a card, or a card in the air: what its hands were doing is put down with
//! it, as Compose's own gestures end when what they are on goes.

use neue_pages_common as common;

use common::window::Window;
use neue_core::model::deck::Deck;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::shell::PageId;

/// The builder with the scene's deck, and the middle of the first and the sixth card of its Main Deck.
fn builder() -> (Window, (f32, f32), (f32, f32)) {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.go(PageId::Builder);
    let (first, sixth) = (window.hands.middle("card:main:0"), window.hands.middle("card:main:5"));
    (window, first, sixth)
}

fn deck(window: &Window) -> Deck {
    window.hands.app.builder.deck.clone()
}

#[test]
fn the_caption_of_a_card_goes_with_the_page_it_is_on() {
    let (mut window, first, _) = builder();
    window.point(first);
    let said = |window: &Window| window.hands.shell.caption(&window.hands.app).map(|caption| caption.words.clone());
    assert_eq!(said(&window).as_deref(), Some("Select"));
    window.hands.dispatch(Input::Key("4", true, false, false));
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Format);
    assert_eq!(said(&window), None, "no card is here");
    // Nor is one read beside the deck, or taken by a key, once the builder is back with the pointer elsewhere.
    let state = &window.hands.app.builder;
    assert!(state.hovered.is_none() && state.pointed.is_none());
}

#[test]
fn a_card_in_the_air_is_put_back_when_the_page_is_left() {
    let (mut window, first, sixth) = builder();
    let before = deck(&window);
    window.point(first);
    window.hands.dispatch(Input::Pressed(first.0, first.1, Button::Primary, false));
    window.point((first.0 + 30.0, first.1));
    window.point(sixth);
    assert!(window.hands.app.builder.carry.is_some(), "in the air");
    window.hands.dispatch(Input::Key("4", true, false, false));
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Format);
    assert!(window.hands.app.builder.carry.is_none(), "put back");
    window.hands.dispatch(Input::Released(sixth.0, sixth.1, Button::Primary));
    window.go(PageId::Builder);
    window.point(sixth);
    window.hands.wait(2_000);
    assert_eq!(deck(&window), before);
    assert!(window.hands.app.builder.carry.is_none() && window.hands.app.desk.viewing.is_none());
}

#[test]
fn the_wheel_turns_what_is_under_a_pointer_that_never_moved() {
    let (mut window, first, _) = builder();
    window.point(first);
    for page in ["4", "1"] {
        window.hands.dispatch(Input::Key(page, true, false, false));
        window.settled();
    }
    let was = window.hands.app.builder.prefs.deck_zoom;
    let down = Wheel { notches: 2.0, shift: false, system: WheelSystem::Linux, lines: 3.0 };
    window.hands.dispatch(Input::Wheel(down));
    assert!(window.hands.app.builder.prefs.deck_zoom < was, "the deck is smaller");
    // Where it went meanwhile is where it is.
    window.hands.dispatch(Input::Key("4", true, false, false));
    window.point((5.0, 1000.0));
    window.hands.dispatch(Input::Key("1", true, false, false));
    window.settled();
    assert_eq!(window.hands.app.builder.hovered, None);
}
