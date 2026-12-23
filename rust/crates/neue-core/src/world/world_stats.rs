//! `core/world/WorldStats.kt`'s `normalCdf`, which Shootout's calls read, and `wilson`, which the exam's score, the
//! advisor's calibration, the teach-back and the misplay finder read; the rest is R7.6a's.
//!
//! Parity lanes: `shootout-results`, `misplay-review`, `swarm-journal`, `swarm-rate`.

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

/// `WorldStats.wilson(k, n, z)`: where the true share of `k` in `n` lies, by Wilson's interval.
#[must_use]
pub fn wilson(k: i32, n: i32, z: f64) -> (f64, f64) {
    if n <= 0 {
        return (0.0, 1.0);
    }
    let many = f64::from(n);
    let p = f64::from(k) / many;
    let z2 = z * z;
    let centre = (p + z2 / f64::from(2_i32.wrapping_mul(n))) / (1.0 + z2 / many);
    let half = z * (p * (1.0 - p) / many + z2 / (4.0 * many * many)).sqrt() / (1.0 + z2 / many);
    ((centre - half).max(0.0), (centre + half).min(1.0))
}

/// `wilson`'s own `z`: 95 %.
pub const Z95: f64 = 1.96;

/// [`wilson`] of two lists' lengths.
#[must_use]
pub fn wilson_of(k: usize, n: usize, z: f64) -> (f64, f64) {
    let whole = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    wilson(whole(k), whole(n), z)
}
