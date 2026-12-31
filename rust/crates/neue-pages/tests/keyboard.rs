//! A phone or a tablet with a keyboard on it, and without: keys are named only where there are keys to press
//! (`LocalHardwareKeyboard`, B361).

use neue_pages_common as common;

use common::window::Window;
use neue_core::input::desk_shortcuts::{self, DeskAction};
use neue_pages::builder::{Form, SEARCH};
use neue_pages::desk::Input;
use neue_pages::shell::PageId;

const TABLET: Form = Form::Tablet;

fn with(keyboard: bool) -> Window {
    let mut w = Window::bare(TABLET, (1280, 800), 1.0);
    w.hands.app.keyboard = keyboard;
    w.settled();
    w
}

#[test]
fn a_tablet_names_keys_only_while_it_has_a_keyboard() {
    // As the system the test runs on writes it.
    let chord = desk_shortcuts::chord_for(DeskAction::Palette).expect("its keys");
    let palette = desk_shortcuts::kbd(&chord, cfg!(target_os = "macos"));
    for keyboard in [false, true] {
        let mut w = with(keyboard);
        assert_eq!(w.says("/"), keyboard, "beside the search");
        w.hands.app.run(DeskAction::Help);
        w.settled();
        assert!(w.says("Fingers"));
        assert_eq!(w.mentions("A keyboard's shortcuts are below."), keyboard);
        let listed = w.says(&palette);
        assert_eq!(listed, keyboard, "their table: {:?}", w.said());
    }
    // A desk always has one, whatever is said of a tablet's.
    let mut desk = Window::bare(Form::Desk, (1280, 800), 1.0);
    desk.settled();
    assert!(desk.says("/"));
}

#[test]
fn what_enter_does_to_a_message_is_said_as_it_is() {
    for keyboard in [false, true] {
        let (mut w, _made) = common::ai::open((TABLET, (2560, 1600), 1.0));
        w.hands.app.keyboard = keyboard;
        w.go(PageId::Settings);
        w.hands.app.update_settings(|s| s.ai.panel_width = 720.0);
        w.settled();
        assert_eq!(w.says("Enter sends"), keyboard, "{:?}", w.said());
        assert_eq!(w.mentions("Tap Send to send"), !keyboard);
    }
}

/// The arrows' place in the results: an outline, never a second selection.
#[test]
fn the_arrows_place_in_the_results_is_seen_on_a_tablet_with_a_keyboard() {
    for keyboard in [false, true] {
        let mut w = with(keyboard);
        w.tap(SEARCH);
        w.settled();
        assert!(w.hands.app.builder.search_focused);
        let mut at = |cursor: usize| {
            w.hands.app.builder.pool_cursor = cursor;
            w.settled();
            w.picture()
        };
        assert_eq!(at(0) != at(1), keyboard, "drawn where it stands");
        assert!(w.hands.app.builder.selection.is_none());
    }
}

fn said(w: &Window) -> Option<&str> {
    w.hands.shell.caption(&w.hands.app).map(|caption| caption.words.as_str())
}

/// What the pointer says of the card it rests on is not said over what a key opens there, or on the page a key turns to (B1636).
#[test]
fn a_cards_caption_is_not_said_over_what_a_key_opens() {
    let over = || {
        let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
        let (x, y) = w.hands.middle("card:main:0");
        w.hands.dispatch(Input::Moved(x, y));
        w.settled();
        assert_eq!(said(&w), Some("Select"));
        w
    };
    let opens = [("f1", false), ("k", true), ("space", false), ("i", false)];
    for (key, ctrl) in opens {
        let mut w = over();
        if key == "space" {
            w.key("right");
        }
        w.hands.dispatch(Input::Key(key, ctrl, false, false));
        w.settled();
        assert!(w.hands.app.covered(), "{key} opens nothing");
        assert_ne!(said(&w), Some("Select"), "{key}");
        w.key("escape");
        w.settled();
        assert_eq!(said(&w), Some("Select"), "{key} closed again");
    }
    for page in ["2", "7"] {
        let mut w = over();
        w.hands.dispatch(Input::Key(page, true, false, false));
        w.settled();
        assert_ne!(said(&w), Some("Select"), "page {page}");
    }
}
