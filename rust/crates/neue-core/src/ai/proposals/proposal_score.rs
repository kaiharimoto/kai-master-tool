//! `core/ai/proposals/ProposalScore.kt`: Ai's suggestions scored against your results: how often the gain you saw lay
//! inside the range it gave, and the Brier score of the chance it gave that a change helps. A game Ai logged never
//! counts.
//!
//! Parity lane: `ai-proposals`.

use crate::everywhere::exp;
use std::fmt::Write as _;

use crate::ai::{count, round_to_int};
use crate::kotlin;
use crate::prep::test_stats::Rate;
use crate::stored::generated::TestGame;

use super::proposals::{self, Expect, Proposal};

/// `ProposalScore.MIN_GAMES`: games on each side of a change before it is scored.
pub const MIN_GAMES: i32 = 8;
/// `ProposalScore.ENOUGH`: proposals scored before the scores are read as anything but a start.
pub const ENOUGH: usize = 5;
/// `ProposalScore.OWN_GAMES`: said wherever a suggestion waits for games.
pub const OWN_GAMES: &str = "Games Ai logged itself (log_game) never count toward its own suggestions.";

/// `ProposalScore.Scored`: one applied proposal: what it predicted and what was seen since, in points of win rate.
#[derive(Debug, Clone, PartialEq)]
pub struct Scored {
    /// The proposal.
    pub proposal: Proposal,
    /// The expectation it is held to.
    pub expect: Expect,
    /// The gain it predicted.
    pub predicted: f64,
    /// The low end of its range.
    pub low: f64,
    /// The high end.
    pub high: f64,
    /// The gain seen.
    pub seen: f64,
    /// The low end of what was seen.
    pub seen_low: f64,
    /// The high end.
    pub seen_high: f64,
    /// The games before.
    pub before: Rate,
    /// The games after.
    pub after: Rate,
}

impl Scored {
    /// `held`: whether the seen gain lay inside the range.
    #[must_use]
    pub fn held(&self) -> bool {
        self.low <= self.seen && self.seen <= self.high
    }

    /// `helps`: the chance the change helps, as its range said: a normal through its middle, the range 95 % of it.
    #[must_use]
    pub fn helps(&self) -> f64 {
        let sd = (self.high - self.low) / (2.0 * 1.96);
        if sd > 0.0 {
            normal_cdf(self.predicted / sd)
        } else if self.predicted > 0.0 {
            1.0
        } else if self.predicted < 0.0 {
            0.0
        } else {
            0.5
        }
    }

    /// `helped`.
    #[must_use]
    pub fn helped(&self) -> bool {
        self.seen > 0.0
    }

    /// `brier`.
    #[must_use]
    pub fn brier(&self) -> f64 {
        let miss = self.helps() - if self.helped() { 1.0 } else { 0.0 };
        miss * miss
    }
}

/// `ProposalScore.Score`: those scored, those waiting on games, and the two scores.
#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// Scored.
    pub scored: Vec<Scored>,
    /// Waiting on games.
    pub waiting: Vec<Proposal>,
}

impl Score {
    /// `held`: how many of them held.
    #[must_use]
    pub fn held(&self) -> usize {
        self.scored.iter().filter(|s| s.held()).count()
    }

    /// `brier`: over them all, none while nothing is scored.
    #[must_use]
    pub fn brier(&self) -> Option<f64> {
        let n = self.scored.len();
        (n > 0).then(|| self.scored.iter().fold(0.0, |sum, s| sum + s.brier()) / count(n))
    }
}

/// `ProposalScore.scorable(e)`: whether `e` says what a win rate does, with a range a score can hold it to.
#[must_use]
pub fn scorable(e: &Expect) -> bool {
    gain(e).is_some()
}

