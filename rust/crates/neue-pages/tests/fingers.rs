//! A finger on the builder (`neue_pages::fingers`), played on the made-up scene as a touch screen hands it over: the
//! taps, holds, drags and pinches of `DeskTouch`'s table, against the page as it is drawn.

mod common;

use neue_core::input::desk_touch;
use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Placed, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{self, BuilderState, Form, Frame, Selection};
use neue_pages::desk::{Desk, Input, Outcome, View};
use neue_pages::faces::Faces;
use neue_pages::fingers::{Finger, FingerPhase};

/// The builder in a window, with a clock kept by hand and touched by fingers.
struct Hands {
    state: BuilderState,
    faces: Faces,
    desk: Desk,
    kit: Kit,
    size: (i32, i32),
    page: Placed,
    frame: Frame,
    clock: i64,
}

impl Hands {
    /// The scene at `width` × `height` pixels and `density`, as `form`.
    fn new(form: Form, width: i32, height: i32, density: f32) -> Self {
        let (mut state, faces) = common::scene();
        state.form = form;
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), density);
        let page = measure(&builder::page(&kit, &state, &faces, width, height), Constraints::fixed(width, height));
        let frame = Frame::of(&state, width, height, density);
        Hands { state, faces, desk: Desk::new(), kit, size: (width, height), page, frame, clock: 1_000 }.laid()
    }

    fn laid(mut self) -> Self {
        self.lay_out();
        self
    }

    fn lay_out(&mut self) {
        let (width, height) = self.size;
        self.page = measure(
            &builder::page(&self.kit, &self.state, &self.faces, width, height),
            Constraints::fixed(width, height),
        );
        self.frame = Frame::of(&self.state, width, height, self.kit.density);
    }

    fn dispatch(&mut self, input: Input<'_>) -> Outcome {
        let outcome =
            self.desk.dispatch(&mut self.state, &View { page: &self.page, frame: &self.frame }, input, self.clock);
        if outcome.redraw {
            self.lay_out();
        }
        outcome
    }

    fn finger(&mut self, id: i32, phase: FingerPhase, (x, y): (f32, f32)) -> Outcome {
        let time = self.clock;
        self.dispatch(Input::Finger(Finger { id, phase, x, y, time }))
    }

    /// Time passing, a tick at a time as a window keeps it.
    fn wait(&mut self, ms: i64) {
        let end = self.clock + ms;
        while self.clock < end {
            self.clock = (self.clock + 50).min(end);
            self.dispatch(Input::Tick);
        }
    }

    fn tap(&mut self, at: (f32, f32)) {
        self.finger(0, FingerPhase::Down, at);
        self.clock += 40;
        self.finger(0, FingerPhase::Up, at);
    }

    /// A double-tap: two taps, the second 120 ms after the first lifts.
    fn double_tap(&mut self, first: (f32, f32), second: (f32, f32)) {
        self.tap(first);
        self.clock += 120;
        self.tap(second);
    }

    /// A finger from `from` to `to` in `steps` moves 16 ms apart, then lifted.
    fn drag(&mut self, from: (f32, f32), to: (f32, f32), steps: i32) {
        self.finger(0, FingerPhase::Down, from);
        for i in 1..=steps {
            self.clock += 16;
            let t = i as f32 / steps as f32;
            self.finger(0, FingerPhase::Moved, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
        }
        self.clock += 16;
        self.finger(0, FingerPhase::Up, to);
    }

    /// The middle of the box named `name`.
    fn middle(&self, name: &str) -> (f32, f32) {
        let r = self.rect(name);
        (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
    }

    fn rect(&self, name: &str) -> [f32; 4] {
        self.page
            .targets(name)
            .into_iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("{name} is not on the page"))
            .1
    }

    fn main(&self) -> usize {
        self.state.deck.main.len()
    }

    fn total(&self) -> usize {
        self.state.deck.total_cards()
    }
}

