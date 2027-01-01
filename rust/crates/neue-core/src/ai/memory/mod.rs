//! `core/ai/memory`: Ai's memory, markdown files it writes itself ([`ai_memory`]), what of them goes in front of the
//! model ([`memory_budget`]), how a file is read a part at a time ([`memory_query`]), whose notes are read now
//! ([`memory_scope`]), what Ai learned for the person to keep or undo ([`memory_review`]), the assistant's voice
//! ([`persona`]), how much of the person's profile is known ([`profile_coverage`]), and what a Fine Tuning run may add
//! to a guide ([`guide_work`]), what a past conversation read before its words are given to another
//! ([`quoted`]), and what was read before an entry was written ([`read_from`]).
//!
//! Parity lanes: `ai-memory`, `ai-windows` (memory's marks), `ai-evidence` (`safeId`).

pub mod ai_memory;
pub mod guide_work;
pub mod memory_budget;
pub mod memory_query;
pub mod memory_review;
pub mod memory_scope;
pub mod persona;
pub mod profile_coverage;
pub mod quoted;
pub mod read_from;
pub mod reflection;
pub mod remembered;
