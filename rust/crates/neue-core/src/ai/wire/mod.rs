//! `core/ai/wire`: the app's conversation on an OpenAI-compatible wire ([`open_ai_chat`]) and what each provider's wire
//! needs to differ in ([`wire_dialect`], [`anthropic_models`]), and a request that never reached its service in words
//! ([`unreachable`]). No HTTP: the client and the backends that use it are R6.1b's.
//!
//! Parity lane: `ai-wire`.

pub mod anthropic_models;
pub mod open_ai_chat;
pub mod unreachable;
pub mod wire_dialect;
