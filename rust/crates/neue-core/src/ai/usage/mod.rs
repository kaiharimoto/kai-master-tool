//! `core/ai/usage`: what Ai's runs used, read off this device's traces ([`spend`]), and a plan's own reading of its limits
//! where one can be had ([`plan_usage`]). And a sum of money as a person types it ([`dollars`]).

pub mod dollars;
pub mod plan_usage;
pub mod spend;
