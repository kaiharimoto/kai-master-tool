//! `core/shootout/math/Logistic.kt`: the logistic curve every value is read through, and the normal quantiles of the
//! reported ranges.
//!
//! `exp` and `ln` are [`super::everywhere`]'s, the same number on every system, where Kotlin's are the JVM's `Math`: the two
//! may differ in the last place, so the lanes hold these within a tolerance (`docs/rust/R4.md`).
//!
//! Parity lane: `shootout-math`.

use crate::shootout::math::everywhere::{exp, ln};

/// `Logistic`: a hand's value is a log-odds, its win chance the curve at that value (Phase S §2).
pub struct Logistic;

impl Logistic {
    /// `of`: 1 / (1 + e^-x), computed so neither tail overflows.
    pub fn of(x: f64) -> f64 {
        if x >= 0.0 {
            1.0 / (1.0 + exp(-x))
        } else {
            let it = exp(x);
            it / (1.0 + it)
        }
    }

    /// `slope`: the curve's slope at x.
    pub fn slope(x: f64) -> f64 {
        let it = Self::of(x);
        it * (1.0 - it)
    }

    /// `logOf`: ln of the curve at x, exact in the far tail where the curve itself rounds to 0.
    pub fn log_of(x: f64) -> f64 {
        if x >= 0.0 { -ln(1.0 + exp(-x)) } else { x - ln(1.0 + exp(x)) }
    }

    /// `logit`: where the curve reaches `p`.
    pub fn logit(p: f64) -> f64 {
        ln(p / (1.0 - p))
    }
}

/// `Normal`: two-sided normal quantiles for the ranges the shootout reports.
pub struct Normal;

impl Normal {
    /// The 80 % range is the estimate ± this many standard deviations.
    pub const Z80: f64 = 1.281_551_565_544_600_4;

    /// The 95 % range is the estimate ± this many standard deviations.
    pub const Z95: f64 = 1.959_963_984_540_054;
}
