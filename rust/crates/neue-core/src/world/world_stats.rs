//! `core/world/WorldStats.kt`: the statistics a world's scripts lean on. Shootout's calls read `normalCdf`; the exam's
//! score, the advisor's calibration, the teach-back and the misplay finder read `wilson`.
//!
//! Parity lanes: `world-stats`, `shootout-results`, `misplay-review`, `swarm-journal`, `swarm-rate`.

use crate::ai::{count, double_to_int};
use crate::everywhere::{exp, ln, sin};
use crate::shootout::{max_of, min_of};

/// `mean(xs)`: not a number for none.
#[must_use]
pub fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() { f64::NAN } else { sum(xs.iter().copied()) / count(xs.len()) }
}

/// `sum()`, from nought, in order.
fn sum(xs: impl Iterator<Item = f64>) -> f64 {
    xs.fold(0.0, |a, b| a + b)
}

/// `variance(xs)`: the sample's, over one fewer.
#[must_use]
pub fn variance(xs: &[f64]) -> f64 {
    if xs.len() < 2 {
        return 0.0;
    }
    let m = mean(xs);
    sum(xs.iter().map(|x| (x - m) * (x - m))) / count(xs.len() - 1)
}

/// `sd(xs)`.
#[must_use]
pub fn sd(xs: &[f64]) -> f64 {
    variance(xs).sqrt()
}

/// `quantile(xs, q)`: interpolated between the order statistics (type 7, R's default).
#[must_use]
pub fn quantile(xs: &[f64], q: f64) -> f64 {
    if xs.is_empty() {
        return f64::NAN;
    }
    let mut s = xs.to_vec();
    s.sort_by(f64::total_cmp);
    let h = count(s.len() - 1) * q.clamp(0.0, 1.0);
    // Not a number is the first place, as `toInt` has it.
    let lo = usize::try_from(double_to_int(h.floor())).unwrap_or(0);
    let hi = (lo + 1).min(s.len() - 1);
    s[lo] + (h - count(lo)) * (s[hi] - s[lo])
}

/// `median(xs)`.
#[must_use]
pub fn median(xs: &[f64]) -> f64 {
    quantile(xs, 0.5)
}

/// `histogram(xs, bins)`: equal bins from the least value to the greatest, their left edges and counts, the last closed.
#[must_use]
pub fn histogram(xs: &[f64], bins: i32) -> (Vec<f64>, Vec<i32>) {
    let n = bins.clamp(1, 200);
    let mut counts = vec![0; usize::try_from(n).unwrap_or(1)];
    let (Some(lo), Some(hi)) = (xs.iter().copied().reduce(min_of), xs.iter().copied().reduce(max_of)) else {
        return ((0..n).map(f64::from).collect(), counts);
    };
    let width = if hi > lo { (hi - lo) / f64::from(n) } else { 1.0 };
    for x in xs {
        let at = double_to_int((x - lo) / width).clamp(0, n - 1);
        counts[usize::try_from(at).unwrap_or(0)] += 1;
    }
    ((0..n).map(|i| lo + f64::from(i) * width).collect(), counts)
}

/// `correlation(xs, ys)`, over as many as both have.
#[must_use]
pub fn correlation(xs: &[f64], ys: &[f64]) -> f64 {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return f64::NAN;
    }
    let (mx, my) = (mean(&xs[..n]), mean(&ys[..n]));
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in xs.iter().zip(ys) {
        let (dx, dy) = (x - mx, y - my);
        sxy += dx * dy;
        sxx += dx * dx;
        syy += dy * dy;
    }
    if sxx == 0.0 || syy == 0.0 { f64::NAN } else { sxy / (sxx * syy).sqrt() }
}

/// `binomPmf(n, k, p)`: the chance of just `k` of `n`.
#[must_use]
pub fn binom_pmf(n: i32, k: i32, p: f64) -> f64 {
    let sure = |hit: bool| if hit { 1.0 } else { 0.0 };
    if k < 0 || k > n {
        0.0
    } else if p <= 0.0 {
        sure(k == 0)
    } else if p >= 1.0 {
        sure(k == n)
    } else {
        exp(ln_choose(n, k) + f64::from(k) * ln(p) + f64::from(n - k) * ln(1.0 - p))
    }
}

/// `binomCdf(n, k, p)`: the chance of `k` of `n` or fewer.
#[must_use]
pub fn binom_cdf(n: i32, k: i32, p: f64) -> f64 {
    sum((0..=k.min(n)).map(|i| binom_pmf(n, i, p))).clamp(0.0, 1.0)
}

