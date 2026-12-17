//! `core/shootout/bench/ShootoutResults.kt`'s `holm` and `CALL_ALPHA`.
//!
//! Parity lane: `mapper-compare`.

use crate::duel::search::regret::jcompare;

/// `ShootoutResults.CALL_ALPHA`: the family-wise error over every call.
pub const CALL_ALPHA: f64 = 0.05;

/// `holm(p, alpha)`: Holm's step-down, which of `p` are kept at `alpha`. The p values in rising order, the first of
/// equals first, and the first one past its line stops the rest.
#[must_use]
pub fn holm(p: &[f64], alpha: f64) -> Vec<bool> {
    let mut order: Vec<usize> = (0..p.len()).collect();
    order.sort_by(|a, b| jcompare(p[*a], p[*b]));
    let mut kept = vec![false; p.len()];
    let size = p.len();
    for (rank, i) in order.into_iter().enumerate() {
        let left = f64::from(i32::try_from(size - rank).expect("a few"));
        if p[i] > alpha / left {
            break;
        }
        kept[i] = true;
    }
    kept
}
