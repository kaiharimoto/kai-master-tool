//! `core/shootout/teach`: how Ai learns to judge as the person does, and how far it has earned it. Its answers are a
//! judge of their own, and count towards trust only on hands it never learned from.
//!
//! Parity lanes: `shootout-trust`, `shootout-teach`, and `shootout-bench` for the set and the briefs.

pub mod agreement;
pub mod apprentice;
pub mod calibration_set;
pub mod example_bank;
pub mod hand_kinds;
pub mod judge_ablation;
pub mod judge_brief;
pub mod priors_brief;
pub mod rubric;
pub mod teach_steps;
pub mod trust;
