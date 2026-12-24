//! `core/ai/code`: Ai's code (W.4): a package and its files ([`code_package`]), how it runs ([`package_harness`]), the
//! gates that admit it ([`admission`]) with the wrong versions its tests must catch ([`mutants`]), the critic that may
//! only veto it ([`code_critic`]), this device's admissions and the tools ([`code_tools`]), and what an admitted
//! package's answer becomes: a reading ([`code_reading`]), an agent ([`agent_recipe`]) or a search's guess
//! ([`prior_package`]). Running a script is the World's, a later slice: the gates are handed what runs it.
//!
//! Parity lanes: `ai-code`, `ai-catalogue` (the tools' specs).

pub mod admission;
pub mod agent_recipe;
pub mod code_critic;
pub mod code_mounts;
pub mod code_package;
pub mod code_reading;
pub mod code_tools;
pub mod mutants;
pub mod package_harness;
pub mod prior_package;
