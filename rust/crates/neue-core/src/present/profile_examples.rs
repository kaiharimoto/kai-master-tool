//! `core/present/ProfileExamples.kt`: what a generated slide works out of the saved list: a payment of the Extra Deck for
//! a total and a Level or Rank, the totals it can pay, and the chance of two cards in one opening hand.
//!
//! Parity lane: `profile-slides`.

use std::collections::BTreeMap;

use crate::hand::{self, HandConstraint, HandQuery};
use crate::kotlin;
use crate::present::profile_plan::ProfileInputs;
use crate::present::{copies_of, distinct, round_double, size};
use crate::present_class;

present_class! {
    /// `PriorCannons`: an earlier payment, which left one Xyz banished.
    PriorCannons {
        needs {
            /// Its count of cards.
            "total" => total: i32,
            /// The Level or Rank it answered.
            "target" => target: i32,
        }
        has {}
    }
}

/// `CannonsExample`: a payment, card by card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CannonsExample {
    /// The two Xyz banished.
    pub pair: Vec<i32>,
    /// Their Rank.
    pub rank: i32,
    /// The Fusion banished.
    pub fusion: i32,
    /// Its Level.
    pub level: i32,
    /// The Xyz an earlier payment left out, which goes back now.
    pub spare: Option<i32>,
    /// The Rank that goes back.
    pub return_rank: i32,
}

/// `OpeningPair`: a card beside any of its partners in the first cards of a hand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpeningPair {
    /// The card's copies.
    pub first: i32,
    /// Its partners'.
    pub second: i32,
    /// The cards in hand.
    pub hand: i32,
    /// The Main Deck's cards.
    pub deck_size: i32,
    /// The chance, as it is shown.
    pub percent: String,
}

impl ProfileInputs<'_> {
    /// `example(total, target, prior, focus)`: a payment this Extra Deck makes, with `focus` one of its three when it is
    /// given; none when it makes none.
    #[must_use]
    pub fn example(
        &self,
        total: i32,
        target: i32,
        prior: Option<&PriorCannons>,
        focus: Option<i32>,
    ) -> Option<CannonsExample> {
        if !(1..=100).contains(&total) || !(1..=13).contains(&target) {
            return None;
        }
        let earlier = match prior {
            Some(p) => Some(self.example(p.total, p.target, None, None)?),
            None => None,
        };
        let already_out = earlier.as_ref().and_then(|e| e.pair.last().copied());
        let return_rank = earlier.as_ref().map_or(total - target, |e| e.rank);
        let level = target - return_rank;
        let cannons = self.cannons();
        let of = |by: &[(i32, Vec<(String, i32)>)], n: i32| -> Option<Vec<(i32, i32)>> {
            let (_, cards) = by.iter().find(|(k, _)| *k == n)?;
            Some(cards.iter().filter_map(|(id, copies)| Some((kotlin::to_int_or_null(id)?, *copies))).collect())
        };
        let fusions = of(&cannons.levels, level)?;
        let held = |id: &i32| fusions.iter().any(|(it, _)| it == id);
        let fusion = focus.filter(held).or(fusions.first().map(|(id, _)| *id))?;
        if (total - level) % 2 != 0 {
            return None;
        }
        let rank = (total - level) / 2;
        let mut pool: Vec<i32> = Vec::new();
        for (id, copies) in of(&cannons.ranks, rank)? {
            pool.extend((0..copies).map(|_| id));
        }
        let place = |pool: &[i32], id: i32| pool.iter().position(|it| *it == id);
        if let Some(at) = already_out.and_then(|out| place(&pool, out)) {
            pool.remove(at);
        }
        if pool.len() < 2 {
            return None;
        }
        // The card the slide is about goes first, when it is one of the Xyz.
        if let Some(id) = focus.filter(|f| *f != fusion) {
            let at = place(&pool, id)?;
            pool.remove(at);
            pool.insert(0, id);
        }
        pool.truncate(2);
        Some(CannonsExample { pair: pool, rank, fusion, level, spare: already_out, return_rank })
    }

    /// `openingPair(ids, hand)`: the first card with any of the rest among the first five or six.
    ///
    /// # Errors
    ///
    /// The hand or the cards are not ones it counts.
    pub fn opening_pair(&self, ids: &[i32], hand: i32) -> Result<OpeningPair, String> {
        let main = &self.deck.main;
        if !(5..=6).contains(&hand) || size(main.len()) < hand {
            return Err("Count the first five or six cards of a complete hand.".to_string());
        }
        let once = distinct(ids.iter().copied()).len() == ids.len();
        if !(2..=5).contains(&ids.len()) || !once || !ids.iter().all(|id| main.contains(id)) {
            return Err("Choose a Main Deck card and 1 to 4 different Main Deck partners.".to_string());
        }
        let a = copies_of(main, ids[0]);
        let b = ids[1..].iter().map(|id| copies_of(main, *id)).sum();
        let deck_size = size(main.len());
        let least = |key: &str| HandConstraint { group_key: key.to_string(), min: 1, max: hand };
        let groups = BTreeMap::from([("A".to_string(), a), ("B".to_string(), b)]);
        let query = HandQuery { constraints: vec![least("A"), least("B")] };
        let probability = hand::probability(&groups, deck_size, hand, &query);
        let tenths = round_double(probability * 1000.0);
        let percent = if tenths == 0 && probability > 0.0 {
            "<0.1%".to_string()
        } else if tenths == 1000 && probability < 0.999_999_999_999 {
            ">99.9%".to_string()
        } else {
            format!("{}.{}%", tenths / 10, tenths % 10)
        };
        Ok(OpeningPair { first: a, second: b, hand, deck_size, percent })
    }

    /// `countsAgainst(target)`: every total from the least it can pay to the most, the gaps between them too.
    #[must_use]
    pub fn counts_against(&self, target: i32) -> Vec<(i32, Option<CannonsExample>)> {
        if !(1..=13).contains(&target) {
            return Vec::new();
        }
        let totals: Vec<i32> = self.cannons().splits(target).iter().filter(|s| s.paid).map(|s| s.n).collect();
        let (Some(first), Some(last)) = (totals.first(), totals.last()) else { return Vec::new() };
        (*first..=*last).map(|n| (n, self.example(n, target, None, None))).collect()
    }
}