/// The desk's page at the studio's size, held by a finger: what a tablet's finger does on it is the same rule.
fn tablet() -> Hands {
    Hands::new(Form::Tablet, common::WIDTH, common::HEIGHT, 1.0)
}

#[test]
fn a_tap_selects_and_adds_nothing() {
    let mut hands = tablet();
    let before = hands.total();
    let at = hands.middle("card:pool:2");
    hands.tap(at);
    let id = hands.state.results().0[2].id;
    assert_eq!(hands.state.selection, Some(Selection::InPool(id, 2)));
    assert_eq!(hands.total(), before);
    // On the deck, the same.
    let at = hands.middle("card:main:5");
    hands.clock += 1_000;
    hands.tap(at);
    let id = hands.state.deck.main[5];
    assert_eq!(hands.state.selection, Some(Selection::InDeck(id, DeckSection::Main, 5)));
    assert_eq!(hands.total(), before);
}

#[test]
fn a_double_tap_on_the_pool_adds_and_each_further_tap_adds_again() {
    let mut hands = tablet();
    // A card of which the deck holds none: the scene's first cards are in it three times.
    let row = (0..hands.state.results().0.len())
        .find(|&row| {
            let card = hands.state.results().0[row].clone();
            hands.state.copies_in_deck(&card) == 0 && hands.page.targets(&format!("card:pool:{row}")).len() == 1
        })
        .expect("a card the deck does not hold, in view");
    let card = hands.state.results().0[row].clone();
    let name = format!("card:pool:{row}");
    let at = hands.middle(&name);
    let before = hands.total();
    hands.double_tap(at, at);
    assert_eq!(hands.total(), before + 1, "the double-tap adds a copy");
    hands.clock += 120;
    hands.tap(at);
    assert_eq!(hands.total(), before + 2, "a third tap soon after adds again, to the first card");
    assert_eq!(hands.state.copies_in_deck(&card), 2);
    // The deck grew, so its cards and the pool's are smaller now: the card is found again where it is drawn. A second
    // tap 20 px off its first is still the first card's.
    hands.clock += 1_000;
    let at = hands.middle(&name);
    hands.double_tap(at, (at.0 - 20.0, at.1));
    assert_eq!(hands.state.copies_in_deck(&card), 3, "the first card's double-tap, 20 px off");
}

#[test]
fn a_double_tap_on_the_deck_removes_that_copy_and_a_second_tap_in_a_gap_is_still_the_first_card_s() {
    let mut hands = tablet();
    let before = hands.main();
    let at = hands.middle("card:main:12");
    let id = hands.state.deck.main[12];
    let copies = hands.state.deck.main.iter().filter(|c| **c == id).count();
    hands.double_tap(at, at);
    assert_eq!(hands.main(), before - 1);
    assert_eq!(hands.state.deck.main.iter().filter(|c| **c == id).count(), copies - 1);
    // The second tap in the paper beside a card, 8 px from the first tap near the card's edge: the first card's
    // double-tap (`gapTaps`). The section's cards stand a hair apart, or flush with paper over and under them.
    hands.clock += 1_000;
    let cards = hands.page.targets("card:main:");
    let pane = hands.rect("pane:main");
    let in_gap = |p: (f32, f32)| {
        p.0 >= pane[0]
            && p.0 < pane[2]
            && p.1 >= pane[1]
            && p.1 < pane[3]
            && cards.iter().all(|(_, r)| !(p.0 >= r[0] && p.0 < r[2] && p.1 >= r[1] && p.1 < r[3]))
    };
    let (first, gap) = cards
        .iter()
        .flat_map(|(_, r)| {
            let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
            [
                ((r[2] - 3.0, y), (r[2] + 5.0, y)),
                ((r[0] + 3.0, y), (r[0] - 5.0, y)),
                ((x, r[3] - 3.0), (x, r[3] + 5.0)),
                ((x, r[1] + 3.0), (x, r[1] - 5.0)),
            ]
        })
        .find(|(_, gap)| in_gap(*gap))
        .expect("paper in the section beside a card");
    hands.double_tap(first, gap);
    assert_eq!(hands.main(), before - 2, "a double-tap whose second tap fell in the gap");
    // A first tap in a gap is nobody's double-tap; but the burst counts it, so a tap on a card soon after and near it is
    // that card's own double-tap, as Kotlin's `touch` falls back to the card when no card began the burst
    // (`CardPointer.kt`: `(taps.anchor ?: { … })(DOUBLE_TAP)`; `NEUE.md` §1b says a gap's first tap "starts nothing").
    hands.clock += 1_000;
    let before = hands.main();
    hands.double_tap(gap, first);
    assert_eq!(hands.main(), before - 1, "a tap in the gap, then one on a card");
}

