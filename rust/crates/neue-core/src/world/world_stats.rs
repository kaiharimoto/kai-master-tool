//! `core/world/WorldStats.kt`'s `normalCdf`, which Shootout's calls read; the rest is R7.6a's.
//!
//! Parity lane: `shootout-results`.

/// `normalCdf(z)`: Abramowitz and Stegun's 7.1.26.
#[must_use]
pub fn normal_cdf(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.327_591_1 * z.abs() / 2.0_f64.sqrt());
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t + 0.254_829_592)
            * t
            * (-z * z / 2.0).exp();
    if z >= 0.0 { 0.5 * (1.0 + y) } else { 0.5 * (1.0 - y) }
}
