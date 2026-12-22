//! `core/ai/brain/insight`: what the app finds by counting the person's own games and the brain ([`miners`]), tested only
//! on what comes after it is fixed ([`hypotheses`]), and made an entry by the person's click alone ([`promotion`]).
//! Nothing here reads what Ai is examined on (`tests/insight_law.rs`).
//!
//! Parity lane: `ai-insight`.

pub mod hypotheses;
pub mod miners;
pub mod promotion;