#[test]
fn a_hold_opens_the_card_and_on_a_phone_only_as_the_finger_lifts() {
    let mut hands = tablet();
    let at = hands.middle("card:main:0");
    hands.finger(0, FingerPhase::Down, at);
    hands.wait(desk_touch::hold_ms(400) + 50);
    assert_eq!(hands.desk.viewing, Some(hands.state.deck.main[0]), "held, the card opens at once on a tablet");
    hands.finger(0, FingerPhase::Up, at);

    let mut phone = Hands::new(Form::Phone { tall: false }, common::WIDTH, common::HEIGHT, 1.0);
    let at = phone.middle("card:main:0");
    phone.finger(0, FingerPhase::Down, at);
    phone.wait(desk_touch::hold_ms(400) + 50);
    assert_eq!(phone.desk.viewing, None, "a phone waits for the lift");
    phone.finger(0, FingerPhase::Up, at);
    assert_eq!(phone.desk.viewing, Some(phone.state.deck.main[0]));
}

#[test]
fn on_a_phone_a_tap_opens_the_card_once_no_second_tap_follows() {
    let mut phone = Hands::new(Form::Phone { tall: false }, common::WIDTH, common::HEIGHT, 1.0);
    let at = phone.middle("card:main:0");
    phone.tap(at);
    assert_eq!(phone.desk.viewing, None);
    phone.wait(desk_touch::PHONE_VIEW_MS + 50);
    assert_eq!(phone.desk.viewing, Some(phone.state.deck.main[0]));
    // A double-tap removes, and opens nothing.
    phone.desk.viewing = None;
    phone.clock += 1_000;
    let before = phone.main();
    phone.double_tap(at, at);
    phone.wait(desk_touch::PHONE_VIEW_MS * 3);
    assert_eq!((phone.main(), phone.desk.viewing), (before - 1, None));
}

