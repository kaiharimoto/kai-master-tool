//! Two pieces of `core/ai/meta` Prep reads, whose slice is Ai's: `FieldBuilder.similarity` and `FieldShares.newcombe`.
//!
//! Parity lane: `prep-odds`.

use super::test_stats::Rate;
use crate::model::card::CardId;
use crate::shootout::double;

/// `FieldBuilder.similarity(a, b, weights)`: weighted Jaccard, a card with no weight counting 1. Each side its distinct
/// cards in order, since the sums are taken in it.
#[must_use]
pub fn similarity(a: &[CardId], b: &[CardId], weights: &[(CardId, f64)]) -> f64 {
    let mut shared = 0.0;
    let mut either = 0.0;
    for (at, c) in a.iter().chain(b).enumerate() {
        let (in_a, in_b) = (a.contains(c), b.contains(c));
        if at >= a.len() && in_a {
            continue;
        }
        let w = weights.iter().find(|(id, _)| id == c).map_or(1.0, |(_, w)| *w);
        either += w;
        if in_a && in_b {
            shared += w;
        }
    }
    if either == 0.0 { 1.0 } else { shared / either }
}

/// `FieldShares.newcombe(x1, n1, x2, n2, z)`: Newcombe's method 10 for two independent proportions, p2 less p1.
#[must_use]
pub fn newcombe(one: Rate, two: Rate, z: f64) -> (f64, f64) {
    if one.games == 0 || two.games == 0 {
        return (-1.0, 1.0);
    }
    let p1 = double(one.wins) / double(one.games);
    let p2 = double(two.wins) / double(two.games);
    let (l1, u1) = one.wilson(z);
    let (l2, u2) = two.wilson(z);
    let d = p2 - p1;
    let low = d - ((p2 - l2) * (p2 - l2) + (u1 - p1) * (u1 - p1)).sqrt();
    let high = d + ((u2 - p2) * (u2 - p2) + (p1 - l1) * (p1 - l1)).sqrt();
    (low.clamp(-1.0, 1.0), high.clamp(-1.0, 1.0))
}
