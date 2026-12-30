//! `core/ai/brain/sleep`: Sleep, a deck's brain made compact without being degraded, where "not degraded" is decided by
//! code and never by a model's word: its stores ([`sleep`]), what it proposes ([`sleep_find`], [`sleep_recheck`],
//! [`sleep_brief`]), the ops and their undo ([`sleep_ops`]), the gate every op goes through ([`sleep_gate`]), the probes
//! frozen before anything changes ([`sleep_probes`]), a light sleep from start to end and the person's Keep
//! ([`sleeper`]), a deep one's questions ([`sleep_answers`]), its profile, its words and when one is suggested.
//!
//! Parity lane: `ai-sleep`.

#[allow(clippy::module_inception)]
pub mod sleep;
pub mod sleep_answers;
pub mod sleep_brief;
pub mod sleep_find;
pub mod sleep_gate;
pub mod sleep_half;
pub mod sleep_ops;
pub mod sleep_probes;
pub mod sleep_profile;
pub mod sleep_recheck;
pub mod sleep_suggest;
pub mod sleep_words;
pub mod sleeper;
