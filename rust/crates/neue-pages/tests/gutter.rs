//! A long list held by its right edge (B1556): `Scrollbars.skiko.kt`'s gutter, which only a mouse has.

use neue_pages_common as common;

use common::window::Window;
use neue_pages::builder::{Form, POOL_WHEEL};
use neue_pages::desk::{Button, Input};
use neue_pages::shell::PageId;

/// The middle of the edge of the box called `name`, `dp` in from its right.
fn edge(w: &Window, name: &str, dp: f32) -> (f32, f32) {
    let all = w.hands.page.targets(name);
    let r = all.iter().find(|(own, _)| own == name).unwrap_or_else(|| panic!("no {name}")).1;
    (r[2] - dp, f32::midpoint(r[1], r[3]))
}

fn caption(w: &Window) -> Option<String> {
    w.hands.shell.caption(&w.hands.app).map(|told| told.words.clone())
}

fn dragged(w: &mut Window, from: (f32, f32), by: f32) {
    w.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for part in 1..=4_u8 {
        w.hands.dispatch(Input::Moved(from.0, from.1 + by * f32::from(part) / 4.0));
        w.hands.lay_out();
    }
}

fn let_go(w: &mut Window, at: (f32, f32)) {
    w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    w.hands.lay_out();
}

#[test]
fn a_long_list_is_moved_by_a_drag_in_the_last_of_its_width() {
    let list = "scroll:settings:detail";
    let mut w = Window::over(Form::Desk, (1366, 360), 1.0, PageId::Settings);
    let (_, most) = w.hands.page.scroll(list).expect("it scrolls");
    assert!(most > 100, "{most}");
    let at = edge(&w, list, 4.0);
    w.point(at);
    assert_eq!(caption(&w).as_deref(), Some("Scroll"));
    dragged(&mut w, at, 60.0);
    let (now, _) = w.hands.page.scroll(list).expect("it scrolls");
    assert!(now > 60 && now < most, "further than the hand, for the list is longer than its room: {now} of {most}");
    // Past its end and back is where the hand is, and not as far short as it went past.
    w.hands.dispatch(Input::Moved(at.0, at.1 + 9_000.0));
    w.hands.lay_out();
    assert_eq!(w.hands.page.scroll(list), Some((most, most)));
    // Off its edge it is held as before, until it is let go of.
    w.hands.dispatch(Input::Moved(at.0 - 300.0, at.1 + 60.0));
    w.hands.lay_out();
    assert_eq!(w.hands.page.scroll(list), Some((now, most)));
    let_go(&mut w, (at.0 - 300.0, at.1 + 60.0));
    w.hands.dispatch(Input::Moved(at.0 - 300.0, at.1));
    w.hands.lay_out();
    assert_eq!(w.hands.page.scroll(list), Some((now, most)));
    // Beside it nothing is held.
    w.point(edge(&w, list, 9.0));
    assert_ne!(caption(&w).as_deref(), Some("Scroll"));
}

#[test]
fn the_pools_cards_are_moved_so_and_none_is_picked_out() {
    let mut w = Window::over(Form::Desk, (1366, 768), 1.0, PageId::Builder);
    w.hands.app.builder.prefs.pool_columns = 1;
    w.hands.lay_out();
    let at = edge(&w, POOL_WHEEL, 3.0);
    w.point(at);
    assert_eq!(caption(&w).as_deref(), Some("Scroll"));
    assert!(w.hands.app.builder.hovered.is_none(), "the card under it is not read");
    let (picked, was) = (w.hands.app.builder.selection, w.hands.app.builder.pool_scroll);
    dragged(&mut w, at, 80.0);
    let_go(&mut w, (at.0, at.1 + 80.0));
    assert_ne!(w.hands.app.builder.pool_scroll, was);
    assert!(w.hands.app.builder.selection == picked && w.hands.app.builder.carry.is_none());
}

#[test]
fn a_finger_has_none_and_a_list_with_no_way_to_go_has_none() {
    let mut w = Window::over(Form::Tablet, (1366, 360), 1.0, PageId::Settings);
    assert!(w.hands.page.scroll("scroll:settings:detail").is_some_and(|(_, most)| most > 0));
    let at = edge(&w, "scroll:settings:detail", 4.0);
    w.point(at);
    assert_ne!(caption(&w).as_deref(), Some("Scroll"));
    dragged(&mut w, at, 60.0);
    assert_eq!(w.hands.page.scroll("scroll:settings:detail").expect("it scrolls").0, 0, "nor a mouse there");
    let mut w = Window::over(Form::Desk, (1366, 9_000), 1.0, PageId::Settings);
    let at = edge(&w, "scroll:settings:detail", 4.0);
    w.point(at);
    assert_ne!(caption(&w).as_deref(), Some("Scroll"));
}

/// The wheel turns the pool's cards with the pointer on their edge as beside it.
#[test]
fn the_wheel_turns_the_pool_from_its_edge_too() {
    use neue_pages::desk::{Wheel, WheelSystem};
    for dp in [30.0, 3.0] {
        let mut w = Window::over(Form::Desk, (1366, 768), 1.0, PageId::Builder);
        w.hands.app.builder.prefs.pool_columns = 1;
        w.hands.lay_out();
        let at = edge(&w, POOL_WHEEL, dp);
        w.point(at);
        let was = w.hands.app.builder.pool_scroll;
        w.hands.dispatch(Input::Wheel(Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 1.0 }));
        assert_ne!(w.hands.app.builder.pool_scroll, was, "{dp} dp in");
    }
}
