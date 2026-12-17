//! `core/duel/mapper/train/TrainGate.kt`'s `wilson`: a share's 95 % Wilson interval, plain arithmetic and a square
//! root, so bit for bit. The gate itself is R7's.
//!
//! Parity lanes: `mapper-run`, `mapper-compare`.

/// `TrainGate.wilson(p, n, z)`: the Wilson interval of share `p` of `n`.
#[must_use]
pub fn wilson(p: f64, n: i32, z: f64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let nf = f64::from(n);
    let z2 = z * z;
    let d = 1.0 + z2 / nf;
    let centre = (p + z2 / f64::from(2_i32.wrapping_mul(n))) / d;
    let half = z * (p * (1.0 - p) / nf + z2 / (4.0 * nf * nf)).sqrt() / d;
    (at_least(centre - half, 0.0), at_most(centre + half, 1.0))
}

/// Kotlin's `coerceAtLeast`: a NaN stays.
fn at_least(x: f64, least: f64) -> f64 {
    if x < least { least } else { x }
}

/// Kotlin's `coerceAtMost`: a NaN stays.
fn at_most(x: f64, most: f64) -> f64 {
    if x > most { most } else { x }
}
