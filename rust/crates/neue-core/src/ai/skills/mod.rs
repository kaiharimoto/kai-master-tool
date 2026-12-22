//! `core/ai/skills`: Ai's know-how for one kind of task each, in markdown: how a skill's file is read, listed and
//! replaced ([`skills`]), the ones the app ships ([`built_in_skills`]), and their texts, by what they are for.
//!
//! Parity lanes: `ai-skills`, `ai-memory` (a skill's file in the memory's review).

pub mod built_in_skills;
pub mod course_skills;
pub mod deck_skills;
pub mod effects_skills;
pub mod mapper_skills;
pub mod shootout_skills;
#[allow(clippy::module_inception)]
pub mod skills;
