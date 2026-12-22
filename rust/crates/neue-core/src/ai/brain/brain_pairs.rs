//! `core/ai/brain/BrainPairs.kt`: the paired games a series plays, one arm with its brain and one without on the same
//! deal, planned before the first is played.
//!
//! Parity lane: `ai-predict`.

use crate::kotlin;

/// `BrainPairs.COUNTS`: the counts offered; 0 is off.
pub const COUNTS: &[i32] = &[0, 5, 10, 20];
/// `BrainPairs.MOST`.
pub const MOST: i32 = 50;

/// `BrainPairs.Game`: one game of the series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Game {
    /// `pair`.
    pub pair: i32,
    /// `seed`.
    pub seed: i64,
    /// `noBrain`: the seat plays without its brain.
    pub no_brain: bool,
}

/// `BrainPairs.plan(base, pairs)`: pair k on seed base + k, the brain first on an even pair and without first on an odd.
#[must_use]
pub fn plan(base: i64, pairs: i32) -> Vec<Game> {
    let game = |k: i32| {
        let seed = base.wrapping_add(i64::from(k));
        let with_first = k % 2 == 0;
        [Game { pair: k, seed, no_brain: !with_first }, Game { pair: k, seed, no_brain: with_first }]
    };
    (0..pairs.clamp(0, MOST)).flat_map(game).collect()
}

/// `BrainPairs.tag(base, pairs)`: what each game's record carries.
#[must_use]
pub fn tag(base: i64, pairs: i32) -> String {
    format!("{base}/{}", pairs.clamp(0, MOST))
}

/// `BrainPairs.planned(tag)`: the pairs a tag planned; none for no tag or one not of this shape.
#[must_use]
pub fn planned(tag: Option<&str>) -> Option<i32> {
    tag?.split_once('/').and_then(|(_, n)| kotlin::to_int_or_null(n))
}

/// `BrainPairs.words(base, pairs)`.
#[must_use]
pub fn words(base: i64, pairs: i32) -> String {
    let (matches, last) = (pairs.wrapping_mul(2), base.wrapping_add(i64::from(pairs)).wrapping_sub(1));
    format!("{pairs} pairs ({matches} matches) on seeds {base}–{last}, each deal played with the brain and without")
}
