//! `core/prep/Backtest.kt`, borrowed: a list of calls scored, by which Ai's own stated chances are. Calling each round at
//! an event from the games before it, and the score in Prep's words, are Prep's slice.
//!
//! Parity lane: `ai-predict`.

use crate::ai::count;
use crate::kotlin;

/// `Backtest.EDGES`: the bins' edges: most calls sit near a half, so the middle is split finer.
pub const EDGES: &[f64] = &[0.0, 0.35, 0.5, 0.65, 1.000_000_1];
/// `Backtest.COIN`: a coin's Brier score.
pub const COIN: f64 = 0.25;

/// `Backtest.Call`: what was called before it was played, and how it went.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// `event`.
    pub event: String,
    /// `round`.
    pub round: i32,
    /// `opponent`.
    pub opponent: String,
    /// `name`.
    pub name: String,
    /// `at`.
    pub at: i64,
    /// `said`: the chance called.
    pub said: f64,
    /// `won`: whether it went as called.
    pub won: bool,
    /// `before`: the games logged before it.
    pub before: i32,
}

impl Call {
    /// `error`: the squared gap between what was said and what happened.
    #[must_use]
    pub fn error(&self) -> f64 {
        let gap = self.said - if self.won { 1.0 } else { 0.0 };
        gap * gap
    }
}

/// `Backtest.Bin`: the calls said between two chances.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bin {
    /// `from`.
    pub from: f64,
    /// `to`.
    pub to: f64,
    /// `n`.
    pub n: usize,
    /// `said`: the mean chance said.
    pub said: f64,
    /// `won`: the share that went as called.
    pub won: f64,
}

/// `Backtest.Matchup`: one opponent's calls scored.
#[derive(Debug, Clone, PartialEq)]
pub struct Matchup {
    /// `opponent`.
    pub opponent: String,
    /// `name`.
    pub name: String,
    /// `calls`.
    pub calls: usize,
    /// `brier`.
    pub brier: f64,
    /// `said`.
    pub said: f64,
    /// `won`.
    pub won: f64,
}

/// `Backtest.Score`.
#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// `calls`.
    pub calls: Vec<Call>,
    /// `brier`: 0 perfect, a coin's 0.25.
    pub brier: f64,
    /// `skill`: against always saying a half.
    pub skill: f64,
    /// `ece`: how far, on average, a bin's said sits from what happened in it.
    pub ece: f64,
    /// `bins`.
    pub bins: Vec<Bin>,
    /// `matchups`.
    pub matchups: Vec<Matchup>,
    /// `undecided`: what was left out, neither won nor lost.
    pub undecided: usize,
}

fn mean(of: &[&Call], x: impl Fn(&Call) -> f64) -> f64 {
    of.iter().map(|c| x(c)).fold(0.0, |a, b| a + b) / count(of.len())
}

fn won(of: &[&Call]) -> f64 {
    count(of.iter().filter(|c| c.won).count()) / count(of.len())
}

/// `Backtest.score(calls, undecided)`.
#[must_use]
pub fn score(calls: Vec<Call>, undecided: usize) -> Score {
    if calls.is_empty() {
        return Score { calls, brier: 0.0, skill: 0.0, ece: 0.0, bins: Vec::new(), matchups: Vec::new(), undecided };
    }
    let all: Vec<&Call> = calls.iter().collect();
    let brier = mean(&all, Call::error);
    let bin = |edges: &[f64]| {
        let (from, to) = (edges[0], edges[1]);
        let inside: Vec<&Call> = all.iter().copied().filter(|c| c.said >= from && c.said < to).collect();
        let (said, came) = if inside.is_empty() { (0.0, 0.0) } else { (mean(&inside, |c| c.said), won(&inside)) };
        Bin { from, to: if to > 1.0 { 1.0 } else { to }, n: inside.len(), said, won: came }
    };
    let bins: Vec<Bin> = EDGES.windows(2).map(bin).collect();
    let ece = bins.iter().fold(0.0, |sum, b| sum + count(b.n) / count(all.len()) * (b.said - b.won).abs());
    let mut by: Vec<(&str, Vec<&Call>)> = Vec::new();
    for c in &all {
        match by.iter_mut().find(|(o, _)| *o == c.opponent) {
            Some((_, of)) => of.push(c),
            None => by.push((&c.opponent, vec![c])),
        }
    }
    let scored = |(opponent, of): (&str, Vec<&Call>)| Matchup {
        opponent: opponent.to_string(),
        name: of.last().map(|c| c.name.clone()).unwrap_or_default(),
        calls: of.len(),
        brier: mean(&of, Call::error),
        said: mean(&of, |c| c.said),
        won: won(&of),
    };
    let mut matchups: Vec<Matchup> = by.into_iter().map(scored).collect();
    matchups.sort_by(|a, b| {
        b.calls.cmp(&a.calls).then_with(|| kotlin::compare(&kotlin::lowercase(&a.name), &kotlin::lowercase(&b.name)))
    });
    Score { brier, skill: 1.0 - brier / COIN, ece, bins, matchups, undecided, calls }
}
