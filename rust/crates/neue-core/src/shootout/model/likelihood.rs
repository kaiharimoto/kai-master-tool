//! `core/shootout/model/Likelihood.kt`: how likely one answer is, and its exact first and second derivatives over
//! the few numbers it reads (Phase S §2). [`super::posterior::Posterior`] spreads them over the parameters.
//!
//! Kotlin's object is `internal`; the port's is public so a lane can ask it.
//!
//! Parity lane: `shootout-fit`.

use crate::shootout::math::everywhere::{exp, ln};
use crate::shootout::math::logistic::Logistic;
use crate::shootout::{at_least, max_of};

/// `Likelihood`.
pub struct Likelihood;

/// `MIN_P`: the smallest band probability kept, so an answer the model thinks impossible costs a lot, not infinity.
const MIN_P: f64 = 1e-300;

impl Likelihood {
    /// `ordinal`: a five-point answer. The judge reads the hand's value `eta` with logistic noise of precision
    /// e^`log_precision` and answers the band it falls in; `lower` and `upper` are the band's cut-offs (∓∞ at the
    /// ends). Fills `d` (4) and `h` (16) over the value, the lower cut-off, the upper cut-off and the log precision.
    /// Returns ln P(answer), or −∞ when the cut-offs are out of order.
    pub fn ordinal(eta: f64, lower: f64, upper: f64, log_precision: f64, d: &mut [f64], h: &mut [f64]) -> f64 {
        d[..4].fill(0.0);
        h[..16].fill(0.0);
        let lam = exp(log_precision);
        let has_upper = upper != f64::INFINITY;
        let has_lower = lower != f64::NEG_INFINITY;
        if has_upper && has_lower && upper <= lower {
            return f64::NEG_INFINITY;
        }
        let a = if has_upper { lam * (upper - eta) } else { f64::INFINITY };
        let b = if has_lower { lam * (lower - eta) } else { f64::NEG_INFINITY };

        // The band's probability, from whichever tail keeps its digits.
        let log_l = if !has_upper {
            Logistic::log_of(-b)
        } else if !has_lower {
            Logistic::log_of(a)
        } else if b >= 0.0 {
            ln(at_least(Logistic::of(-b) - Logistic::of(-a), MIN_P))
        } else {
            ln(at_least(Logistic::of(a) - Logistic::of(b), MIN_P))
        };
        let l = exp(log_l);

        // ∂a and ∂b over (value, lower, upper, log precision), and their second derivatives.
        let fa = if has_upper { Logistic::slope(a) } else { 0.0 };
        let fb = if has_lower { Logistic::slope(b) } else { 0.0 };
        let fpa = if has_upper { fa * (Logistic::of(-a) - Logistic::of(a)) } else { 0.0 };
        let fpb = if has_lower { fb * (Logistic::of(-b) - Logistic::of(b)) } else { 0.0 };
        let da = [-lam, 0.0, lam, if has_upper { a } else { 0.0 }];
        let db = [-lam, lam, 0.0, if has_lower { b } else { 0.0 }];
        for v in 0..4 {
            d[v] = (fa * da[v] - fb * db[v]) / l;
        }
        for v in 0..4 {
            for w in 0..4 {
                let daa = second(v, w, lam, if has_upper { a } else { 0.0 }, true);
                let dbb = second(v, w, lam, if has_lower { b } else { 0.0 }, false);
                h[v * 4 + w] = (fpa * da[v] * da[w] + fa * daa - fpb * db[v] * db[w] - fb * dbb) / l - d[v] * d[w];
            }
        }
        log_l
    }

    /// `compared`: the left hand is preferred with chance logistic(e^`log_precision` × `difference`), the difference
    /// being left's value less right's. Fills `d` (2) and `h` (4) over the difference and the log precision.
    pub fn compared(difference: f64, left_preferred: bool, log_precision: f64, d: &mut [f64], h: &mut [f64]) -> f64 {
        let lam = exp(log_precision);
        let y = if left_preferred { 1.0 } else { -1.0 };
        let z = lam * difference;
        let lz = y * Logistic::of(-y * z);
        let lzz = -Logistic::slope(z);
        let zv = [lam, z];
        let zvw = [0.0, lam, lam, z];
        for v in 0..2 {
            d[v] = lz * zv[v];
        }
        for v in 0..2 {
            for w in 0..2 {
                h[v * 2 + w] = lzz * zv[v] * zv[w] + lz * zvw[v * 2 + w];
            }
        }
        Logistic::log_of(y * z)
    }

    /// `withLapse`: an answer that may also be a slip, P' = (1 − `lapse`) P + `lapse` × `chance`. Rewrites the `m`
    /// local derivatives of ln P into those of ln P' and returns ln P'.
    pub fn with_lapse(log_l: f64, chance: f64, lapse: f64, d: &mut [f64], h: &mut [f64], m: usize) -> f64 {
        if lapse == 0.0 || log_l == f64::NEG_INFINITY {
            return log_l;
        }
        let l = exp(log_l);
        let mixed = (1.0 - lapse) * l + lapse * chance;
        let r = (1.0 - lapse) * l / mixed;
        for v in 0..m {
            for w in 0..m {
                let dd = d[v] * d[w];
                h[v * m + w] = r * (h[v * m + w] + dd) - r * r * dd;
            }
        }
        for slot in &mut d[..m] {
            *slot *= r;
        }
        ln(mixed)
    }

    /// `answerChances`: the chance of each of the five answers for a hand of value `eta`.
    pub fn answer_chances(eta: f64, cuts: &[f64], log_precision: f64) -> [f64; 5] {
        let lam = exp(log_precision);
        let mut out = [0.0; 5];
        let mut below = 0.0;
        for k in 0..4 {
            let at = Logistic::of(lam * (cuts[k] - eta));
            out[k] = at_least(at - below, 0.0);
            below = max_of(below, at);
        }
        out[4] = at_least(1.0 - below, 0.0);
        out
    }

    /// `ordinalInformation`: Fisher's information about a hand's value in one five-point answer.
    pub fn ordinal_information(eta: f64, cuts: &[f64], log_precision: f64) -> f64 {
        let lam = exp(log_precision);
        let mut info = 0.0;
        let mut prev_f = 0.0;
        let mut prev_slope = 0.0;
        for k in 0..=4 {
            let f = if k < 4 { Logistic::of(lam * (cuts[k] - eta)) } else { 1.0 };
            let slope = if k < 4 { lam * Logistic::slope(lam * (cuts[k] - eta)) } else { 0.0 };
            let p = f - prev_f;
            let dp = -(slope - prev_slope);
            if p > 1e-12 {
                info += dp * dp / p;
            }
            prev_f = f;
            prev_slope = slope;
        }
        info
    }

    /// `compareInformation`: Fisher's information about a difference of values in one comparison.
    pub fn compare_information(difference: f64, log_precision: f64) -> f64 {
        let lam = exp(log_precision);
        lam * lam * Logistic::slope(lam * difference)
    }
}

/// `second`: ∂²(λ(cut − η)) over two local variables: only the log precision bends it.
fn second(v: usize, w: usize, lam: f64, x: f64, upper_side: bool) -> f64 {
    let cut = if upper_side { 2 } else { 1 };
    if v == 3 && w == 3 {
        x
    } else if (v == 0 && w == 3) || (v == 3 && w == 0) {
        -lam
    } else if (v == cut && w == 3) || (v == 3 && w == cut) {
        lam
    } else {
        0.0
    }
}