/// What `e` predicts, in points of win rate: the gain and its range, or none when a score cannot hold it to one.
fn gain(e: &Expect) -> Option<(f64, f64, f64)> {
    let (before, after, low, high) = (e.before?, e.after?, e.low?, e.high?);
    let of_a_win = matches!(e.kind.as_deref(), Some(proposals::SERIES | proposals::GAMES))
        || kotlin::lowercase(&e.metric).contains("win");
    (e.unit == "%" && of_a_win).then_some((after - before, low - before, high - before))
}

/// `ProposalScore.score(proposals, games)`.
#[must_use]
pub fn score(all: &[Proposal], games: &[TestGame]) -> Score {
    let mut out = Score { scored: Vec::new(), waiting: Vec::new() };
    for p in all.iter().filter(|p| p.state == proposals::APPLIED) {
        let Some((expect, (predicted, low, high))) = p.expect.iter().find_map(|e| gain(e).map(|g| (e, g))) else {
            continue;
        };
        let seen = proposals::outcome(p, games)
            .filter(|o| o.before.games >= MIN_GAMES && o.after.games >= MIN_GAMES)
            .and_then(|o| o.difference.map(|d| (o, d)));
        match seen {
            Some((o, d)) => out.scored.push(Scored {
                proposal: p.clone(),
                expect: expect.clone(),
                predicted,
                low,
                high,
                seen: d.points,
                seen_low: d.low,
                seen_high: d.high,
                before: o.before,
                after: o.after,
            }),
            None => out.waiting.push(p.clone()),
        }
    }
    out
}

/// `ProposalScore.words(s)`.
#[must_use]
pub fn words(s: &Score) -> String {
    let (n, waiting) = (s.scored.len(), s.waiting.len());
    if n == 0 {
        return if waiting == 0 {
            "No applied proposal has said what a win rate would do yet: nothing to score.".to_string()
        } else {
            let waits = if waiting == 1 { "proposal waits" } else { "proposals wait" };
            format!(
                "{waiting} applied {waits} for {MIN_GAMES} games on each side of the change before it is scored. {OWN_GAMES}"
            )
        };
    }
    let mut out = format!(
        "{n} {} scored against your games: the gain you saw lay inside its range {} of {n} times",
        if n == 1 { "suggestion" } else { "suggestions" },
        s.held()
    );
    if let Some(brier) = s.brier() {
        let _ = write!(out, "; Brier {} for \"it helps\" against a coin's 0.25", thousandths(brier));
    }
    out.push_str(if n < ENOUGH { " — too few yet to judge Ai by." } else { "." });
    for x in &s.scored {
        let _ = write!(
            out,
            "\n- {}: said {} ({} to {}), saw {} ({} to {}) over {} games before and {} after — {}",
            x.proposal.title,
            points(x.predicted),
            points(x.low),
            points(x.high),
            points(x.seen),
            points(x.seen_low),
            points(x.seen_high),
            x.before.games,
            x.after.games,
            if x.held() { "held" } else { "missed" }
        );
    }
    if waiting > 0 {
        let _ = write!(out, "\n{waiting} more {} for games. {OWN_GAMES}", if waiting == 1 { "waits" } else { "wait" });
    }
    out
}

fn points(x: f64) -> String {
    match round_to_int(x) {
        n if n > 0 => format!("+{n}"),
        n if n < 0 => format!("−{}", n.unsigned_abs()),
        _ => "0".to_string(),
    }
}

fn thousandths(x: f64) -> String {
    kotlin::double_to_string(f64::from(round_to_int(x * 1000.0)) / 1000.0)
}

/// The standard normal's distribution (Abramowitz and Stegun 7.1.26 through erf).
#[allow(clippy::suboptimal_flops, clippy::unreadable_literal)]
fn normal_cdf(z: f64) -> f64 {
    let x = z.abs() / 2.0_f64.sqrt();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let erf = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592)
            * t
            * exp(-x * x);
    if z >= 0.0 { 0.5 * (1.0 + erf) } else { 0.5 * (1.0 - erf) }
}
