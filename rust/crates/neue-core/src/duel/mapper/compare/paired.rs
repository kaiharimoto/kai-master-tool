//! `core/duel/mapper/compare/Paired.kt`: two versions of a deck on the same hands, each hand a pair of answers, and the
//! question "is B better" asked of the pairs.
//!
//! Plain arithmetic and square roots are Kotlin's to the bit. Two values pass through `ln`, `exp` or `pow`, and are
//! held within a tolerance: the exact `McNemar` test ([`mcnemar`]) and Newcombe's interval when no hand changed (its
//! bound `1 − 0.025^(1/n)`). Whatever is decided from them is exact.
//!
//! Parity lane: `mapper-compare`.

use crate::everywhere::{exp, ln, pow};
use crate::kotlin;

use super::super::train::train_gate;

/// `HandAnswer`: a hand reached a board that passes the ask, did not, or its map ran out undecided.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandAnswer {
    /// `YES`.
    Yes,
    /// `NO`.
    No,
    /// `UNDECIDED`.
    Undecided,
}

/// `Paired.Verdict`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// `NOTHING`.
    Nothing,
    /// `B_BETTER`.
    BBetter,
    /// `A_BETTER`.
    ABetter,
    /// `ALIKE`.
    Alike,
    /// `UNSURE`.
    Unsure,
}

/// `Paired`: the four paired counts, with the hands either version left undecided counted apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(missing_docs)]
pub struct Paired {
    pub both: i32,
    pub only_a: i32,
    pub only_b: i32,
    pub neither: i32,
    pub undecided_a: i32,
    pub undecided_b: i32,
    pub swing_a: i32,
    pub swing_b: i32,
}

impl Paired {
    /// `hands`.
    #[must_use]
    pub fn hands(&self) -> i32 {
        self.both.wrapping_add(self.only_a).wrapping_add(self.only_b).wrapping_add(self.neither)
    }

    /// `a`: A's share.
    #[must_use]
    pub fn a(&self) -> f64 {
        let n = self.hands();
        if n == 0 { 0.0 } else { f64::from(self.both.wrapping_add(self.only_a)) / f64::from(n) }
    }

    /// `b`: B's share.
    #[must_use]
    pub fn b(&self) -> f64 {
        let n = self.hands();
        if n == 0 { 0.0 } else { f64::from(self.both.wrapping_add(self.only_b)) / f64::from(n) }
    }

    /// `difference`: B less A, as a share of the hands.
    #[must_use]
    pub fn difference(&self) -> f64 {
        let n = self.hands();
        if n == 0 { 0.0 } else { f64::from(self.only_b.wrapping_sub(self.only_a)) / f64::from(n) }
    }

    /// `discordant`.
    #[must_use]
    pub fn discordant(&self) -> i32 {
        self.only_a.wrapping_add(self.only_b)
    }

    /// `interval`: Newcombe's method 10.
    #[must_use]
    pub fn interval(&self) -> (f64, f64) {
        newcombe(self.both, self.only_a, self.only_b, self.neither, 1.96)
    }

    /// `pValue`: the exact two-sided `McNemar` test.
    #[must_use]
    pub fn p_value(&self) -> f64 {
        mcnemar(self.only_a, self.only_b)
    }

    /// `bounds`: the difference with every undecided hand counted both ways.
    #[must_use]
    pub fn bounds(&self) -> (f64, f64) {
        let n = self.hands();
        if n == 0 {
            return (0.0, 0.0);
        }
        let d = self.difference();
        (d - f64::from(self.undecided_a) / f64::from(n), d + f64::from(self.undecided_b) / f64::from(n))
    }

    /// `settled(close, atLeast)`.
    #[must_use]
    pub fn settled(&self, close: f64, at_least: i32) -> bool {
        if self.hands() < at_least {
            return false;
        }
        let (lo, hi) = self.interval();
        lo > 0.0 || hi < 0.0 || (lo >= -close && hi <= close)
    }

    /// `verdict`.
    #[must_use]
    pub fn verdict(&self) -> Verdict {
        let (lo, hi) = self.interval();
        if self.hands() == 0 {
            Verdict::Nothing
        } else if lo > 0.0 {
            Verdict::BBetter
        } else if hi < 0.0 {
            Verdict::ABetter
        } else if lo >= -CLOSE && hi <= CLOSE {
            Verdict::Alike
        } else {
            Verdict::Unsure
        }
    }

    /// `plus(o)`.
    #[must_use]
    pub fn plus(&self, o: &Self) -> Self {
        Self {
            both: self.both.wrapping_add(o.both),
            only_a: self.only_a.wrapping_add(o.only_a),
            only_b: self.only_b.wrapping_add(o.only_b),
            neither: self.neither.wrapping_add(o.neither),
            undecided_a: self.undecided_a.wrapping_add(o.undecided_a),
            undecided_b: self.undecided_b.wrapping_add(o.undecided_b),
            swing_a: self.swing_a.wrapping_add(o.swing_a),
            swing_b: self.swing_b.wrapping_add(o.swing_b),
        }
    }

