//! `core/prep/Backtest.kt`: every round at an event against what the odds said before it, scored by Brier.

use super::pct;
use super::prep_model::LOSS;
use super::test_stats::{Prior, grouped, last_name, match_against, matrix};
use crate::kotlin::{self, double_to_string};
use crate::shootout::double_of;
use crate::stored::generated::TestGame;

/// `Call`: one round, called before it was played.
#[derive(Debug, Clone, PartialEq)]
pub struct Call {
    /// The event.
    pub event: String,
    /// The round.
    pub round: i32,
    /// The opponent's key.
    pub opponent: String,
    /// Its name.
    pub name: String,
    /// When its first game was logged.
    pub at: i64,
    /// The match win said.
    pub said: f64,
    /// How it went.
    pub won: bool,
    /// The games logged before it.
    pub before: usize,
}

impl Call {
    /// `error`: the squared gap.
    #[must_use]
    pub fn error(&self) -> f64 {
        let gap = self.said - if self.won { 1.0 } else { 0.0 };
        gap * gap
    }
}

/// `Bin`: the calls said between two edges.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bin {
    /// From.
    pub from: f64,
    /// To.
    pub to: f64,
    /// How many.
    pub n: usize,
    /// The mean said.
    pub said: f64,
    /// The share won.
    pub won: f64,
}

/// `Matchup`: one opponent's rounds scored.
#[derive(Debug, Clone, PartialEq)]
pub struct Matchup {
    /// The opponent's key.
    pub opponent: String,
    /// Its name in the last of them.
    pub name: String,
    /// Its rounds.
    pub calls: usize,
    /// Their Brier score.
    pub brier: f64,
    /// The mean said.
    pub said: f64,
    /// The share won.
    pub won: f64,
}

/// `Score`.
#[derive(Debug, Clone, PartialEq)]
pub struct Score {
    /// Every round called.
    pub calls: Vec<Call>,
    /// The mean squared gap.
    pub brier: f64,
    /// Against always saying a half.
    pub skill: f64,
    /// How far a bin's said sits from what happened in it.
    pub ece: f64,
    /// The bins.
    pub bins: Vec<Bin>,
    /// By opponent.
    pub matchups: Vec<Matchup>,
    /// Rounds neither won nor lost.
    pub undecided: usize,
}

/// `EDGES`.
pub const EDGES: [f64; 5] = [0.0, 0.35, 0.5, 0.65, 1.000_000_1];
/// `COIN`: a coin's Brier score.
pub const COIN: f64 = 0.25;
/// `ENOUGH`: fewer rounds and the score is said, never judged.
pub const ENOUGH: usize = 10;

/// `rounds(games, deckId)`: every round at an event, each called from the same deck's games against the same opponent
/// logged before its first game; and the rounds left out as undecided.
#[must_use]
pub fn rounds(games: &[TestGame], deck_id: Option<&str>) -> (Vec<Call>, usize) {
    rounds_at(games, deck_id, None)
}

/// [`rounds`], those of one `event` alone, each still called from every game before it.
#[must_use]
pub fn rounds_at(games: &[TestGame], deck_id: Option<&str>, event: Option<&str>) -> (Vec<Call>, usize) {
    let mine: Vec<&TestGame> = games.iter().filter(|g| deck_id.is_none() || g.deck_id.as_deref() == deck_id).collect();
    let mut undecided = 0;
    let mut calls = Vec::new();
    let played = mine.iter().copied().filter(|g| g.event_id.is_some() && g.round.is_some());
    let played = played.filter(|g| event.is_none() || g.event_id.as_deref() == event);
    for ((event, round, opponent), list) in grouped(played, |g| (g.event_id.as_deref(), g.round, g.opponent.as_str())) {
        let (Some(event), Some(round), Some(one)) = (event, round, list.first()) else { continue };
        let wins = list.iter().filter(|g| g.won()).count();
        let losses = list.iter().filter(|g| g.result == LOSS).count();
        if wins == losses {
            undecided += 1;
            continue;
        }
        let start = list.iter().map(|g| g.at).min().unwrap_or(one.at);
        let before: Vec<TestGame> = mine
            .iter()
            .filter(|g| g.at < start && g.opponent == opponent && g.deck_id == one.deck_id)
            .map(|g| (*g).clone())
            .collect();
        calls.push(Call {
            event: event.to_string(),
            round,
            opponent: opponent.to_string(),
            name: last_name(&list, opponent),
            at: start,
            said: match_against(matrix(&before, None).first(), Prior::default(), false),
            won: wins > losses,
            before: before.len(),
        });
    }
    calls.sort_by_key(|c| c.at);
    (calls, undecided)
}

