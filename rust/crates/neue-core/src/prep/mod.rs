//! `core/prep`: tournament preparation. What Konami's policy means for an event, whether the deck is ready, the games
//! logged and what they are worth at it, siding drills, and the decklist sheet's rows and words.
//!
//! What is stored is `crate::stored::generated::PrepDoc`, read and written by `crate::stored::documents` (R2).
//!
//! Parity lanes: `prep-day`, `prep-odds`.

pub mod ahead;
pub mod backtest;
pub mod dates;
pub mod decklist_sheet;
pub mod drill;
pub mod event_odds;
pub mod ledger_record;
pub mod matchup_ledger;
pub mod next_round;
pub mod opponent_match;
pub mod policy;
pub mod practice_plan;
pub mod prep_model;
pub mod prep_plan;
pub mod still_asks;
pub mod test_stats;
pub mod weak_spot;
pub mod written_day;

/// `"${round(x * 100).toInt()}%"`: a share as whole percent, a half to even.
#[must_use]
pub fn pct(x: f64) -> String {
    format!("{}%", hundred(x))
}

/// `round(x * 100).toInt()`.
pub(crate) fn hundred(x: f64) -> i32 {
    crate::layout::double_to_int((x * 100.0).round_ties_even())
}

/// `coerceIn(0.0, 1.0)`: a NaN stays one.
pub(crate) fn unit(x: f64) -> f64 {
    x.clamp(0.0, 1.0)
}
