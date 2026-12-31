//! `core/ai/check`: the fact-check pass (1.0.58), and the shape a conversation keeps its checks in ([`fact_check`]); and what an advisor disputes, settled by a tool
//! ([`disputed`]).
//!
//! Parity lanes: `ai-session`, `fact-check`.

pub mod disputed;
pub mod fact_check;
