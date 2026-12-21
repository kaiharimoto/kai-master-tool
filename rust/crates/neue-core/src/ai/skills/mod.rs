//! `core/ai/skills`: Ai's skills are a later slice. Only how a skill's file is read is here ([`skills`]), which the
//! memory review compares line by line.
//!
//! Parity lane: `ai-memory`.

pub(crate) mod deck_skills;
#[allow(clippy::module_inception)]
pub mod skills;
