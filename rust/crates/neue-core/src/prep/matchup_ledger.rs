//! `core/prep/MatchupLedger.kt`, borrowed: which games are a person's, a rate in words, and the difference of two. The
//! ledger itself is Prep's slice.
//!
//! Parity lane: `ai-proposals`.

use crate::ai::double_to_int;
use crate::ai::meta::field_shares;
use crate::stored::generated::TestGame;

use super::test_stats::Rate;

/// `TestGame.WIN`.
pub const WIN: &str = "W";
/// `TestGame.LOSS`.
pub const LOSS: &str = "L";
/// `TestGame.DRAW`.
pub const DRAW: &str = "D";
/// `TestGame.SOURCE_PERSON`.
pub const SOURCE_PERSON: &str = "person";
/// `TestGame.SOURCE_LOUNGE`.
pub const SOURCE_LOUNGE: &str = "lounge";
/// `TestGame.BY_AI`: a game Ai logged itself.
pub const BY_AI: &str = "ai";

/// `MatchupLedger.people(g)`: a game against a person, logged by hand or in the Lounge.
#[must_use]
pub fn people(g: &TestGame) -> bool {
    matches!(g.source.as_deref(), None | Some(SOURCE_PERSON | SOURCE_LOUNGE))
}

/// `MatchupLedger.rateWords(r)`: a rate as people read it.
#[must_use]
pub fn rate_words(r: Rate) -> String {
    if r.games == 0 {
        return "no games".to_string();
    }
    let (low, high) = r.wilson(1.96);
    let games = if r.games == 1 { "game" } else { "games" };
    format!("{} ({}–{}) of {} {games}", pct(r.pct()), rounded(low * 100.0), pct(high), r.games)
}

/// `MatchupLedger.Difference`: one rate less another in points, with its 95 % range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Difference {
    /// The points.
    pub points: f64,
    /// The range's low end.
    pub low: f64,
    /// Its high end.
    pub high: f64,
}

impl Difference {
    /// `clear`: the range clears zero.
    #[must_use]
    pub fn clear(self) -> bool {
        self.low > 0.0 || self.high < 0.0
    }
}

/// `MatchupLedger.difference(a, b)`: `b`'s rate less `a`'s; none while either has no games.
#[must_use]
pub fn difference(a: Rate, b: Rate) -> Option<Difference> {
    if a.games == 0 || b.games == 0 {
        return None;
    }
    let (low, high) = field_shares::newcombe(a.wins, a.games, b.wins, b.games, 1.96);
    Some(Difference { points: 100.0 * (b.pct() - a.pct()), low: 100.0 * low, high: 100.0 * high })
}

/// `MatchupLedger.differenceWords(d)`: the difference and its range, whole points.
#[must_use]
pub fn difference_words(d: Difference) -> String {
    let within = if d.clear() { "" } else { ", within chance" };
    format!("{} points ({} to {}){within}", signed(d.points), signed(d.low), signed(d.high))
}

fn signed(x: f64) -> String {
    match rounded(x) {
        n if n > 0 => format!("+{n}"),
        n if n < 0 => format!("−{}", n.unsigned_abs()),
        _ => "0".to_string(),
    }
}

/// `round(x).toInt()`: a half to the even number, as `kotlin.math.round` rounds.
fn rounded(x: f64) -> i32 {
    double_to_int(x.round_ties_even())
}

fn pct(x: f64) -> String {
    format!("{}%", rounded(x * 100.0))
}
