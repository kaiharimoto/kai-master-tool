//! `core/ai/brain`: how Ai knows what it learned of a deck, read from the stores as they stand and never typed: the
//! states ([`brain_items`]) and the app's own checks of them ([`brain_checks`]), by kind of entry: a card's names and
//! role ([`card_check`], [`starter_role`]), a matchup's games ([`matchup_check`]), a ruling's source
//! ([`ruling_check`]) and a decision's moments ([`decision_check`]); how it is made compact ([`sleep`]), what the
//! app finds by counting ([`insight`]), and whether it makes Ai play better ([`brain_measure`], [`brain_pairs`],
//! [`brain_series`]).
//!
//! Parity lanes: `ai-brain`, `ai-line-check`, `ai-sleep`, `ai-insight` and `ai-predict`.

pub mod brain_checks;
pub mod brain_items;
pub mod brain_measure;
pub mod brain_pairs;
pub mod brain_series;
pub mod card_check;
pub mod decision_check;
pub mod insight;
pub mod matchup_check;
pub mod ruling_check;
pub mod sleep;
pub mod starter_role;
