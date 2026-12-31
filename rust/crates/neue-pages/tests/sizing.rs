//! The wheel over the deck in the window: the cards close on the size it gave them, frame by frame, and rest there.

use neue_pages_common as common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::deck_zoom;
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::PageId;

fn wheel(window: &mut Window, notches: f32) {
    window.hands.dispatch(Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 3.0 }));
}

/// How far apart the first two cards stand, in halves of a pixel.
fn card(window: &mut Window) -> i32 {
    window.hands.lay_out();
    ((window.hands.middle("card:main:1").0 - window.hands.middle("card:main:0").0) * 2.0).round() as i32
}

fn builder() -> Window {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.go(PageId::Builder);
    let first = window.hands.middle("card:main:0");
    window.point(first);
    window.settled();
    window
}

#[test]
fn the_deck_glides_to_the_size_the_wheel_gave_it_and_rests() {
    let mut window = builder();
    assert!(!window.hands.shell.moves_something(&window.hands.app));
    let whole = card(&mut window);
    wheel(&mut window, 3.0);
    let chosen = window.hands.app.builder.prefs.deck_zoom;
    assert_eq!(chosen.to_bits(), deck_zoom::wheel(1.0, 3.0).to_bits(), "what is kept is where it is going");
    assert_eq!(card(&mut window), whole, "it sets off from where it was");
    let mut widths = vec![whole];
    while window.hands.shell.moves_something(&window.hands.app) {
        window.hands.wait(16);
        widths.push(card(&mut window));
        assert!(widths.len() < 40, "it never rests");
    }
    assert!(widths.is_sorted_by(|a, b| a >= b), "{widths:?}");
    let steps = widths.windows(2).filter(|two| two[0] > two[1]).count();
    assert!(steps >= 5, "{widths:?}");
    assert_eq!(window.hands.app.builder.prefs.deck_zoom.to_bits(), chosen.to_bits());
    // At rest it is as a deck of that size is when it is opened, and no frame is asked for.
    let rests = card(&mut window);
    let mut opened = Window::bare(Form::Desk, (1920, 1080), 1.0);
    opened.hands.app.builder.prefs.deck_zoom = chosen;
    opened.go(PageId::Builder);
    assert_eq!(card(&mut opened), rests);
    // The light on the card under the pointer settles in its own time.
    window.hands.wait(2_000);
    assert_ne!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), Some(i64::MIN));

    // A turn that changes nothing sets nothing off.
    wheel(&mut window, -9.0);
    wheel(&mut window, -9.0);
    window.hands.wait(1_000);
    assert_eq!(card(&mut window), whole);
    wheel(&mut window, -1.0);
    assert!(!window.hands.shell.moves_something(&window.hands.app));
}

#[test]
fn a_page_left_on_the_way_is_come_back_to_at_the_size_chosen() {
    let mut window = builder();
    let whole = card(&mut window);
    wheel(&mut window, 3.0);
    window.hands.wait(32);
    window.go(PageId::Format);
    assert!(!window.hands.shell.moves_something(&window.hands.app), "nothing of it moves on another page");
    window.go(PageId::Builder);
    assert!(!window.hands.shell.moves_something(&window.hands.app));
    let there = card(&mut window);
    window.hands.wait(1_000);
    assert!(there < whole && card(&mut window) == there);
}

#[test]
fn two_fingers_on_the_way_take_the_deck_as_it_is_drawn() {
    let mut window = Window::bare(Form::Tablet, (1920, 1080), 1.0);
    window.go(PageId::Builder);
    let (x, y) = window.hands.middle("card:main:15");
    window.point((x, y));
    wheel(&mut window, 3.0);
    window.hands.wait(16);
    let shown = deck_zoom::approach(1.0, window.hands.app.builder.prefs.deck_zoom, 16.0);
    let mut fingers = |phase, apart: f32| {
        window.hands.finger(0, phase, (x - apart, y));
        window.hands.finger(1, phase, (x + apart, y));
    };
    fingers(FingerPhase::Down, 150.0);
    fingers(FingerPhase::Moved, 120.0);
    let sized = window.hands.app.builder.prefs.deck_zoom;
    assert!((sized - shown * 0.8).abs() < 1e-3, "{sized} of {shown}");
    let there = card(&mut window);
    assert!(!window.hands.shell.moves_something(&window.hands.app), "the fingers are the size");
    window.hands.wait(1_000);
    assert_eq!(card(&mut window), there);
}

#[test]
fn it_rests_with_something_opened_over_the_deck_on_the_way() {
    for action in [DeskAction::Help, DeskAction::Palette, DeskAction::Zen] {
        let mut window = builder();
        wheel(&mut window, 3.0);
        window.hands.wait(16);
        assert!(window.hands.shell.moves_something(&window.hands.app));
        window.hands.dispatch(Input::Chosen(action));
        window.hands.wait(2_000);
        assert!(!window.hands.shell.moves_something(&window.hands.app), "{action:?}");
        if action != DeskAction::Zen {
            assert_ne!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), Some(i64::MIN), "{action:?}");
        }
    }
}
