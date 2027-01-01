//! A finger on the builder (`neue_pages::fingers`), played on the made-up scene as a touch screen hands it over: the
//! taps, holds, drags and pinches of `DeskTouch`'s table, against the page as it is drawn.

use neue_pages_common as common;

use common::hands::Hands;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_touch;
use neue_core::model::card::CardId;
use neue_core::model::deck::DeckSection;
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::{Button, Input};
use neue_pages::feel::Haptic;
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::PageId;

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
    let id = hands.app.builder.results().0[2].id;
    assert_eq!(hands.app.builder.selection, Some(Selection::InPool(id, 2)));
    assert_eq!(hands.total(), before);
    // On the deck, the same.
    let at = hands.middle("card:main:5");
    hands.clock += 1_000;
    hands.tap(at);
    let id = hands.app.builder.deck.main[5];
    assert_eq!(hands.app.builder.selection, Some(Selection::InDeck(id, DeckSection::Main, 5)));
    assert_eq!(hands.total(), before);
}

#[test]
fn a_double_tap_on_the_pool_adds_and_each_further_tap_adds_again() {
    let mut hands = tablet();
    // A card of which the deck holds none: the scene's first cards are in it three times.
    let row = (0..hands.app.builder.results().0.len())
        .find(|&row| {
            let card = hands.app.builder.results().0[row].clone();
            hands.app.builder.copies_in_deck(&card) == 0 && hands.page.targets(&format!("card:pool:{row}")).len() == 1
        })
        .expect("a card the deck does not hold, in view");
    let card = hands.app.builder.results().0[row].clone();
    let name = format!("card:pool:{row}");
    let at = hands.middle(&name);
    let before = hands.total();
    hands.double_tap(at, at);
    assert_eq!(hands.total(), before + 1, "the double-tap adds a copy");
    hands.clock += 120;
    hands.tap(at);
    assert_eq!(hands.total(), before + 2, "a third tap soon after adds again, to the first card");
    assert_eq!(hands.app.builder.copies_in_deck(&card), 2);
    // The deck grew, so its cards and the pool's are smaller now: the card is found again where it is drawn. A second
    // tap 20 px off its first is still the first card's.
    hands.clock += 1_000;
    let at = hands.middle(&name);
    hands.double_tap(at, (at.0 - 20.0, at.1));
    assert_eq!(hands.app.builder.copies_in_deck(&card), 3, "the first card's double-tap, 20 px off");
}

#[test]
fn a_double_tap_on_the_deck_removes_that_copy_and_a_second_tap_in_a_gap_is_still_the_first_card_s() {
    let mut hands = tablet();
    let before = hands.main();
    let at = hands.middle("card:main:12");
    let id = hands.app.builder.deck.main[12];
    let copies = hands.app.builder.deck.main.iter().filter(|c| **c == id).count();
    hands.double_tap(at, at);
    assert_eq!(hands.main(), before - 1);
    assert_eq!(hands.app.builder.deck.main.iter().filter(|c| **c == id).count(), copies - 1);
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
    // A first tap in a gap starts nothing, so one on a card soon after it is that card's first: it took the card out (B369).
    hands.clock += 1_000;
    let before = hands.main();
    hands.double_tap(gap, first);
    assert_eq!(hands.main(), before, "a tap in the gap, then one on a card");
}

#[test]
fn a_hold_opens_the_card_and_on_a_phone_only_as_the_finger_lifts() {
    let mut hands = tablet();
    let at = hands.middle("card:main:0");
    hands.finger(0, FingerPhase::Down, at);
    hands.wait(desk_touch::hold_ms(400) + 50);
    assert_eq!(
        hands.app.desk.viewing,
        Some(hands.app.builder.deck.main[0]),
        "held, the card opens at once on a tablet"
    );
    hands.finger(0, FingerPhase::Up, at);

    let mut phone = Hands::new(Form::Phone { tall: false }, common::WIDTH, common::HEIGHT, 1.0);
    let at = phone.middle("card:main:0");
    phone.finger(0, FingerPhase::Down, at);
    phone.wait(desk_touch::hold_ms(400) + 50);
    assert_eq!(phone.app.desk.viewing, None, "a phone waits for the lift");
    phone.finger(0, FingerPhase::Up, at);
    assert_eq!(phone.app.desk.viewing, Some(phone.app.builder.deck.main[0]));
}

