//! `core/ai/check`: the fact-check pass is R6.1b's. Only the shape a conversation keeps its checks in is here
//! ([`fact_check`]), since a stored conversation holds them.
//!
//! Parity lane: `ai-session`.

pub mod fact_check;