#[test]
fn a_drag_across_carries_a_pool_card_above_the_finger_onto_the_deck() {
    let mut hands = tablet();
    let row = 5;
    let card = hands.state.results().0[row].clone();
    let copies = hands.state.copies_in_deck(&card);
    assert!(hands.state.remaining(&card) > 0);
    let from = hands.middle(&format!("card:pool:{row}"));
    let to = hands.middle("card:main:15");
    // Down, then across, and held over the deck: the card is in the air, drawn above the finger.
    hands.finger(0, FingerPhase::Down, from);
    for i in 1..=10 {
        hands.clock += 16;
        let t = i as f32 / 10.0;
        hands.finger(0, FingerPhase::Moved, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    let carry = hands.state.carry.as_ref().expect("the card is carried");
    assert!(carry.finger);
    let drawn = carry.drawn(to, hands.kit.density);
    assert!(drawn.top + drawn.height <= to.1 - 12.0 + 0.01, "its bottom 12 dp over the fingertip");
    assert!(drawn.width >= 64.0, "at least 64 dp wide");
    hands.clock += 16;
    hands.finger(0, FingerPhase::Up, to);
    assert!(hands.state.carry.is_none());
    assert_eq!(hands.state.copies_in_deck(&card), copies + 1, "it lands where it is drawn, in the deck");
}

#[test]
fn a_drag_along_the_pool_scrolls_it_and_picks_nothing_up() {
    let mut hands = tablet();
    let from = hands.middle("card:pool:6");
    let before = hands.state.pool_scroll;
    let total = hands.total();
    hands.drag(from, (from.0, from.1 - 300.0), 12);
    assert!(hands.state.carry.is_none());
    assert_eq!(hands.total(), total);
    assert!(
        hands.state.pool_scroll.first > before.first || hands.state.pool_scroll.offset > before.offset,
        "it scrolled"
    );
}

#[test]
fn a_deck_card_dragged_onto_the_pool_leaves_the_deck_and_a_second_finger_sends_it_home() {
    let mut hands = tablet();
    let before = hands.main();
    let from = hands.middle("card:main:20");
    let to = hands.middle("card:pool:6");
    hands.drag(from, (to.0, to.1 + 40.0), 16);
    assert_eq!(hands.main(), before - 1, "let go over the pool, the copy leaves the deck");

    let before = hands.total();
    let from = hands.middle("card:main:20");
    hands.finger(0, FingerPhase::Down, from);
    for i in 1..=8 {
        hands.clock += 16;
        hands.finger(0, FingerPhase::Moved, (from.0 + 20.0 * i as f32, from.1 + 20.0 * i as f32));
    }
    assert!(hands.state.carry.is_some());
    hands.finger(1, FingerPhase::Down, (from.0, from.1 + 200.0));
    assert!(hands.state.carry.is_none(), "a second finger lets it go home");
    hands.finger(1, FingerPhase::Up, (from.0, from.1 + 200.0));
    hands.finger(0, FingerPhase::Up, from);
    assert_eq!(hands.total(), before);
}

#[test]
fn two_fingers_apart_or_together_size_the_deck() {
    let mut hands = tablet();
    let middle = hands.middle("card:main:15");
    let (a, b) = ((middle.0 - 150.0, middle.1), (middle.0 + 150.0, middle.1));
    hands.finger(0, FingerPhase::Down, a);
    hands.finger(1, FingerPhase::Down, b);
    for i in 1..=10 {
        hands.clock += 16;
        let d = 5.0 * i as f32;
        hands.finger(0, FingerPhase::Moved, (a.0 + d, a.1));
        hands.finger(1, FingerPhase::Moved, (b.0 - d, b.1));
    }
    let zoom = hands.state.prefs.deck_zoom;
    assert!((zoom - 200.0 / 300.0).abs() < 0.02, "the deck at the fingers' ratio: {zoom}");
    hands.finger(1, FingerPhase::Up, (b.0 - 50.0, b.1));
    hands.finger(0, FingerPhase::Up, (a.0 + 50.0, a.1));
    assert!((hands.state.prefs.deck_zoom - zoom).abs() < 1e-6, "held as they lift");
}

#[test]
fn two_fingers_tapped_undo_and_three_redo() {
    let mut hands = tablet();
    let before = hands.main();
    let at = hands.middle("card:main:7");
    hands.double_tap(at, at);
    assert_eq!(hands.main(), before - 1);
    hands.clock += 1_000;
    let tap_with = |hands: &mut Hands, fingers: i32| {
        for id in 0..fingers {
            hands.finger(id, FingerPhase::Down, (300.0 + 80.0 * id as f32, 900.0));
        }
        hands.clock += 60;
        for id in 0..fingers {
            hands.finger(id, FingerPhase::Up, (300.0 + 80.0 * id as f32, 900.0));
        }
        hands.clock += 500;
    };
    tap_with(&mut hands, 2);
    assert_eq!(hands.main(), before, "two fingers undo");
    tap_with(&mut hands, 3);
    assert_eq!(hands.main(), before - 1, "three redo");
    assert_eq!(hands.state.deck.main.iter().filter(|c| **c == CardId(0)).count(), 0);
}
