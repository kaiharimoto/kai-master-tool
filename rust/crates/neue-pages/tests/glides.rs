//! The two of Kotlin's glides kai asked back on 31 December 2026: the gaps between the groups open and shut (`DeckColumn.kt`, `crack`, 320 ms),
//! and a selected card stands up out of the page (`NeueCard.kt`, `raiseState`, 180 ms). Each sets off from the picture that stood, ends in the one that
//! stands without it, and asks for nothing from there on.

use neue_pages_common as common;

use common::window::Window;
use neue_core::deck::deck_groups::DeckGroup;
use neue_pages::builder::{Arrangement, Form};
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

/// Frames at sixty a second until none is asked for, and what `reads` of each.
fn frames<T>(w: &mut Window, reads: impl Fn(&mut Window) -> T) -> Vec<T> {
    let mut out = vec![reads(w)];
    while moves(w) {
        w.hands.wait(16);
        w.hands.lay_out();
        out.push(reads(w));
        assert!(out.len() < 60, "it never rests");
    }
    out
}

/// How far apart the first and the last card of the Main Deck's first row stand, and how wide one is.
fn row(w: &mut Window) -> (f32, f32) {
    let at = |name: &str| w.hands.page.whole(name).unwrap_or_else(|| panic!("no {name}"));
    let (first, last) = (at("card:main:0"), at("card:main:9"));
    (last[0] - first[0], first[2] - first[0])
}

#[test]
fn the_groups_gaps_glide_open_and_shut() {
    for (form, size, density) in [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
    ] {
        for how in [Arrangement::AsIs, Arrangement::Fitted, Arrangement::Separate] {
            let mut w = builder(form, size, density);
            w.hands.app.builder.prefs.arrangement = how;
            w.hands.lay_out();
            w.settled();
            let shut = w.picture();
            w.hands.app.builder.set_groups(true);
            w.hands.lay_out();
            assert!(moves(&w), "{form:?} {how:?}: it sets off");
            let widths = frames(&mut w, |w| row(w).1);
            assert!((15..=30).contains(&widths.len()), "{form:?} {how:?}: {} frames in 320 ms", widths.len());
            w.settled();
            let open = w.picture();
            assert_ne!(neue_specimen::picture::sha256(&open), neue_specimen::picture::sha256(&shut));
            // Where it rests is where it is with nothing to move.
            let mut there = builder(form, size, density);
            there.hands.app.builder.prefs.arrangement = how;
            motion::stand_still(true);
            there.hands.app.builder.set_groups(true);
            there.hands.lay_out();
            motion::stand_still(false);
            there.settled();
            assert!(!moves(&there));
            assert!(there.picture() == open, "{form:?} {how:?}: open");

            w.hands.app.builder.set_groups(false);
            w.hands.lay_out();
            let back = frames(&mut w, |w| row(w).1);
            assert!(back.len() >= 15, "{form:?} {how:?}: {back:?}");
            w.settled();
            assert!(w.picture() == shut, "{form:?} {how:?}: shut again");
        }
    }
}

/// Half way the cards are between where they stood and where they will.
#[test]
fn half_way_the_gaps_are_half_open() {
    let mut w = builder(Form::Desk, (1920, 1080), 1.0);
    // In bands the cards stand in other rows from the first frame, as in Kotlin, and the gaps alone glide.
    w.hands.app.builder.prefs.arrangement = Arrangement::AsIs;
    w.hands.lay_out();
    let shut = row(&mut w);
    w.hands.app.builder.set_groups(true);
    w.hands.lay_out();
    assert_eq!(row(&mut w), shut, "it sets off from where it was");
    w.hands.wait(16);
    w.hands.wait(160);
    w.hands.lay_out();
    let half = row(&mut w);
    let open = *frames(&mut w, row).last().expect("some");
    assert!(
        shut.1 > half.1 && half.1 > open.1,
        "the wider the gaps, the smaller the cards: {shut:?} {half:?} {open:?}"
    );
    // A page left on the way is come back to with the gaps open.
    w.hands.app.builder.set_groups(false);
    w.hands.lay_out();
    w.hands.wait(32);
    w.go(PageId::Decks);
    w.go(PageId::Builder);
    assert_eq!(row(&mut w), shut);
    assert!(!w.hands.shell.moves_something(&w.hands.app));
}

/// What closes on the pieces it had lets go of them for a card that went.
#[test]
fn a_card_taken_out_on_the_way_leaves_the_deck_plain_and_whole() {
    let mut w = builder(Form::Desk, (1920, 1080), 1.0);
    w.hands.app.builder.prefs.arrangement = Arrangement::Fitted;
    w.hands.app.builder.set_groups(true);
    w.hands.lay_out();
    frames(&mut w, |_| ());
    w.hands.app.builder.set_groups(false);
    w.hands.lay_out();
    w.hands.wait(64);
    w.hands.app.builder.deck.main.pop();
    w.hands.lay_out();
    let last = w.hands.app.builder.deck.main.len() - 1;
    let there = |w: &Window, at: usize| w.hands.page.whole(&format!("card:main:{at}")).is_some();
    assert!(there(&w, last) && !there(&w, last + 1));
    frames(&mut w, |_| ());
    let mut plain = builder(Form::Desk, (1920, 1080), 1.0);
    plain.hands.app.builder.deck.main.pop();
    plain.hands.lay_out();
    assert_eq!(row(&mut w), row(&mut plain));
}

/// The groups' lines are as faint as the gaps they stand in are narrow (`alphaOf`).
#[test]
fn the_groups_lines_come_with_their_gaps() {
    let mut w = builder(Form::Desk, (1920, 1080), 1.0);
    // Beside the first card, where its group's line stands.
    let beside = |w: &Window| {
        let [left, top, _, bottom] = w.hands.page.whole("card:main:0").expect("a card").map(|v| v.round() as i32);
        let middle = i32::midpoint(top, bottom);
        w.cut([left - 2, middle, left - 1, middle + 1])
    };
    let shut = beside(&w);
    w.hands.app.builder.set_groups(true);
    w.hands.lay_out();
    w.hands.wait(16);
    w.hands.wait(64);
    w.hands.lay_out();
    let half = beside(&w);
    frames(&mut w, |_| ());
    let open = beside(&w);
    assert!(shut != half && half != open && shut != open, "{shut:?} {half:?} {open:?}");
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
