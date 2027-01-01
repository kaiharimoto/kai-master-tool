//! The duel's table solved for a whole hand, which is Rust's own: Kotlin cuts a fifth off every hand, and the lane `duel-layout` asks for nothing
//! else. What it promises is held here over every window from a small phone's to a large screen's, a hand alone and across from another.

use neue_core::layout::duel_layout::{
    Asked, CARD_RATIO, DuelLayout, DuelSpot, FAR_SHRUNK, HAND_CUT, HAND_SCALE, MIN_CARD, solve,
};
use neue_core::layout::form_factor::FormFactor;
use neue_core::layout::slot::Slot;

/// The most a whole hand's card is against the field's.
const MOST: f32 = 1.55;
/// Less than this is the sums' own doing.
const NEAR: f32 = 0.05;

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() < NEAR
}

fn spot(of: &DuelLayout, spot: DuelSpot) -> Option<Slot> {
    of.spots.iter().find(|(own, _)| *own == spot).map(|(_, slot)| *slot)
}

/// Every window, two sizes a step of 20 dp: what was asked, what was solved, and the same with Kotlin's cut.
fn every(two_sided: bool, mut holds: impl FnMut(&Asked, &DuelLayout, &DuelLayout)) -> u32 {
    let mut many = 0;
    let sides: [(FormFactor, u16, u16, u16, u16); 3] = [
        (FormFactor::Desk, 1_000, 2_560, 600, 1_440),
        (FormFactor::Tablet, 740, 1_400, 740, 1_400),
        (FormFactor::Phone, 340, 960, 340, 960),
    ];
    for (form, narrow, wide, low, tall) in sides {
        for width in (narrow..=wide).step_by(20) {
            for height in (low..=tall).step_by(20) {
                for (want_rails, column) in [(false, false), (true, false), (true, true)] {
                    for cut in [0.0, 0.1] {
                        let (width, height) = (f32::from(width), f32::from(height));
                        let asked = Asked { width, height, two_sided, form, bottom: 0, want_rails, column, cut };
                        let whole = solve(&asked);
                        if whole.fits {
                            holds(&asked, &whole, &solve(&Asked { cut: HAND_CUT, ..asked }));
                            many += 1;
                        }
                    }
                }
            }
        }
    }
    many
}

/// How much of the near hand is past the window's edge, against a card of it.
fn past(asked: &Asked, hand: Slot) -> f32 {
    (hand.top + hand.height - asked.height) / hand.height
}

#[test]
fn a_hand_alone_is_as_whole_as_was_asked_and_as_large_as_there_is_height_for() {
    let many = every(false, |asked, whole, _| {
        let what = format!("{asked:?}");
        let hand = spot(whole, DuelSpot::Hand(0)).expect("a hand");
        assert!(past(asked, hand) <= asked.cut + 0.001, "{what}: {} past the edge", past(asked, hand));
        let scale = whole.hand_card / whole.card;
        assert!(
            near(hand.height, whole.hand_card * CARD_RATIO) && (HAND_SCALE - 0.001..=MOST + 0.001).contains(&scale),
            "{what}: {scale}"
        );
        if asked.form == FormFactor::Phone && asked.width > asked.height {
            assert!(near(scale, MOST), "{what}: on a phone lying down it is as large as it gets, and is {scale}");
        } else if scale < MOST - 0.001 {
            // All the height there was went to it: the table begins at the margin.
            let margin = if asked.form == FormFactor::Phone { 8.0 } else { 12.0 };
            assert!(near(whole.field.top, margin), "{what}: {scale}, and {} over the table", whole.field.top);
        }
        // Under the field, whatever its size.
        assert!(hand.top >= whole.field.top + whole.field.height - NEAR, "{what}");
    });
    assert!(many > 10_000, "{many}");
}

#[test]
fn across_from_another_hand_no_card_is_smaller_for_it() {
    let (mut drawn, mut shown, mut short) = (0, 0, 0);
    every(true, |asked, whole, kotlins| {
        let what = format!("{asked:?}");
        let hand = spot(whole, DuelSpot::Hand(0)).expect("a hand");
        let cut = past(asked, hand);
        if asked.form == FormFactor::Phone && asked.width > asked.height {
            // The other hand is its count, and the near one as whole as was asked.
            assert!(whole.far_hand_folded && near(whole.far_scale, FAR_SHRUNK), "{what}");
            assert!(spot(whole, DuelSpot::Hand(1)).is_none() && cut <= asked.cut + 0.001, "{what}: {cut}");
            return;
        }
        if whole.far_hand_folded {
            assert!(cut <= asked.cut + 0.001, "{what}: {cut}");
            return;
        }
        drawn += 1;
        let far = spot(whole, DuelSpot::Hand(1)).expect("their hand");
        assert!(near(whole.card, kotlins.card) && near(whole.hand_card, whole.card * HAND_SCALE), "{what}");
        assert!(whole.card >= MIN_CARD && near(far.top, -far.height * HAND_CUT), "{what}");
        assert!((asked.cut - 0.001..=HAND_CUT + 0.001).contains(&cut), "{what}: {cut}");
        // What is over goes to the near hand first, and only then to either side of the field.
        let under_theirs = far.top + far.height + whole.gap;
        if cut > asked.cut + 0.001 {
            short += 1;
            assert!(near(whole.field.top, under_theirs), "{what}: {cut}, and room is left at {}", whole.field.top);
        } else {
            shown += 1;
            let over = whole.field.top - under_theirs;
            let under = hand.top - whole.field.top - whole.field.height - whole.gap;
            assert!(over > -NEAR && near(over, under), "{what}: {over} over the field and {under} under it");
        }
    });
    assert!(drawn > 5_000 && shown > 500 && short > 500, "{drawn} {shown} {short}");
}

/// Larger than Kotlin's, a hand leaves the end under the Extra Deck to the die and the coin, where nothing else would.
#[test]
fn a_larger_hand_leaves_the_dice_their_place() {
    let (mut left, mut all) = (0, 0);
    every(false, |asked, whole, _| {
        let hand = spot(whole, DuelSpot::Hand(0)).expect("a hand");
        let edge = whole.inspector.map_or(0.0, |rail| rail.left + rail.width);
        let larger = whole.hand_card > whole.card * HAND_SCALE + NEAR;
        let (beside, place) = (whole.field.left - edge, whole.card * 1.4);
        if larger && beside < place - NEAR {
            left += 1;
            assert!(near(hand.left, whole.field.left + place), "{asked:?}: {} and {}", hand.left, whole.field.left);
        } else if !larger || beside > place + NEAR {
            all += 1;
            assert!(near(hand.left, whole.field.left), "{asked:?}: {} and {}", hand.left, whole.field.left);
        }
        assert!(near(hand.left + hand.width, whole.field.left + whole.field.width), "{asked:?}");
    });
    assert!(left > 500 && all > 500, "{left} {all}");
}
