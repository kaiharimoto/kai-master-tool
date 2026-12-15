//! The arithmetic of the decklist picture (the screenshot's List shape), ported from `core/layout/DeckList.kt`: each
//! card once with how many copies, under its group, the main deck in two columns.
//!
//! Parity lane: `deck-fit`.

use crate::kotlin;
use crate::layout::max;

/// `DeckList.Stack`: `count` copies of the card first met at `first`, in group `key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stack {
    /// The position the card is first met at.
    pub first: i32,
    /// How many copies.
    pub count: i32,
    /// Its group, or `None`.
    pub key: Option<String>,
}

/// `DeckList.stacks`: a section's cards with each card's copies collapsed into one, in the order each is first met.
/// `ids` is each position's card, `None` for one the pool does not know, which is never merged: Kotlin keys it as
/// `-(i + 1)`, so a card whose passcode is that number joins it. A card in two groups is two stacks.
#[must_use]
pub fn stacks(ids: &[Option<i32>], keys: &[Option<String>]) -> Vec<Stack> {
    let mut order: Vec<((i32, Option<&String>), Stack)> = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        let i = i32::try_from(i).unwrap_or(i32::MAX);
        let key = keys.get(usize::try_from(i).unwrap_or(usize::MAX)).and_then(Option::as_ref);
        let k = (id.unwrap_or_else(|| (i.wrapping_add(1)).wrapping_neg()), key);
        match order.iter_mut().find(|(seen, _)| *seen == k) {
            Some((_, stack)) => stack.count += 1,
            None => order.push((k, Stack { first: i, count: 1, key: key.cloned() })),
        }
    }
    order.into_iter().map(|(_, stack)| stack).collect()
}

/// `DeckList.Kind`: how every decklist is quoted without groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Monsters.
    Monsters,
    /// Spells.
    Spells,
    /// Traps.
    Traps,
}

impl Kind {
    /// `entries`, in Kotlin's declared order.
    pub const ENTRIES: &'static [Kind] = &[Kind::Monsters, Kind::Spells, Kind::Traps];

    /// `name`: the value's Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Kind::Monsters => "MONSTERS",
            Kind::Spells => "SPELLS",
            Kind::Traps => "TRAPS",
        }
    }

    /// `label`: the heading's words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Kind::Monsters => "Monsters",
            Kind::Spells => "Spells",
            Kind::Traps => "Traps",
        }
    }
}

/// `DeckList.kindOf`: the kind a YGOPRODeck `type` is, read in lower case: a spell, then a trap, else a monster.
#[must_use]
pub fn kind_of(card_type: &str) -> Kind {
    let t = kotlin::lowercase(card_type);
    if t.contains("spell") {
        Kind::Spells
    } else if t.contains("trap") {
        Kind::Traps
    } else {
        Kind::Monsters
    }
}

/// `DeckList.split`: how many of the blocks, whose heights are `heights`, go in the left column so the taller column is
/// as short as whole blocks allow; ties go left.
#[must_use]
pub fn split(heights: &[f32]) -> i32 {
    let total = heights.iter().fold(0.0_f32, |sum, h| sum + h);
    let mut best = heights.len();
    let mut best_height = f32::MAX;
    let mut left = 0.0_f32;
    for k in 0..=heights.len() {
        if k > 0 {
            left += heights[k - 1];
        }
        let h = max(left, total - left);
        if h <= best_height + 1e-3 {
            best_height = h;
            best = k;
        }
    }
    i32::try_from(best).unwrap_or(i32::MAX)
}
