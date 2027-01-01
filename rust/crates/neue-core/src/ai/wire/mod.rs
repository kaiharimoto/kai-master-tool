//! `core/ai/wire`: the app's conversation on an OpenAI-compatible wire ([`open_ai_chat`]) and what each provider's wire
//! needs to differ in ([`wire_dialect`], [`anthropic_models`]), Anthropic's own wire ([`anthropic`], [`anthropic_stream`]), and a request that never reached its service in words
//! ([`unreachable`]), or that met a bad moment ([`provider_trouble`]). No HTTP: the client and the backends that use it are R6.1b's.
//!
//! Parity lanes: `ai-wire`, `anthropic-request`, `anthropic-stream`.

pub mod anthropic;
mod anthropic_blocks;
pub mod anthropic_models;
pub mod anthropic_stream;
pub mod fallback_blocks;
pub mod google_limit;
mod jackson;
pub mod open_ai_chat;
pub mod own_server;
pub mod provider_trouble;
pub mod unreachable;
pub mod wire_dialect;
