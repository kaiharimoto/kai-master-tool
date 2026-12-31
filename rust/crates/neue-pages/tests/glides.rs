//! A glide of Kotlin's kai asked back on 31 December 2026: a selected card stands up out of the page (`NeueCard.kt`, `raiseState`, 180 ms).
//! It sets off from the picture that stood, ends in the one that stands without it, and asks for nothing from there on.

use neue_pages_common as common;

use common::window::Window;
use neue_core::deck::deck_groups::DeckGroup;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::motion;
use neue_pages::shell::PageId;

/// The builder with nobody at it, its deck in groups, which are away.
fn builder(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::bare(form, size, density);
    let ids: Vec<_> = w.hands.app.builder.deck.main.clone();
    let groups = &mut w.hands.app.builder.groups.groups;
    assert!(ids.len() >= 40);
    if groups.groups.is_empty() {
        for (i, name) in ["Starter", "Hand trap"].into_iter().enumerate() {
            let i = i32::try_from(i).expect("few");
            *groups = groups.upsert(DeckGroup { id: name.into(), name: name.into(), color: i, order: i });
        }
        for (i, id) in ids.iter().enumerate() {
            *groups = groups.assign_card(*id, Some(if i < 15 { "Starter" } else { "Hand trap" }), &ids, |id| id);
        }
    }
    w.hands.app.builder.groups_on = false;
    w.go(PageId::Builder);
    w.settled();
    w
}

fn moves(w: &Window) -> bool {
    w.hands.shell.wakes(&w.hands.app, w.hands.clock) == Some(i64::MIN)
}

#[test]
fn a_selected_card_stands_up_and_the_one_before_it_lies_down() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Tablet, (2560, 1600), 2.0)] {
        let select = |w: &mut Window, name: &str, still: bool| {
            motion::stand_still(still);
            let at = w.hands.middle(name);
            w.point(at);
            w.settled();
            w.click_at(at, Button::Primary);
            w.hands.lay_out();
            // Nothing under the pointer: the light and the lean are their own tests'.
            w.hands.dispatch(Input::Left);
            w.hands.lay_out();
            motion::stand_still(false);
        };
        let mut w = builder(form, size, density);
        select(&mut w, "card:main:12", false);
        assert!(moves(&w), "{form:?}: it sets off");
        // The light and the lean under the pointer settle too, in their own time.
        w.hands.wait(3_000);
        w.hands.lay_out();
        let one = w.picture();
        // The frame over the card, where no light falls: it says how far up the card is.
        let frame = |w: &Window| {
            let [left, top, right, _] = w.hands.page.whole("card:main:12").expect("a card").map(|v| v.round() as i32);
            let (middle, near) = (i32::midpoint(left, right), (20.0 * density) as i32);
            w.cut([middle, top - near, middle + 1, top + near / 4])
        };
        let mut there = builder(form, size, density);
        select(&mut there, "card:main:12", true);
        assert_eq!(frame(&there), frame(&w), "{form:?}: with nothing to move it stands at once");
        there.hands.wait(3_000);
        there.hands.lay_out();
        assert!(there.picture() == one, "{form:?}: at rest it is the picture there was without a glide");
        select(&mut w, "card:pool:1", false);
        let set_off = w.picture();
        w.hands.wait(16);
        w.hands.wait(80);
        w.hands.lay_out();
        assert!(w.picture() != set_off, "{form:?}: half way");
        w.hands.wait(3_000);
        assert!(!moves(&w), "{form:?}: and nothing is asked for from there on");
    }
}
