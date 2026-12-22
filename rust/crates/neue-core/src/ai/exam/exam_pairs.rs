//! `core/ai/exam/ExamPairs.kt`: two sittings of the exam on the positions both asked, position by position, and the
//! exact `McNemar` test on those whose answer changed.
//!
//! Parity lane: `author-exam`.

use super::author_exam::ExamRun;
use crate::duel::mapper::compare::paired::mcnemar;
use crate::kotlin;

/// `ExamPairs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExamPairs {
    /// Positions both sittings asked.
    pub shared: i32,
    /// Right in both.
    pub both: i32,
    /// Right only in A, the earlier sitting or the control.
    pub only_a: i32,
    /// Right only in B, the later sitting or the learned one.
    pub only_b: i32,
    /// Right in neither.
    pub neither: i32,
}

/// `ExamPairs.ALPHA`.
pub const ALPHA: f64 = 0.05;

impl ExamPairs {
    /// `ExamPairs.of(a, b)`: each position once, a sitting's first answer to it counting; a missed answer is wrong.
    #[must_use]
    pub fn of(a: &ExamRun, b: &ExamRun) -> Self {
        let mut out = Self { shared: 0, both: 0, only_a: 0, only_b: 0, neither: 0 };
        for x in super::author_exam::once(&a.answers) {
            let Some(y) = b.answers.iter().find(|y| y.id == x.id) else { continue };
            out.shared += 1;
            match (x.first && !x.missed, y.first && !y.missed) {
                (true, true) => out.both += 1,
                (true, false) => out.only_a += 1,
                (false, true) => out.only_b += 1,
                (false, false) => out.neither += 1,
            }
        }
        out
    }

    fn share(&self, right: i32) -> f64 {
        if self.shared == 0 { 0.0 } else { f64::from(right) / f64::from(self.shared) }
    }

    /// `a`: A's first-play agreement on the shared positions.
    #[must_use]
    pub fn a(&self) -> f64 {
        self.share(self.both + self.only_a)
    }

    /// `b`: B's.
    #[must_use]
    pub fn b(&self) -> f64 {
        self.share(self.both + self.only_b)
    }

    /// `discordant`: the positions whose answer changed.
    #[must_use]
    pub fn discordant(&self) -> i32 {
        self.only_a + self.only_b
    }

    /// `p`: the exact two-sided `McNemar` p.
    #[must_use]
    pub fn p(&self) -> f64 {
        mcnemar(self.only_a, self.only_b)
    }

    /// `withinNoise`.
    #[must_use]
    pub fn within_noise(&self) -> bool {
        self.p() > ALPHA
    }

    /// `call()`: the call, in words.
    #[must_use]
    pub fn call(&self) -> String {
        let s = if self.only_b == 1 { "" } else { "s" };
        let split = format!("(p {}: {} position{s} better, {} worse)", p2(self.p()), self.only_b, self.only_a);
        if self.discordant() == 0 {
            "no position changed".to_string()
        } else if self.within_noise() {
            format!("within noise {split}")
        } else if self.only_b > self.only_a {
            format!("better beyond noise {split}")
        } else {
            format!("worse beyond noise {split}")
        }
    }
}

/// A p to three places, as Kotlin prints one.
pub(crate) fn p2(x: f64) -> String {
    if x < 0.001 { "< 0.001".to_string() } else { kotlin::double_to_string((x * 1000.0).round_ties_even() / 1000.0) }
}
