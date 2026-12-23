//! Exact opening-hand odds over a deck's groups, ported from `core/hand/HandOdds.kt`.
//!
//! Once cards have roles, "will this deck function" is a computable question: the chance of opening at least one
//! starter and at least one hand trap, of two bricks or more, of seeing the one-of. Exact, not simulated: a
//! multivariate hypergeometric over the hand's compositions across the constrained groups, a few hundred terms at
//! worst, with multiplicative binomials in `f64`.
//!
//! The sums are of doubles, so their order is part of the answer: groups are visited in the order their
//! constraints were first named, as Kotlin's `groupBy` keeps them, and every product is formed left to right. `Int`
//! arithmetic wraps here as it does there.
//!
//! Parity lane: `hand-odds`, bit for bit.

pub mod goal_count;
pub mod hand_goal;
pub(crate) mod look;
pub(crate) mod name_list;

use std::collections::BTreeMap;

/// A requirement on one group in the opening hand: between `min` and `max` copies of it, both included.
/// "At least one starter" is `min` 1 and `max` the hand; "no bricks" is 0 and 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandConstraint {
    /// The group's key.
    pub group_key: String,
    /// The fewest copies.
    pub min: i32,
    /// The most copies.
    pub max: i32,
}

/// Constraints that must all hold at once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HandQuery {
    /// The constraints. Several on one group are met together: "at least 1" and "at most 2" are 1 to 2.
    pub constraints: Vec<HandConstraint>,
}

struct Merged {
    min: i32,
    max: i32,
    size: i32,
}

/// `HandOdds.probability`: the chance that a `hand_size`-card hand from a `deck_size`-card deck meets every
/// constraint of `query`.
///
/// `group_sizes` gives each constrained group's count in the deck. Cards in no constrained group are "the rest"; a
/// constraint on a group the map does not have is a constraint on an empty group.
#[must_use]
pub fn probability(group_sizes: &BTreeMap<String, i32>, deck_size: i32, hand_size: i32, query: &HandQuery) -> f64 {
    if deck_size <= 0 {
        return 0.0;
    }
    // `coerceIn(0, deckSize)`.
    let hand = hand_size.clamp(0, deck_size);
    if hand == 0 {
        return if query.constraints.iter().all(|c| c.min <= 0) { 1.0 } else { 0.0 };
    }

    // Constraints on one group meet by intersection, the groups in the order they were first named.
    let mut keys: Vec<&str> = Vec::new();
    let mut merged: Vec<Merged> = Vec::new();
    for constraint in &query.constraints {
        if let Some(at) = keys.iter().position(|key| *key == constraint.group_key) {
            merged[at].min = merged[at].min.max(constraint.min);
            merged[at].max = merged[at].max.min(constraint.max);
        } else {
            keys.push(&constraint.group_key);
            let size = group_sizes.get(&constraint.group_key).copied().unwrap_or(0).max(0);
            merged.push(Merged { min: constraint.min, max: constraint.max, size });
        }
    }
    for group in &mut merged {
        group.min = group.min.max(0);
    }

    // An `Int` sum in Kotlin, which wraps: two groups of the largest Int are "-2" cards together.
    let constrained_total = merged.iter().fold(0_i32, |sum, group| sum.wrapping_add(group.size));
    if constrained_total > deck_size {
        return 0.0;
    }
    let rest = deck_size.wrapping_sub(constrained_total);

    let denominator = binomial(deck_size, hand);
    if denominator <= 0.0 {
        return 0.0;
    }

    let mut favourable = 0.0;
    visit(&merged, hand, rest, 0, 0, 1.0, &mut favourable);
    (favourable / denominator).clamp(0.0, 1.0)
}

/// Depth-first over how many of each constrained group the hand holds.
fn visit(merged: &[Merged], hand: i32, rest: i32, index: usize, drawn: i32, product: f64, favourable: &mut f64) {
    if product == 0.0 {
        return;
    }
    let Some(group) = merged.get(index) else {
        let from_rest = hand - drawn;
        if from_rest < 0 || from_rest > rest {
            return;
        }
        *favourable += product * binomial(rest, from_rest);
        return;
    };
    let high = group.max.min(group.size).min(hand - drawn);
    for k in group.min..=high {
        visit(merged, hand, rest, index + 1, drawn + k, product * binomial(group.size, k), favourable);
    }
}

/// `HandOdds.binomial`: C(n, k) as a double, in multiplicative form. Zero outside 0 to n.
#[must_use]
pub fn binomial(n: i32, k: i32) -> f64 {
    if k < 0 || k > n {
        return 0.0;
    }
    let kk = k.min(n - k);
    let mut result = 1.0;
    for i in 1..=kk {
        result = result * f64::from(n - kk + i) / f64::from(i);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn constraint(key: &str, min: i32, max: i32) -> HandConstraint {
        HandConstraint { group_key: key.to_string(), min, max }
    }

    fn sizes(groups: &[(&str, i32)]) -> BTreeMap<String, i32> {
        groups.iter().map(|(key, size)| ((*key).to_string(), *size)).collect()
    }

    #[test]
    fn binomials() {
        assert_eq!(binomial(5, 2).to_bits(), 10.0_f64.to_bits());
        assert_eq!(binomial(40, 5).to_bits(), 658_008.0_f64.to_bits());
        assert_eq!(binomial(60, 6).to_bits(), 50_063_860.0_f64.to_bits());
        assert_eq!(binomial(4, -1).to_bits(), 0.0_f64.to_bits());
        assert_eq!(binomial(4, 5).to_bits(), 0.0_f64.to_bits());
        assert_eq!(binomial(0, 0).to_bits(), 1.0_f64.to_bits());
        assert!(binomial(1030, 515).is_infinite());
    }

    #[test]
    fn one_starter_of_twelve_in_forty() {
        // 1 - C(28,5) / C(40,5).
        let p = probability(
            &sizes(&[("starter", 12)]),
            40,
            5,
            &HandQuery { constraints: vec![constraint("starter", 1, 5)] },
        );
        assert!((p - (1.0 - 98_280.0 / 658_008.0)).abs() < 1e-12, "{p}");
    }

    #[test]
    fn the_edges() {
        let one = HandQuery { constraints: vec![constraint("a", 1, 5)] };
        let none = HandQuery { constraints: vec![constraint("a", 0, 5)] };
        let a = sizes(&[("a", 3)]);
        assert_eq!(probability(&a, 0, 5, &one).to_bits(), 0.0_f64.to_bits(), "an empty deck");
        assert_eq!(probability(&a, 40, 0, &one).to_bits(), 0.0_f64.to_bits(), "no hand, one asked");
        assert_eq!(probability(&a, 40, 0, &none).to_bits(), 1.0_f64.to_bits(), "no hand, nothing asked");
        assert_eq!(probability(&a, 40, 5, &HandQuery::default()).to_bits(), 1.0_f64.to_bits(), "nothing asked");
        let impossible = HandQuery { constraints: vec![constraint("a", 3, 5), constraint("a", 0, 2)] };
        assert_eq!(probability(&sizes(&[("a", 12)]), 40, 5, &impossible).to_bits(), 0.0_f64.to_bits());
    }

    #[test]
    fn sizes_that_overflow_an_int_wrap_as_kotlins_do() {
        let query = HandQuery { constraints: vec![constraint("a", 0, 5), constraint("b", 0, 5)] };
        let p = probability(&sizes(&[("a", i32::MAX), ("b", i32::MAX)]), 60, 5, &query);
        assert!(p.is_finite(), "{p}");
    }
}
