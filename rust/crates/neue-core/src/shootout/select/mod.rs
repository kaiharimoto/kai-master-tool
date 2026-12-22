//! `core/shootout/select`: which hand to show next, and when enough is known.
//!
//! Parity lanes: `shootout-run` and `shootout-sim`, whose sessions it deals.

pub mod picker;
pub mod proposal;
pub mod real_world;
pub mod stop_rule;
mod targets;