/// `WorldStats.ChiSquare`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChiSquare {
    /// The statistic.
    pub statistic: f64,
    /// Its degrees of freedom.
    pub df: i32,
    /// The chance of one as large by luck.
    pub p: f64,
}

/// `chiSquare(observed, expected)`: Pearson's goodness of fit, the expected counts scaled to the same total.
///
/// # Errors
///
/// Counts that do not match, fewer than two, or none expected.
pub fn chi_square(observed: &[f64], expected: &[f64]) -> Result<ChiSquare, &'static str> {
    if observed.len() != expected.len() || observed.len() < 2 {
        return Err("chi-square needs two or more matching counts");
    }
    let total = sum(observed.iter().copied());
    let etotal = sum(expected.iter().copied());
    // Not a number is not above nought either.
    if etotal.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return Err("expected counts must not all be zero");
    }
    let part = |(o, e): (&f64, &f64)| {
        let scaled = e * total / etotal;
        if scaled > 0.0 { (o - scaled) * (o - scaled) / scaled } else { 0.0 }
    };
    let statistic = sum(observed.iter().zip(expected).map(part));
    let df = i32::try_from(observed.len() - 1).unwrap_or(i32::MAX);
    Ok(ChiSquare { statistic, df, p: 1.0 - gamma_p(f64::from(df) / 2.0, statistic / 2.0) })
}

/// `lnChoose(n, k)`.
#[must_use]
pub fn ln_choose(n: i32, k: i32) -> f64 {
    ln_gamma(f64::from(n) + 1.0) - ln_gamma(f64::from(k) + 1.0) - ln_gamma(f64::from(n - k) + 1.0)
}

/// `lnGamma(x)`: Lanczos' (g = 7, n = 9).
#[must_use]
#[allow(clippy::excessive_precision)] // Kotlin's own digits.
pub fn ln_gamma(x: f64) -> f64 {
    use std::f64::consts::PI;
    const C: [f64; 9] = [
        0.999_999_999_999_809_93,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_13,
        -176.615_029_162_140_59,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_571_6e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return ln(PI / sin(PI * x)) - ln_gamma(1.0 - x);
    }
    let xx = x - 1.0;
    let t = xx + 7.0 + 0.5;
    let a = (1..9).fold(C[0], |a, i| a + C[i] / (xx + count(i)));
    0.5 * ln(2.0 * PI) + (xx + 0.5) * ln(t) - t + ln(a)
}

/// `gammaP(a, x)`: the regularised lower incomplete gamma, a series below `a + 1` and a continued fraction above.
#[must_use]
pub fn gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    // Kotlin's `if (x < a + 1)`: not a number takes the fraction.
    if x < a + 1.0 {
        let mut sum = 1.0 / a;
        let mut term = sum;
        let mut n = a;
        for _ in 0..500 {
            if term.abs() < sum.abs() * 1e-15 {
                break;
            }
            n += 1.0;
            term *= x / n;
            sum += term;
        }
        (sum * exp(-x + a * ln(x) - ln_gamma(a))).clamp(0.0, 1.0)
    } else {
        1.0 - gamma_qcf(a, x)
    }
}

#[allow(clippy::many_single_char_names)] // Lentz's own names.
fn gamma_qcf(a: f64, x: f64) -> f64 {
    let tiny = 1e-300;
    let not_nought = |v: f64| if v.abs() < tiny { tiny } else { v };
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / tiny;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..=500 {
        let i = f64::from(i);
        let an = -i * (i - a);
        b += 2.0;
        d = 1.0 / not_nought(an * d + b);
        c = not_nought(b + an / c);
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    (exp(-x + a * ln(x) - ln_gamma(a)) * h).clamp(0.0, 1.0)
}

/// `normalCdf(z)`: Abramowitz and Stegun's 7.1.26.
#[must_use]
pub fn normal_cdf(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.327_591_1 * z.abs() / 2.0_f64.sqrt());
    let y = 1.0
        - (((((1.061_405_429 * t - 1.453_152_027) * t) + 1.421_413_741) * t - 0.284_496_736) * t + 0.254_829_592)
            * t
            * exp(-z * z / 2.0);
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
    let (low, high) = (centre - half, centre + half);
    // `coerceAtLeast` and `coerceAtMost`: more wins than games is no number, and stays none.
    (if low < 0.0 { 0.0 } else { low }, if high > 1.0 { 1.0 } else { high })
}

/// `wilson`'s own `z`: 95 %.
pub const Z95: f64 = 1.96;

/// [`wilson`] of two lists' lengths.
#[must_use]
pub fn wilson_of(k: usize, n: usize, z: f64) -> (f64, f64) {
    let whole = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    wilson(whole(k), whole(n), z)
}