/// `score(games, deckId)`.
#[must_use]
pub fn score_games(games: &[TestGame], deck_id: Option<&str>) -> Score {
    let (calls, undecided) = rounds(games, deck_id);
    score(calls, undecided)
}

/// The mean of `each` over the calls.
fn mean<'c>(calls: impl ExactSizeIterator<Item = &'c Call>, each: impl Fn(&Call) -> f64) -> f64 {
    let n = calls.len();
    if n == 0 { 0.0 } else { calls.fold(0.0, |sum, c| sum + each(c)) / double_of(n) }
}

fn won(c: &Call) -> f64 {
    if c.won { 1.0 } else { 0.0 }
}

/// `score(calls, undecided)`.
#[must_use]
pub fn score(calls: Vec<Call>, undecided: usize) -> Score {
    if calls.is_empty() {
        let (bins, matchups) = (Vec::new(), Vec::new());
        return Score { calls, brier: 0.0, skill: 0.0, ece: 0.0, bins, matchups, undecided };
    }
    let brier = mean(calls.iter(), Call::error);
    let bins: Vec<Bin> = EDGES
        .iter()
        .zip(&EDGES[1..])
        .map(|(from, to)| {
            let inside: Vec<&Call> = calls.iter().filter(|c| c.said >= *from && c.said < *to).collect();
            Bin {
                from: *from,
                to: if *to > 1.0 { 1.0 } else { *to },
                n: inside.len(),
                said: mean(inside.iter().copied(), |c| c.said),
                won: mean(inside.iter().copied(), won),
            }
        })
        .collect();
    let ece = bins.iter().fold(0.0, |sum, b| sum + double_of(b.n) / double_of(calls.len()) * (b.said - b.won).abs());
    let mut by: Vec<(&str, Vec<&Call>)> = Vec::new();
    for c in &calls {
        match by.iter_mut().find(|(o, _)| *o == c.opponent) {
            Some((_, list)) => list.push(c),
            None => by.push((&c.opponent, vec![c])),
        }
    }
    let mut matchups: Vec<Matchup> = by
        .into_iter()
        .map(|(opponent, list)| Matchup {
            opponent: opponent.to_string(),
            name: list.last().map(|c| c.name.clone()).unwrap_or_default(),
            calls: list.len(),
            brier: mean(list.iter().copied(), Call::error),
            said: mean(list.iter().copied(), |c| c.said),
            won: mean(list.iter().copied(), won),
        })
        .collect();
    matchups.sort_by(|a, b| {
        b.calls.cmp(&a.calls).then_with(|| kotlin::compare(&kotlin::lowercase(&a.name), &kotlin::lowercase(&b.name)))
    });
    Score { calls, brier, skill: 1.0 - brier / COIN, ece, bins, matchups, undecided }
}

fn rounds_word(n: usize) -> &'static str {
    if n == 1 { "round" } else { "rounds" }
}

/// `words(s)`: the score in words, for Prep and Ai.
#[must_use]
pub fn words(s: &Score) -> String {
    let n = s.calls.len();
    if n == 0 {
        return "No round logged at an event yet: once one is, what the odds said before it is scored against how it \
                went."
            .to_string();
    }
    let dec = |x: f64| double_to_string((x * 1000.0).round_ties_even() / 1000.0);
    let mut out =
        format!("{n} {} called before they were played: Brier {} against a coin's 0.25", rounds_word(n), dec(s.brier));
    out += &if n < ENOUGH {
        " — too few rounds to say whether the odds are better than a coin.".to_string()
    } else if s.skill > 0.0 {
        format!(" — better than a coin by {}.", pct(s.skill))
    } else {
        " — no better than a coin.".to_string()
    };
    if s.undecided > 0 {
        let were = if s.undecided == 1 { "round was" } else { "rounds were" };
        out += &format!(" {} {were} neither won nor lost and are not counted.", s.undecided);
    }
    for m in &s.matchups {
        out += &format!(
            "\n- {}: {} {}, said {} on average, won {}; Brier {}",
            m.name,
            m.calls,
            rounds_word(m.calls),
            pct(m.said),
            pct(m.won),
            dec(m.brier)
        );
    }
    let filled: Vec<String> = s
        .bins
        .iter()
        .filter(|b| b.n > 0)
        .map(|b| format!("said {}–{}: {} called at {}, won {}", pct(b.from), pct(b.to), b.n, pct(b.said), pct(b.won)))
        .collect();
    if !filled.is_empty() {
        out += &format!("\nCalibration: {}", filled.join("; "));
    }
    out
}
