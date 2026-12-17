//! `core/duel/mapper/compare/FieldHold.kt`: what the other seat holds in a comparison against the field, on each hand at
//! most one of the field's interruptions, drawn as often as the field opens it, from the comparison's seed and the
//! hand's number alone.
//!
//! Parity lane: `mapper-compare`.

use crate::ai::meta::field_profile;
use crate::duel::search::search_version::round_to_int;

use super::super::stress::stress_suite::{self, StressSuite};

/// `FieldHold.COPIES`: copies of an interruption a list plays when the field's read does not say.
pub const COPIES: f64 = 3.0;
/// `FieldHold.DECK`: the other seat's Main Deck.
pub const DECK: i32 = 40;
/// `FieldHold.OPENING`: its opening hand.
pub const OPENING: i32 = 5;

/// `FieldHold.Held`: `card` held on a share `chance` of hands.
#[derive(Debug, Clone, PartialEq)]
pub struct Held {
    /// `card`.
    pub card: i32,
    /// `chance`.
    pub chance: f64,
    /// `share`.
    pub share: f64,
    /// `copies`.
    pub copies: f64,
}

impl Held {
    /// `cards`.
    #[must_use]
    pub fn cards(&self) -> Vec<i32> {
        vec![self.card]
    }

    /// `key`.
    #[must_use]
    pub fn key(&self) -> String {
        stress_suite::key_of(&self.cards())
    }
}

/// `FieldHold(sets, unwritten)`.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldHold {
    /// `sets`.
    pub sets: Vec<Held>,
    /// `unwritten`: cards the engine cannot play, held as nothing.
    pub unwritten: Vec<Held>,
}

impl FieldHold {
    fn total(&self) -> f64 {
        let mut sum = 0.0;
        for s in &self.sets {
            sum += s.chance;
        }
        sum
    }

    fn scale(&self) -> f64 {
        let t = self.total();
        if t > 1.0 { 1.0 / t } else { 1.0 }
    }

    /// `chance`: the share of hands on which the other seat holds one of the sets.
    #[must_use]
    pub fn chance(&self) -> f64 {
        self.total() * self.scale()
    }

    /// `on(seed, k)`: what the other seat holds on hand `k` of `seed`'s deal.
    #[must_use]
    pub fn on(&self, seed: i64, k: i32) -> Option<Held> {
        if self.sets.is_empty() {
            return None;
        }
        let u = uniform(seed, k);
        let scale = self.scale();
        let mut at = 0.0;
        for s in &self.sets {
            at += s.chance * scale;
            if u < at {
                return Some(s.clone());
            }
        }
        None
    }

    /// `FieldHold.of(suite, written, copies)`: the suite's single-card sets that came from the field, each held as often
    /// as the field opens it; none when the suite holds none of the field's cards.
    #[must_use]
    pub fn of(suite: &StressSuite, written: &dyn Fn(i32) -> bool, copies: &dyn Fn(i32) -> Option<f64>) -> Option<Self> {
        let held: Vec<Held> = suite
            .sets
            .iter()
            .filter(|s| s.share.is_some() && s.cards.len() == 1)
            .map(|s| {
                let card = s.cards[0];
                let n = copies(card).unwrap_or(COPIES);
                let share = s.share.expect("a share");
                Held { card, chance: share * opens(n), share, copies: n }
            })
            .collect();
        if held.is_empty() {
            return None;
        }
        Some(Self {
            sets: held.iter().filter(|h| written(h.card)).cloned().collect(),
            unwritten: held.iter().filter(|h| !written(h.card)).cloned().collect(),
        })
    }
}

/// `opens(copies)`: the chance of opening at least one of `copies` in five cards from forty.
#[must_use]
pub fn opens(copies: f64) -> f64 {
    field_profile::at_least(DECK, round_to_int(copies).clamp(0, 3), OPENING, 1)
}

/// `uniform(seed, k)`: a number in [0, 1) from `seed` and `k` alone, `SplitMix64`'s finaliser.
#[must_use]
pub fn uniform(seed: i64, k: i32) -> f64 {
    let ushr = |z: i64, n: u32| (z.cast_unsigned() >> n).cast_signed();
    let mut z = seed
        .wrapping_mul(-0x61c8_8646_80b5_83eb)
        .wrapping_add(i64::from(k).wrapping_mul(0x2545_f491_4f6c_dd1d))
        .wrapping_add(0x0123_4567);
    z = (z ^ ushr(z, 30)).wrapping_mul(-0x40a7_b892_e31b_1a47);
    z = (z ^ ushr(z, 27)).wrapping_mul(-0x6b2f_b644_ecce_ee15);
    z ^= ushr(z, 31);
    let top = u64::try_from(ushr(z, 11)).expect("53 bits");
    // Exact: below 2^53, a whole number a double holds.
    let whole = u32::try_from(top >> 32).expect("21 bits");
    let low = u32::try_from(top & 0xffff_ffff).expect("32 bits");
    (f64::from(whole) * 4_294_967_296.0 + f64::from(low)) / 9_007_199_254_740_992.0
}
