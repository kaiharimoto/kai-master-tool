//! `core/ai/meta/FieldProfile.kt`'s `FieldProfiles.atLeast`: the chance of at least k hits, exactly, by products and
//! quotients in Kotlin's order.
//!
//! Parity lane: `mapper-compare`.

/// `FieldProfiles.atLeast(size, hits, draw, k)`: at least `k` hits drawing `draw` cards from `size` holding `hits`.
#[must_use]
pub fn at_least(size: i32, hits: i32, draw: i32, k: i32) -> f64 {
    if size <= 0 || draw > size {
        return 0.0;
    }
    let mut below = 0.0;
    for x in 0..k {
        below += exactly(size, hits.clamp(0, size), draw, x);
    }
    (1.0 - below).clamp(0.0, 1.0)
}

fn exactly(n: i32, k: i32, draw: i32, x: i32) -> f64 {
    if x > k || draw - x > n - k || x < 0 {
        return 0.0;
    }
    choose(k, x) * choose(n - k, draw - x) / choose(n, draw)
}

fn choose(n: i32, k: i32) -> f64 {
    if k < 0 || k > n {
        return 0.0;
    }
    let mut r = 1.0;
    for i in 0..k.min(n - k) {
        r = r * f64::from(n - i) / f64::from(i + 1);
    }
    r
}
