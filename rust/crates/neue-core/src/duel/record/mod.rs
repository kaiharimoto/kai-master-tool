//! `core/duel/record`: a finished duel's record as it is stored ([`duel_results`]), which Ai's predictions are settled by
//! and its brain's paired series read, and how one is read off a duel; and finished duels counted ([`duel_scores`]).
//!
//! Parity lanes: `ai-predict`, `duel-records`.

pub mod duel_results;
pub mod duel_scores;
pub mod hand_count;