    /// `Paired.of(a, b)`: the pairs of two versions' answers, hand by hand.
    ///
    /// # Errors
    ///
    /// Lists of two lengths, where Kotlin's `require` throws.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names: the two lists, the pairs, each pair's answers.
    pub fn of(a: &[HandAnswer], b: &[HandAnswer]) -> Result<Self, String> {
        if a.len() != b.len() {
            return Err("two versions are compared on the same hands".to_string());
        }
        let mut p = Self::default();
        for i in 0..a.len() {
            let x = a[i] == HandAnswer::Yes;
            let y = b[i] == HandAnswer::Yes;
            match (x, y) {
                (true, true) => p.both += 1,
                (true, false) => p.only_a += 1,
                (false, true) => p.only_b += 1,
                (false, false) => p.neither += 1,
            }
            if a[i] == HandAnswer::Undecided {
                p.undecided_a += 1;
                if b[i] != HandAnswer::Undecided {
                    p.swing_a += 1;
                }
            }
            if b[i] == HandAnswer::Undecided {
                p.undecided_b += 1;
                if a[i] != HandAnswer::Undecided {
                    p.swing_b += 1;
                }
            }
        }
        Ok(p)
    }
}

/// `PairedMath.CLOSE`: two versions within a point are alike.
pub const CLOSE: f64 = 0.01;

/// `PairedMath.FIRST_LOOK`: the fewest hands a sequential run looks at before it may stop.
pub const FIRST_LOOK: i32 = 200;

/// Kotlin's `coerceAtLeast` and `coerceAtMost` on doubles: a NaN stays.
fn at_least(x: f64, least: f64) -> f64 {
    if x < least { least } else { x }
}

fn at_most(x: f64, most: f64) -> f64 {
    if x > most { most } else { x }
}

/// `PairedMath.newcombe(both, onlyA, onlyB, neither, z)`: the 95 % interval of B less A for paired data.
#[must_use]
#[allow(clippy::many_single_char_names)] // Kotlin's own short names: the four cells, their total and z.
pub fn newcombe(both: i32, only_a: i32, only_b: i32, neither: i32, z: f64) -> (f64, f64) {
    let n = both + only_a + only_b + neither;
    if n == 0 {
        return (-1.0, 1.0);
    }
    if only_a + only_b == 0 {
        let bound = 1.0 - pow(0.025, 1.0 / f64::from(n));
        return (-bound, bound);
    }
    let nf = f64::from(n);
    let p1 = f64::from(both + only_a) / nf;
    let p2 = f64::from(both + only_b) / nf;
    let (l1, u1) = train_gate::wilson(p1, n, z);
    let (l2, u2) = train_gate::wilson(p2, n, z);
    let (a, b, c, d) = (f64::from(both), f64::from(only_a), f64::from(only_b), f64::from(neither));
    let margins = (a + b) * (c + d) * (a + c) * (b + d);
    let phi = if margins == 0.0 { 0.0 } else { (a * d - b * c) / margins.sqrt() };
    let theta = p2 - p1;
    let down = at_least((p2 - l2) * (p2 - l2) - 2.0 * phi * (p2 - l2) * (u1 - p1) + (u1 - p1) * (u1 - p1), 0.0).sqrt();
    let up = at_least((u2 - p2) * (u2 - p2) - 2.0 * phi * (u2 - p2) * (p1 - l1) + (p1 - l1) * (p1 - l1), 0.0).sqrt();
    (at_least(theta - down, -1.0), at_most(theta + up, 1.0))
}

/// `PairedMath.unpaired(hitsA, hitsB, n, z)`: two separate runs' interval, Newcombe's method 10 with no correlation.
#[must_use]
pub fn unpaired(hits_a: i32, hits_b: i32, n: i32, z: f64) -> (f64, f64) {
    if n == 0 {
        return (-1.0, 1.0);
    }
    let nf = f64::from(n);
    let p1 = f64::from(hits_a) / nf;
    let p2 = f64::from(hits_b) / nf;
    let (l1, u1) = train_gate::wilson(p1, n, z);
    let (l2, u2) = train_gate::wilson(p2, n, z);
    let theta = p2 - p1;
    (
        at_least(theta - ((p2 - l2) * (p2 - l2) + (u1 - p1) * (u1 - p1)).sqrt(), -1.0),
        at_most(theta + ((u2 - p2) * (u2 - p2) + (p1 - l1) * (p1 - l1)).sqrt(), 1.0),
    )
}

/// `PairedMath.mcnemar(onlyA, onlyB)`: the exact two-sided `McNemar` test, summed in logs.
#[must_use]
pub fn mcnemar(only_a: i32, only_b: i32) -> f64 {
    let n = only_a + only_b;
    if n == 0 {
        return 1.0;
    }
    let k = only_a.min(only_b);
    let log_half = f64::from(n) * ln(0.5);
    let mut tail = 0.0;
    let mut log_c = 0.0;
    for i in 0..=k {
        if i > 0 {
            log_c += ln(f64::from(n - i + 1)) - ln(f64::from(i));
        }
        tail += exp(log_c + log_half);
    }
    at_most(2.0 * tail, 1.0)
}

/// `PairedMath.points(x)`: the difference in points, signed, "+3.1" or "−0.4".
#[must_use]
pub fn points(x: f64) -> String {
    let p = (x * 1000.0).round_ties_even() / 10.0;
    let s = if p.abs() < 0.05 {
        "0.0".to_string()
    } else {
        let t = kotlin::double_to_string(p.abs());
        if t.contains('.') { t } else { format!("{t}.0") }
    };
    if p > 0.05 {
        format!("+{s}")
    } else if p < -0.05 {
        format!("\u{2212}{s}")
    } else {
        s
    }
}
