//! `core/ai/crew`: Ai's crews are a later slice. Only the most an advisor may be asked to read is here
//! ([`consult_brief`]), which `consult`'s schema says, and what an agent of Ai's own is ([`agent_role`]).
//!
//! Parity lanes: `ai-catalogue`, `ai-code` (the role).

pub mod agent_role;
pub mod consult_brief;
