//! `core/ai/providers`: every way to reach a model ([`providers`]), a model's id as a person says it
//! ([`model_names`]), the list prices a run is costed at ([`prices`]), what setup reuses of the connections made
//! ([`saved_connections`]), and the setup wizard's steps and words ([`setup_steps`], [`setup_guide`]).
//!
//! Parity lanes: `ai-trace` (the prices a trace is costed at), `ai-providers`.

pub mod model_names;
pub mod prices;
#[allow(clippy::module_inception)]
pub mod providers;
pub mod saved_connections;
pub mod setup_guide;
pub mod setup_steps;
