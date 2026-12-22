//! `FieldBuilder.similarity` of `core/ai/meta`, borrowed: the field itself is the meta's slice.
//!
//! Parity lane: `prep-odds`.

use crate::model::card::CardId;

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
