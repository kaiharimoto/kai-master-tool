//! `core/ai/swarm/measure/SealedExam.kt`: one sitting of the exam a week, never on Codex, with the deck's writers done first.
//! Nothing reads its score to choose work or to rate a part. Switched off in the app Kotlin ships ([`ENABLED`]).
//!
//! Parity lane: `swarm-measure`.

use crate::ai::{blind_work, count};

/// `SealedExam.ENABLED`: off.
pub const ENABLED: bool = false;
/// `SealedExam.WEEK_MS`.
pub const WEEK_MS: i64 = 7 * 24 * 3_600_000;

/// `SealedExam.due(lastAt, now, enabled)`.
#[must_use]
pub fn due(last_at: Option<i64>, now: i64, enabled: bool) -> bool {
    enabled && last_at.is_none_or(|last| now.wrapping_sub(last) >= WEEK_MS)
}

/// `SealedExam.refusal(provider, writersRunning)`: why the sitting may not start now.
#[must_use]
pub fn refusal(provider: Option<&str>, writers_running: i32) -> Option<String> {
    let writers =
        || (writers_running > 0).then(|| "the deck's writers are still at work: they finish first".to_string());
    blind_work::refusal(provider, "The sealed exam").or_else(writers)
}

/// `SealedExam.Sitting`: each question right or not, in its order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sitting {
    /// When.
    pub at: i64,
    /// Which were right.
    pub right: Vec<bool>,
}

impl Sitting {
    /// `score`.
    #[must_use]
    pub fn score(&self) -> f64 {
        if self.right.is_empty() {
            return 0.0;
        }
        count(self.right.iter().filter(|r| **r).count()) / count(self.right.len())
    }
}

/// `SealedExam.mcnemar(before, now)`: `McNemar`'s exact two-sided p on the questions both sat.
#[must_use]
pub fn mcnemar(before: &Sitting, now: &Sitting) -> f64 {
    let both = || before.right.iter().zip(&now.right);
    let lost = both().filter(|(b, n)| **b && !**n).count();
    let won = both().filter(|(b, n)| !**b && **n).count();
    let d = lost + won;
    if d == 0 {
        return 1.0;
    }
    let mut tail = 0.0;
    let mut coef = 1.0;
    for i in 0..=lost.min(won) {
        if i > 0 {
            coef = coef * count(d - i + 1) / count(i);
        }
        tail += coef;
    }
    let all = (0..d).fold(1.0, |r, _| r * 2.0);
    (2.0 * tail / all).min(1.0)
}

/// `SealedExam.twoFalls(sittings)`: two sittings in a row that fell, which hold for the person and do nothing else.
#[must_use]
pub fn two_falls(sittings: &[Sitting]) -> bool {
    let mut s: Vec<&Sitting> = sittings.iter().collect();
    s.sort_by_key(|x| x.at);
    matches!(s[..], [.., a, b, c] if b.score() < a.score() && c.score() < b.score())
}
