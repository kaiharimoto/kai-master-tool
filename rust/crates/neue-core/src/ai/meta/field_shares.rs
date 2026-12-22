//! `core/ai/meta/FieldShares.kt`, borrowed: only [`newcombe`]. The field's shares are the meta's slice.
//!
//! Parity lane: `ai-proposals`.

use crate::prep::test_stats::Rate;

/// `FieldShares.newcombe(x1, n1, x2, n2, z)`: Newcombe's method 10, the difference p2 − p1 of two independent
/// proportions, each by its Wilson limits.
#[must_use]
pub fn newcombe(x1: i32, n1: i32, x2: i32, n2: i32, z: f64) -> (f64, f64) {
    if n1 == 0 || n2 == 0 {
        return (-1.0, 1.0);
    }
    let (one, two) = (Rate { wins: x1, games: n1 }, Rate { wins: x2, games: n2 });
    let (p1, p2) = (one.pct(), two.pct());
    let ((l1, u1), (l2, u2)) = (one.wilson(z), two.wilson(z));
    let d = p2 - p1;
    let low = d - ((p2 - l2) * (p2 - l2) + (u1 - p1) * (u1 - p1)).sqrt();
    let high = d + ((u2 - p2) * (u2 - p2) + (p1 - l1) * (p1 - l1)).sqrt();
    (low.clamp(-1.0, 1.0), high.clamp(-1.0, 1.0))
}
