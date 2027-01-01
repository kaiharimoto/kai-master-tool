//! The deck leans under the pointer, a pressed card rises, and a carried one tilts as it goes: painted again and never laid
//! out, for as many frames as it takes and not one more.

use neue_pages_common as common;

use common::hands::Hands;
use neue_kit::grounds;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;

fn desk() -> Hands {
    Hands::new(Form::Desk, 1920, 1080, 1.0)
}

/// What is painted now, a byte a channel.
fn painted(hands: &mut Hands) -> Vec<u8> {
    let info =
        skia_safe::ImageInfo::new(hands.size, skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    grounds::page(surface.canvas(), hands.kit.colors.paper, None);
    hands.page.paint(surface.canvas());
    surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
}

/// Frames until the page asks for none: how many there were, and whether any laid the page out again.
fn run(hands: &mut Hands) -> (usize, bool) {
    let mut laid = false;
    for frames in 0..1_000 {
        if hands.shell.wakes(&hands.app, hands.clock).is_none_or(|at| at > hands.clock) {
            return (frames, laid);
        }
        hands.clock += 16;
        laid |= hands.dispatch(Input::Tick).redraw;
    }
    panic!("it never came to rest");
}

#[test]
fn the_deck_leans_under_the_pointer_and_lies_flat_once_it_has_gone() {
    let mut hands = desk();
    let rest = painted(&mut hands);
    assert_eq!(run(&mut hands).0, 0, "at rest it asks for no frame");
    let (x, y) = hands.middle("card:main:13");
    hands.dispatch(Input::Moved(x + 30.0, y));
    let hovered = painted(&mut hands);
    let (frames, laid) = run(&mut hands);
    assert!(frames > 5 && !laid, "{frames} frames, laid out again: {laid}");
    let leaning = painted(&mut hands);
    assert_ne!(leaning, hovered);
    assert_eq!(run(&mut hands).0, 0, "and sleeps under a pointer that rests");
    assert_eq!(painted(&mut hands), leaning);
    hands.dispatch(Input::Left);
    let (frames, laid) = run(&mut hands);
    assert!(frames > 5 && !laid);
    hands.lay_out();
    assert_eq!(painted(&mut hands), rest, "not a pixel of it is left");
}

#[test]
fn what_leans_is_pressed_where_it_is_laid_out() {
    let mut hands = desk();
    let before = hands.rect("card:main:13");
    let (x, y) = hands.middle("card:main:13");
    hands.dispatch(Input::Moved(x + 30.0, y));
    run(&mut hands);
    hands.lay_out();
    let apart = hands.rect("card:main:13").into_iter().zip(before).map(|(a, b)| (a - b).abs());
    assert!(apart.fold(0.0, f32::max) < f32::EPSILON);
}

#[test]
fn off_the_deck_and_under_a_dialog_nothing_leans() {
    let mut hands = desk();
    let (x, y) = hands.middle("card:pool:1");
    hands.dispatch(Input::Moved(x, y));
    assert_eq!(run(&mut hands).0, 0, "the pool's cards lie flat");
    let (x, y) = hands.middle("card:main:13");
    hands.dispatch(Input::Moved(x, y));
    run(&mut hands);
    hands.dispatch(Input::Key("f", true, true, false));
    hands.dispatch(Input::Moved(x + 5.0, y));
    assert!(run(&mut hands).0 > 0, "it lies down");
    hands.dispatch(Input::Moved(x + 9.0, y));
    assert_eq!(run(&mut hands).0, 0);
}

#[test]
fn a_pressed_card_rises_as_its_hold_runs_and_settles_once_let_go() {
    let mut hands = desk();
    let (x, y) = hands.middle("card:pool:1");
    hands.dispatch(Input::Moved(x, y));
    hands.lay_out();
    let rest = painted(&mut hands);
    hands.dispatch(Input::Pressed(x, y, Button::Secondary, false));
    for _ in 0..12 {
        hands.clock += 16;
        assert!(!hands.dispatch(Input::Tick).redraw);
    }
    assert_ne!(painted(&mut hands), rest, "it has come up");
    // Shift, so the lift adds to the Side Deck, which is full: nothing but the card moves.
    hands.dispatch(Input::Left);
    let mut hands = desk();
    hands.dispatch(Input::Moved(x, y));
    let click = |hands: &mut Hands| {
        hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
        hands.clock += 40;
        hands.dispatch(Input::Released(x, y, Button::Primary));
        run(hands).0
    };
    let stood_up = click(&mut hands);
    assert!((12..=15).contains(&stood_up), "the first selects it, and it stands up over 180 ms: {stood_up}");
    hands.clock += 1_000;
    assert!(click(&mut hands) < 12, "a click's rise is gone in an eighth of a second");
}

#[test]
fn a_carried_card_tilts_as_it_goes_and_hangs_still_where_it_is_held() {
    let mut hands = desk();
    let from = hands.middle("card:main:13");
    hands.dispatch(Input::Moved(from.0, from.1));
    run(&mut hands);
    hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for step in 1..=5_u8 {
        hands.clock += 16;
        hands.dispatch(Input::Moved(from.0 + f32::from(step) * 60.0, from.1));
        hands.dispatch(Input::Tick);
    }
    assert!(hands.app.builder.carry.is_some());
    let going = painted(&mut hands);
    let (frames, laid) = run(&mut hands);
    assert!(frames > 3 && !laid, "{frames} {laid}");
    let held = painted(&mut hands);
    assert_ne!(going, held, "it hangs straight once it has caught up");
    assert_eq!(run(&mut hands).0, 0, "and asks for nothing while it is held still");
    let at = (from.0 + 300.0, from.1);
    hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    hands.dispatch(Input::Left);
    run(&mut hands);
    assert!(hands.app.builder.carry.is_none());
}

#[test]
fn a_finger_on_the_deck_leans_it_until_it_lifts() {
    let mut hands = Hands::new(Form::Tablet, 1280, 800, 1.0);
    let at = hands.middle("card:main:13");
    hands.finger(0, FingerPhase::Down, at);
    assert!(hands.shell.wakes(&hands.app, hands.clock).is_some_and(|at| at == i64::MIN));
    hands.clock += 40;
    hands.finger(0, FingerPhase::Up, at);
    run(&mut hands);
    hands.clock += 10_000;
    assert_eq!(run(&mut hands).0, 0);
}

#[test]
fn where_materials_motion_is_off_the_cards_lie_still_too() {
    let mut hands = desk();
    hands.app.update_settings(|s| {
        s.look = Some("material".to_string());
        s.material_motion = false;
    });
    hands.dispatch(Input::Tick);
    let (x, y) = hands.middle("card:main:13");
    hands.dispatch(Input::Moved(x + 30.0, y));
    assert_eq!(run(&mut hands).0, 0);
    hands.app.update_settings(|s| s.material_motion = true);
    hands.dispatch(Input::Tick);
    hands.dispatch(Input::Moved(x + 20.0, y));
    assert!(run(&mut hands).0 > 5);
}

#[test]
fn a_page_turned_by_a_key_leaves_nothing_under_the_pointer() {
    let mut hands = desk();
    let (x, y) = hands.middle("card:main:13");
    hands.dispatch(Input::Moved(x + 30.0, y));
    run(&mut hands);
    assert!(hands.app.desk.caption.is_some() && hands.app.builder.hovered.is_some());
    hands.dispatch(Input::Key("2", true, false, false));
    assert!(hands.app.desk.caption.is_none() && hands.app.builder.hovered.is_none());
    hands.dispatch(Input::Key("1", true, false, false));
    assert_eq!(run(&mut hands).0, 0, "and it comes back flat");
}
