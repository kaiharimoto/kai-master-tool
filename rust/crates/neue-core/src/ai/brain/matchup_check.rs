//! `core/ai/brain/MatchupCheck.kt`: a matchup entry measured by the person's own games against the deck it is about: the
//! rate with its 95 % range, and a rate the entry claims borne out or not. Under [`FEWEST`] games it is said, never raised.
//!
//! Parity lane: `ai-line-check`.

use std::sync::LazyLock;

use crate::ai::playbook::line_reach;
use crate::ai::playbook::playbook::{Kind, Play};
use crate::ai::{double_to_int, text_of, units};
use crate::kotlin::{self, regex::Regex};
use crate::prep::{matchup_ledger, prep_model};
use crate::stored::generated::TestGame;

use super::brain_items::BrainState;

/// `MatchupCheck.FEWEST`.
pub const FEWEST: usize = 8;

/// `MatchupCheck.Reading`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// `state`.
    pub state: BrainState,
    /// `why`.
    pub why: String,
    /// `wins`.
    pub wins: usize,
    /// `games`.
    pub games: usize,
}

/// `MatchupCheck.read(p, games)`: `p`'s games among `games`, this deck's; none when `p` is no matchup.
#[must_use]
pub fn read(p: &Play, games: &[TestGame]) -> Option<Reading> {
    if p.kind != Kind::Matchup {
        return None;
    }
    let them = norm(&p.against);
    let against = |g: &&TestGame| {
        (!kotlin::is_blank(&p.against_id) && g.opponent == p.against_id)
            || (!them.is_empty() && (norm(&g.opponent_name) == them || norm(&g.opponent) == them))
    };
    let decided = |g: &&TestGame| matchup_ledger::people(g) && g.result != prep_model::DRAW;
    let mine: Vec<&TestGame> = games.iter().filter(decided).filter(against).collect();
    let wins = mine.iter().filter(|g| g.result == prep_model::WIN).count();
    let n = mine.len();
    let reading = |state: BrainState, why: String| Some(Reading { state, why, wins, games: n });
    if n < FEWEST {
        let s = if n == 1 { "" } else { "s" };
        return reading(BrainState::Said, format!("{n} game{s} played: too few to measure"));
    }
    let int = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let (low, high) = line_reach::wilson(int(wins), int(n));
    let range = format!("won {wins} of {n} ({}–{})", pct(low), pct(high));
    match claim(p) {
        None => reading(BrainState::Measured, range),
        Some(c) if (low..=high).contains(&c) => reading(BrainState::Measured, format!("claims {}; {range}", pct(c))),
        Some(c) => reading(BrainState::Contradicted, format!("claims {}, but {range}", pct(c))),
    }
}

/// `MatchupCheck.claim(p)`: the win rate the entry claims, as a share: the first percentage in its words.
#[must_use]
pub fn claim(p: &Play) -> Option<f64> {
    static PERCENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d{1,3})\s?%", false));
    let found = PERCENT.find(&format!("{} {} {}", p.title, p.body, p.why))?;
    kotlin::to_int_or_null(found.group(1)).filter(|n| (0..=100).contains(n)).map(|n| f64::from(n) / 100.0)
}

fn norm(s: &str) -> String {
    let kept: Vec<u16> = units(&kotlin::lowercase(s)).into_iter().filter(|u| kotlin::is_letter_or_digit(*u)).collect();
    text_of(&kept)
}

fn pct(x: f64) -> String {
    format!("{} %", double_to_int(x * 100.0))
}
