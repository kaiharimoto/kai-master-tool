//! `core/ai/vision`: reading a decklist off a picture is a later slice. Only how a written name is matched to a card
//! ([`name_match`]) is here, whole, which the playbook reads its card names by and the duel's line a card typed.
//!
//! Parity lanes: `ai-playbook`, `duel-names`.

pub mod name_match;
