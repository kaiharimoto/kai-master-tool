//! `core/duel/mapper/train/TrainGate.kt`'s `wilson`: a share's 95 % Wilson interval, plain arithmetic and a square
//! root, so bit for bit. The gate itself is R7's.
//!
//! Parity lanes: `mapper-run`, `mapper-compare`.

use crate::ai;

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

/// `TrainGate.spend(k)`: what attempt `k` may spend of the 5 %: every attempt there will ever be spends no more than it
/// together.
#[must_use]
pub fn spend(k: i32) -> f64 {
    let n = f64::from(k.max(1));
    0.05 / (n * (n + 1.0))
}

/// `TrainGate.percent(p)`: a small chance as a percentage, to two figures and never in E notation.
#[must_use]
pub fn percent(p: f64) -> String {
    let pc = p * 100.0;
    if pc <= 0.0 {
        return "0 %".to_string();
    }
    let digits = ai::double_to_int(pc.log10().floor());
    let digits = usize::try_from(1_i32.wrapping_sub(digits)).unwrap_or(0);
    let scale = 10.0_f64.powi(i32::try_from(digits).unwrap_or(i32::MAX));
    let whole = format!("{:0>1$}", ai::double_to_long((pc * scale).round_ties_even()), digits + 1);
    let (head, tail) = whole.split_at(whole.len() - digits);
    let text = if digits == 0 { whole.clone() } else { format!("{head}.{tail}") };
    let text = if digits == 0 { text.as_str() } else { text.trim_end_matches('0').trim_end_matches('.') };
    format!("{text} %")
}
