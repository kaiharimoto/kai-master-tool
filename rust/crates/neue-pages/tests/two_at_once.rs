//! The window's hands and keys where two things happen at once: a second button mid-drag, the palette over a dialog, a
//! press that starts on the page and ends on the chrome.

use neue_pages_common as common;

use std::rc::Rc;

use common::hands::Hands;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_words;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::shell::{Confirm, Note, PageId};

fn desk() -> Hands {
    Hands::new(Form::Desk, common::WIDTH, common::HEIGHT, 1.0)
}

fn key(h: &mut Hands, name: &'static str, ctrl: bool) {
    h.dispatch(Input::Key(name, ctrl, false, false));
}

#[test]
fn a_second_button_mid_drag_puts_the_card_down_once_and_leaves_none_in_the_air() {
    let mut h = desk();
    let (from, to) = (h.middle("card:pool:2"), h.middle("card:main:5"));
    let before = h.main();
    h.dispatch(Input::Moved(from.0, from.1));
    h.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for k in 1..=10 {
        h.clock += 16;
        let t = k as f32 / 10.0;
        h.dispatch(Input::Moved(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    assert!(h.app.builder.carry.is_some(), "a card is in the air");
    h.dispatch(Input::Pressed(to.0, to.1, Button::Secondary, false));
    h.dispatch(Input::Released(to.0, to.1, Button::Secondary));
    assert!(h.app.builder.carry.is_some(), "the button that picked it up still holds it");
    h.dispatch(Input::Released(to.0, to.1, Button::Primary));
    assert!(h.app.builder.carry.is_none(), "the card is still in the air");
    assert_eq!(h.main(), before + 1, "the card is put down once");
}

#[test]
fn the_window_losing_the_focus_puts_a_carried_card_back() {
    let mut h = desk();
    let (from, to) = (h.middle("card:pool:2"), h.middle("card:main:5"));
    let before = h.main();
    h.dispatch(Input::Moved(from.0, from.1));
    h.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    h.dispatch(Input::Moved(to.0, to.1));
    assert!(h.app.builder.carry.is_some(), "a card is in the air");
    h.dispatch(Input::Lost);
    assert!(h.app.builder.carry.is_none(), "it went back");
    // Neither a move with no button held nor the button's late release does anything.
    h.dispatch(Input::Moved(from.0, from.1));
    h.dispatch(Input::Moved(to.0, to.1));
    h.dispatch(Input::Released(to.0, to.1, Button::Primary));
    assert_eq!((h.app.builder.carry.is_none(), h.main()), (true, before));
    // Pressed and not yet moved, it is nothing's hold either.
    h.dispatch(Input::Moved(from.0, from.1));
    h.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    h.dispatch(Input::Lost);
    h.dispatch(Input::Moved(to.0, to.1));
    assert!(h.app.builder.carry.is_none(), "nothing is carried by no button");
    // Nor is the chrome's button chosen by a release after it.
    let r = h.page.press_at("shell:place").expect("where you are, in the bar");
    let at = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    let rail = |h: &Hands| h.page.press_at("rail:decks").is_some();
    h.dispatch(Input::Moved(at.0, at.1));
    let was = rail(&h);
    h.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    h.dispatch(Input::Lost);
    h.dispatch(Input::Released(at.0, at.1, Button::Primary));
    assert_eq!(rail(&h), was, "the rail is not opened");
}

#[test]
fn the_help_asked_for_over_the_help_is_one_help() {
    let mut h = desk();
    key(&mut h, "f1", false);
    assert!(h.app.dialog_open());
    key(&mut h, "k", true);
    h.typed("keyboard short");
    key(&mut h, "enter", false);
    key(&mut h, "escape", false);
    assert!(!h.app.dialog_open(), "a second help was under the first");
}

#[test]
fn the_palette_over_a_dialog_and_back_out() {
    let mut h = desk();
    h.app.run(DeskAction::Help);
    h.dispatch(Input::Left);
    key(&mut h, "k", true);
    assert!(h.app.palette.is_some());
    key(&mut h, "escape", false);
    assert!(h.app.palette.is_none() && h.app.dialog_open());
    key(&mut h, "escape", false);
    assert!(!h.app.dialog_open());
    key(&mut h, "2", true);
    assert_eq!((h.shell.page(), h.app.covered()), (PageId::Decks, false));
}

#[test]
fn a_press_that_starts_on_the_page_and_ends_on_the_chrome_chooses_nothing_there() {
    let mut h = desk();
    let from = h.middle("card:main:5");
    let r = h.page.press_at("shell:place").expect("where you are, in the bar");
    let to = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    h.dispatch(Input::Moved(from.0, from.1));
    h.dispatch(Input::Pressed(from.0, from.1, Button::Secondary, false));
    h.dispatch(Input::Moved(to.0, to.1));
    h.dispatch(Input::Released(to.0, to.1, Button::Secondary));
    assert_eq!(h.shell.take_chosen(), None);
    h.dispatch(Input::Pressed(to.0, to.1, Button::Secondary, false));
    h.dispatch(Input::Released(to.0, to.1, Button::Secondary));
    assert_eq!(h.shell.take_chosen(), None, "the right button chooses nothing on the chrome");
}

#[test]
fn a_phones_more_is_taller_than_the_phone_and_a_finger_brings_its_last_row_up() {
    for (form, width, height) in [(Form::Phone { tall: true }, 1080, 2200), (Form::Phone { tall: false }, 2200, 1080)] {
        let mut h = Hands::new(form, width, height, 2.625);
        let middle = |r: [f32; 4]| (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        let more = middle(h.page.press_at("action:more").expect("More"));
        h.tap(more);
        let foot = height as f32;
        let last = |h: &Hands| h.page.press_at("menu:more:updates").expect("its last row");
        assert!(last(&h)[3] <= foot, "{form:?}: nothing of a menu stands past the window: {:?}", last(&h));
        for _ in 0..4 {
            let x = more.0 - 200.0;
            h.drag((x, foot * 0.8), (x, foot * 0.2), 12);
        }
        let at = last(&h);
        assert!(at[3] <= foot && at[3] - at[1] > 100.0, "{form:?}: the last row is whole on the screen: {at:?}");
        h.tap(middle(at));
        assert!(h.app.menu.is_none(), "{form:?}: and is chosen by a tap");
        h.tap(more);
        let first = h.page.press_at("menu:more:undo").expect("its first row");
        assert!(first[1] >= 0.0 && first[3] - first[1] > 100.0, "{form:?}: opened again, it is at its top: {first:?}");
    }
}

#[test]
fn a_dialog_opens_at_its_top_whatever_the_last_one_was_left_at() {
    let mut h = desk();
    for title in ["One", "Another"] {
        h.app.open_dialog(Confirm {
            title: title.into(),
            words: "A line. ".repeat(600),
            does: "Do it".into(),
            width: 384.0,
            deed: Rc::new(|_| ()),
        });
        h.lay_out();
        assert_eq!(h.app.scrolled("scroll:dialog:0"), 0, "{title}");
        h.dispatch(Input::Moved(common::WIDTH as f32 / 2.0, common::HEIGHT as f32 / 2.0));
        h.app.scrolls.insert("scroll:dialog:0".into(), 40.0);
        if title == "One" {
            key(&mut h, "escape", false);
            assert!(!h.app.dialog_open());
        }
    }
}

#[test]
fn the_note_of_gestures_leaves_the_builder_under_a_finger() {
    for (form, width, height, density) in [
        (Form::Phone { tall: true }, 1080, 2200, 2.625),
        (Form::Phone { tall: false }, 2200, 1080, 2.625),
        (Form::Tablet, 2560, 1500, 2.0),
    ] {
        let mut h = Hands::new(form, width, height, density);
        h.app.notes.say(Note::new(desk_words::TOUCH_INTRO).with("All gestures", |_| ()).lasting(12_000));
        h.lay_out();
        for name in ["card:pool:0", "card:main:2", "card:main:30", "field:search"] {
            let at = h.middle(name);
            let over = h.page.pressed(at.0, at.1).map(|(press, _)| press.name.clone());
            // The search is something to press itself.
            assert_eq!(over.filter(|over| over != name), None, "{form:?}: the note is over {name}");
        }
    }
}
