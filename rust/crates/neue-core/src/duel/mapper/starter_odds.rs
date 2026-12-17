//! `core/duel/mapper/StarterOdds.kt`: the chance of opening a mapped starter, counted exactly by the hand counter the
//! instruments use, every hand and no seed. A lower bound: three cards that only open together are not in the table.
//!
//! Parity lane: `mapper-library`.

use crate::duel::effects::goldfish::hands;
use crate::kotlin;
use crate::world::hand_math::{Bound, HandCounter, MAX_SETS};

use super::board_library::BoardLibrary;
use super::board_read::BoardTraits;
use super::starter_table::Row;

/// `StarterOdds.Odds`: the chance going first and going second, and the starters counted.
#[derive(Debug, Clone, PartialEq)]
pub struct Odds {
    /// `first`.
    pub first: f64,
    /// `second`.
    pub second: f64,
    /// `starters`.
    pub starters: Vec<Vec<i32>>,
}

/// `FILLER`: a card that opens nothing, to hold a deck's size in [`sweep`].
const FILLER: i32 = -7;

/// `passing(rows, library, passes)`: the starters whose boards in the library pass, each sorted.
#[must_use]
pub fn passing(rows: &[Row], library: &BoardLibrary, passes: &dyn Fn(&BoardTraits) -> bool) -> Vec<Vec<i32>> {
    rows.iter()
        .filter(|r| r.ends.iter().any(|k| library.by_key(k).is_some_and(|e| passes(&e.traits))))
        .map(|r| {
            let mut c = r.cards.clone();
            c.sort_unstable();
            c
        })
        .collect()
}

/// `probability(starters, main, hand)`: the exact chance a hand of `hand` from `main` holds one of `starters`; none
/// when there are too many cards to count exactly.
#[must_use]
pub fn probability(starters: &[Vec<i32>], main: &[i32], hand: i32) -> Option<f64> {
    if starters.is_empty() {
        return Some(0.0);
    }
    let singles: Vec<i32> = starters.iter().filter(|s| s.len() == 1).map(|s| s[0]).collect();
    let needed: Vec<&Vec<i32>> =
        starters.iter().filter(|s| s.len() == 1 || s.iter().all(|c| !singles.contains(c))).collect();
    let mut cards: Vec<i32> = Vec::new();
    for c in needed.iter().flat_map(|s| s.iter()) {
        if !cards.contains(c) {
            cards.push(*c);
        }
    }
    cards.sort_unstable();
    if cards.len() > MAX_SETS {
        return None;
    }
    let index = |c: i32| cards.iter().position(|x| *x == c);
    let deck: Vec<String> =
        main.iter().map(|c| if index(*c).is_some() { c.to_string() } else { String::new() }).collect();
    let sets: Vec<Vec<String>> = cards.iter().map(|c| vec![c.to_string()]).collect();
    let counter = HandCounter::of(&deck, &sets);
    let goal: Vec<Vec<Bound>> = needed
        .iter()
        .map(|s| {
            let mut counts: Vec<(i32, i32)> = Vec::new();
            for c in *s {
                match counts.iter_mut().find(|(k, _)| k == c) {
                    Some(n) => n.1 += 1,
                    None => counts.push((*c, 1)),
                }
            }
            counts
                .into_iter()
                .map(|(c, n)| Bound { set: index(c).expect("a card counted"), min: n, max: i32::MAX })
                .collect()
        })
        .collect();
    counter.probability(&goal, hand).ok()
}

fn hand_size(first: bool) -> i32 {
    i32::try_from(hands::size(first)).expect("a hand")
}

/// `of(rows, library, main, passes)`: [`probability`] going first and going second.
#[must_use]
pub fn of(rows: &[Row], library: &BoardLibrary, main: &[i32], passes: &dyn Fn(&BoardTraits) -> bool) -> Option<Odds> {
    let s = passing(rows, library, passes);
    let first = probability(&s, main, hand_size(true))?;
    let second = probability(&s, main, hand_size(false))?;
    Some(Odds { first, second, starters: s })
}

/// `sweep(starters, main, card, limit)`: `card` from none to `limit` copies, the deck's size held; the chance going
/// first and second at each count.
#[must_use]
pub fn sweep(starters: &[Vec<i32>], main: &[i32], card: i32, limit: i32) -> Vec<(i32, f64, f64)> {
    let without: Vec<i32> = main.iter().copied().filter(|c| *c != card).collect();
    (0..=limit)
        .filter_map(|n| {
            let mut deck = without.clone();
            deck.extend(std::iter::repeat_n(card, usize::try_from(n).expect("copies")));
            let held: Vec<i32> = if deck.len() <= main.len() {
                let pad = main.len() - deck.len();
                deck.extend(std::iter::repeat_n(FILLER, pad));
                deck
            } else {
                deck.into_iter().take(main.len()).collect()
            };
            let f = probability(starters, &held, hand_size(true))?;
            let s = probability(starters, &held, hand_size(false))?;
            Some((n, f, s))
        })
        .collect()
}

/// `audit(rows, library, passes, groupOf, name)`: a card that opens a board alone but is in no group, and a card in a
/// group named for starters that opens nothing alone.
#[must_use]
pub fn audit(
    rows: &[Row],
    library: &BoardLibrary,
    passes: &dyn Fn(&BoardTraits) -> bool,
    group_of: &dyn Fn(i32) -> Option<String>,
    name: &dyn Fn(i32) -> String,
) -> Vec<String> {
    let alone: Vec<&Row> = rows.iter().filter(|r| r.cards.len() == 1).collect();
    let mut opens: Vec<i32> = Vec::new();
    for r in &alone {
        if r.ends.iter().any(|k| library.by_key(k).is_some_and(|e| passes(&e.traits))) && !opens.contains(&r.cards[0]) {
            opens.push(r.cards[0]);
        }
    }
    let starter_group = |g: Option<String>| g.is_some_and(|g| kotlin::contains_ignore_case(&g, "starter"));
    let mut out: Vec<String> = Vec::new();
    let mut lone: Vec<i32> = opens.iter().copied().filter(|c| group_of(*c).is_none()).collect();
    lone.sort_unstable();
    for c in lone {
        out.push(format!("{} reaches a board alone but is in no group.", name(c)));
    }
    let mut idle: Vec<i32> =
        alone.iter().map(|r| r.cards[0]).filter(|c| !opens.contains(c) && starter_group(group_of(*c))).collect();
    idle.sort_unstable();
    for c in idle {
        out.push(format!("{} is in {} and reaches nothing alone.", name(c), group_of(c).unwrap_or_default()));
    }
    out
}
