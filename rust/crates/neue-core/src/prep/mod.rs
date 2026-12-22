//! `core/prep`: Prep is a later slice, and its stored document is [`crate::stored::generated::PrepDoc`]. Only what Ai's
//! proposals are held to a deck's games by is here: a rate and its range ([`test_stats`]), and a game's source, a rate in
//! words and the difference of two ([`matchup_ledger`]); and what Ai's predictions are scored by: a call's Brier score
//! ([`backtest`]) and a date's day ([`prep_plan`]).
//!
//! Parity lanes: `ai-proposals`, `ai-predict`.

pub mod backtest;
pub mod dates;
pub mod matchup_ledger;
pub mod prep_plan;
pub mod test_stats;