#[test]
fn on_a_phone_a_tap_opens_the_card_once_no_second_tap_follows() {
    let mut phone = Hands::new(Form::Phone { tall: false }, common::WIDTH, common::HEIGHT, 1.0);
    let at = phone.middle("card:main:0");
    phone.tap(at);
    assert_eq!(phone.app.desk.viewing, None);
    phone.wait(desk_touch::PHONE_VIEW_MS + 50);
    assert_eq!(phone.app.desk.viewing, Some(phone.app.builder.deck.main[0]));
    // A double-tap removes, and opens nothing.
    phone.app.desk.viewing = None;
    phone.lay_out();
    phone.clock += 1_000;
    let before = phone.main();
    phone.double_tap(at, at);
    phone.wait(desk_touch::PHONE_VIEW_MS * 3);
    assert_eq!((phone.main(), phone.app.desk.viewing), (before - 1, None));
}

#[test]
fn a_drag_across_carries_a_pool_card_above_the_finger_onto_the_deck() {
    let mut hands = tablet();
    let row = 5;
    let card = hands.app.builder.results().0[row].clone();
    let copies = hands.app.builder.copies_in_deck(&card);
    assert!(hands.app.builder.remaining(&card) > 0);
    let from = hands.middle(&format!("card:pool:{row}"));
    let to = hands.middle("card:main:15");
    // Down, then across, and held over the deck: the card is in the air, drawn above the finger.
    hands.finger(0, FingerPhase::Down, from);
    for i in 1..=10 {
        hands.clock += 16;
        let t = i as f32 / 10.0;
        hands.finger(0, FingerPhase::Moved, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    let carry = hands.app.builder.carry.as_ref().expect("the card is carried");
    assert!(carry.finger);
    let drawn = carry.drawn(to, hands.kit.density);
    assert!(drawn.top + drawn.height <= to.1 - 12.0 + 0.01, "its bottom 12 dp over the fingertip");
    assert!(drawn.width >= 64.0, "at least 64 dp wide");
    hands.clock += 16;
    hands.finger(0, FingerPhase::Up, to);
    assert!(hands.app.builder.carry.is_none());
    assert_eq!(hands.app.builder.copies_in_deck(&card), copies + 1, "it lands where it is drawn, in the deck");
}

#[test]
fn a_drag_along_the_pool_scrolls_it_and_picks_nothing_up() {
    let mut hands = tablet();
    let from = hands.middle("card:pool:6");
    let before = hands.app.builder.pool_scroll;
    let total = hands.total();
    hands.drag(from, (from.0, from.1 - 300.0), 12);
    assert!(hands.app.builder.carry.is_none());
    assert_eq!(hands.total(), total);
    assert!(
        hands.app.builder.pool_scroll.first > before.first || hands.app.builder.pool_scroll.offset > before.offset,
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
    assert!(hands.app.builder.carry.is_some());
    hands.finger(1, FingerPhase::Down, (from.0, from.1 + 200.0));
    assert!(hands.app.builder.carry.is_none(), "a second finger lets it go home");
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
    let zoom = hands.app.builder.prefs.deck_zoom;
    assert!((zoom - 200.0 / 300.0).abs() < 0.02, "the deck at the fingers' ratio: {zoom}");
    hands.finger(1, FingerPhase::Up, (b.0 - 50.0, b.1));
    hands.finger(0, FingerPhase::Up, (a.0 + 50.0, a.1));
    assert!((hands.app.builder.prefs.deck_zoom - zoom).abs() < 1e-6, "held as they lift");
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
    // Not out of sight: with a dialog open, or on a page that has nothing to undo.
    hands.dispatch(Input::Chosen(DeskAction::Help));
    assert!(hands.app.dialog_open());
    tap_with(&mut hands, 2);
    assert_eq!(hands.main(), before - 1, "under a dialog");
    assert!(hands.shell.back(&mut hands.app) && !hands.app.dialog_open());
    hands.shell.go(&mut hands.app, PageId::Settings, None);
    hands.lay_out();
    tap_with(&mut hands, 2);
    assert_eq!(hands.main(), before - 1, "from Settings");
    hands.shell.go(&mut hands.app, PageId::Builder, None);
    hands.lay_out();
    // A menu open as they came down is what they close, and all they do.
    hands.dispatch(Input::Chosen(DeskAction::Export));
    assert!(hands.app.menu.is_some());
    tap_with(&mut hands, 2);
    assert_eq!((hands.main(), hands.app.menu.is_some()), (before - 1, false), "under a menu");
    tap_with(&mut hands, 2);
    assert_eq!(hands.main(), before, "two fingers undo");
    tap_with(&mut hands, 3);
    assert_eq!(hands.main(), before - 1, "three redo");
    assert_eq!(hands.app.builder.deck.main.iter().filter(|c| **c == CardId(0)).count(), 0);
}

thread_local! {
    static FELT: std::cell::RefCell<Vec<Haptic>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What was felt since this was last asked, a run of places passed as one.
fn felt() -> Vec<Haptic> {
    let mut all = FELT.take();
    all.dedup_by(|a, b| *a == Haptic::Detent && a == b);
    all
}

/// Each thing a finger does to a card is felt as Kotlin's is, and only where it was done: a card chosen, an add refused and a
/// drop that goes nowhere are nothing, and so is all a mouse does.
#[test]
fn a_finger_feels_what_it_did_to_the_deck_and_nothing_else_is_felt() {
    neue_pages::feel::played_by(|tap| FELT.with_borrow_mut(|felt| felt.push(tap)));
    let mut hands = tablet();
    let row = (0..hands.app.builder.results().0.len())
        .find(|&row| {
            let card = hands.app.builder.results().0[row].clone();
            hands.app.builder.copies_in_deck(&card) == 0 && hands.page.targets(&format!("card:pool:{row}")).len() == 1
        })
        .expect("a card the deck does not hold, in view");
    let name = format!("card:pool:{row}");
    let at = hands.middle(&name);
    hands.tap(at);
    assert_eq!(felt(), [], "chosen");
    hands.clock += 1_000;
    hands.double_tap(at, at);
    assert_eq!(felt(), [Haptic::Deal], "added");
    for _ in 0..4 {
        hands.clock += 120;
        hands.tap(at);
    }
    assert_eq!(felt(), [Haptic::Deal, Haptic::Deal], "and no more once there are three");
    // Taken out, by two taps and over the pool.
    hands.clock += 1_000;
    let at = hands.middle("card:main:5");
    hands.double_tap(at, at);
    assert_eq!(felt(), [Haptic::Slide]);
    hands.clock += 1_000;
    let (from, to) = (hands.middle("card:main:20"), hands.middle("card:pool:6"));
    hands.drag(from, (to.0, to.1 + 40.0), 16);
    let out = felt();
    assert_eq!((out.first(), out.last()), (Some(&Haptic::Lift), Some(&Haptic::Slide)), "{out:?}");
    // Put down elsewhere in the deck, passing places on the way; and let go where it stood.
    hands.clock += 1_000;
    let (from, to) = (hands.middle("card:main:2"), hands.middle("card:main:25"));
    hands.drag(from, (to.0, to.1 + 60.0), 12);
    assert_eq!(felt(), [Haptic::Lift, Haptic::Detent, Haptic::Land]);
    // Held until it opens.
    hands.clock += 1_000;
    let at = hands.middle("card:main:0");
    hands.finger(0, FingerPhase::Down, at);
    hands.wait(desk_touch::hold_ms(400) + 50);
    assert_eq!(felt(), [Haptic::Peek]);
    hands.finger(0, FingerPhase::Up, at);
    hands.app.desk.viewing = None;
    hands.lay_out();
    // Two fingers together: the end of the deck's sizes, once.
    hands.clock += 1_000;
    let middle = hands.middle("card:main:15");
    let (a, b) = ((middle.0 - 150.0, middle.1), (middle.0 + 150.0, middle.1));
    hands.finger(0, FingerPhase::Down, a);
    hands.finger(1, FingerPhase::Down, b);
    for i in 1..=14 {
        hands.clock += 16;
        let d = 10.0 * i as f32;
        hands.finger(0, FingerPhase::Moved, (a.0 + d, a.1));
        hands.finger(1, FingerPhase::Moved, (b.0 - d, b.1));
    }
    hands.finger(1, FingerPhase::Up, (b.0 - 140.0, b.1));
    hands.finger(0, FingerPhase::Up, (a.0 + 140.0, a.1));
    assert_eq!(FELT.take(), [Haptic::Detent]);
    // The app's own and a mouse's: nothing.
    let card = hands.app.builder.cards.by_id(hands.app.builder.deck.main[0]).expect("a card").clone();
    let before = hands.total();
    assert!(hands.app.builder.remove_at(&card, DeckSection::Main, 0) && hands.total() == before - 1);
    hands.lay_out();
    let at = hands.middle("card:main:5");
    hands.dispatch(Input::Moved(at.0, at.1));
    hands.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
    hands.dispatch(Input::Released(at.0, at.1, Button::Secondary));
    assert_eq!(hands.total(), before - 2, "a right click takes one out");
    assert_eq!(felt(), []);
}

/// Where a finger's add landed, and what closed the gap its removal left, is ringed for a moment (`rememberRing`); a mouse's is not.
#[test]
fn what_a_finger_did_to_the_deck_is_ringed_for_a_moment() {
    let mut hands = tablet();
    let row = (0..hands.app.builder.results().0.len())
        .find(|&row| {
            let card = hands.app.builder.results().0[row].clone();
            hands.app.builder.copies_in_deck(&card) == 0
                && !card.is_extra_deck()
                && hands.page.targets(&format!("card:pool:{row}")).len() == 1
        })
        .expect("a card the deck does not hold, in view");
    let at = hands.middle(&format!("card:pool:{row}"));
    let main = hands.app.builder.deck.main.len();
    hands.double_tap(at, at);
    assert_eq!(hands.app.builder.ringed, Some((DeckSection::Main, main)), "at the end of the deck");
    let due = hands.app.desk.wakes().expect("it is let go of by itself");
    assert!(due <= hands.clock + desk_touch::REVEAL_MS);
    hands.clock += desk_touch::REVEAL_MS;
    hands.dispatch(Input::Tick);
    assert_eq!(hands.app.builder.ringed, None);
    // One taken out: the card that closed the gap.
    hands.clock += 1_000;
    let at = hands.middle("card:main:3");
    hands.double_tap(at, at);
    assert_eq!(hands.app.builder.ringed, Some((DeckSection::Main, 3)));
    // And a mouse sees what it does.
    hands.clock += desk_touch::REVEAL_MS;
    hands.dispatch(Input::Tick);
    let at = hands.middle("card:main:5");
    hands.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
    hands.dispatch(Input::Released(at.0, at.1, Button::Secondary));
    assert_eq!(hands.app.builder.ringed, None);
}
/// A finger held still on a control is told what a mouse over it is, clear of the hand, and presses nothing; the words stay a while after it
/// has gone. A finger that strays, or that taps, is told none (B1465).
#[test]
fn a_control_held_says_its_name_and_is_not_pressed() {
    let mut hands = tablet();
    let named = |hands: &Hands| hands.shell.caption(&hands.app).map(|said| said.words.clone());
    let r = hands.page.press_at("action:undo").expect("Undo");
    let undo = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    // The scene's deck is one step from none: an Undo pressed is seen.
    let after = hands.total();

    hands.finger(0, FingerPhase::Down, undo);
    hands.wait(desk_touch::MIN_HOLD_MS - 50);
    assert_eq!(named(&hands), None, "not before it is held");
    hands.wait(200);
    assert_eq!(named(&hands).as_deref(), Some("Undo"), "its words, and no keys");
    let at = hands.shell.caption(&hands.app).and_then(|said| said.clear).expect("clear of it");
    assert!(at[0] <= undo.0 && undo.0 <= at[2] && at[1] <= undo.1 && undo.1 <= at[3], "{at:?} {undo:?}");
    hands.wait(3_000);
    assert_eq!(named(&hands).as_deref(), Some("Undo"), "as long as it is held");
    hands.finger(0, FingerPhase::Up, undo);
    assert_eq!(hands.total(), after, "nothing was pressed");
    hands.wait(desk_touch::LABEL_LINGER_MS - 100);
    assert_eq!(named(&hands).as_deref(), Some("Undo"));
    hands.wait(200);
    assert_eq!(named(&hands), None, "and it goes by itself");

    // Another touch takes it away at once.
    hands.finger(0, FingerPhase::Down, undo);
    hands.wait(500);
    hands.finger(0, FingerPhase::Up, undo);
    hands.clock += 200;
    hands.finger(0, FingerPhase::Down, (undo.0, undo.1));
    assert_eq!(named(&hands), None);
    // Strayed, it is told nothing however long it rests.
    hands.finger(0, FingerPhase::Moved, (undo.0 + 60.0, undo.1));
    hands.wait(1_000);
    assert_eq!(named(&hands), None);
    hands.finger(0, FingerPhase::Up, (undo.0 + 60.0, undo.1));

    // A tap is a tap, and a card held is opened large, with no name over it.
    hands.clock += 1_000;
    hands.tap(undo);
    assert_ne!(hands.total(), after, "undone");
    let card = hands.middle("card:pool:2");
    hands.clock += 1_000;
    hands.finger(0, FingerPhase::Down, card);
    hands.wait(800);
    assert_eq!(named(&hands), None);
    hands.finger(0, FingerPhase::Up, card);
}
