//! `core/ai/swarm/SwarmRecheck.kt`: the stale items the app's own checks run again at a cycle's start: ids to check and nothing
//! else, since it is no sleep and changes no item's words.
//!
//! Parity lane: `swarm-campaign`.

use crate::ai::brain::sleep::sleep::BrainView;
use crate::ai::brain::sleep::sleep_recheck;

/// `SwarmRecheck.plan(view)`: the ids to run again this cycle, cheapest first, and how many lines wait for the next.
#[must_use]
pub fn plan(view: &BrainView) -> (Vec<String>, i32) {
    let (items, later) = sleep_recheck::plan(view);
    (items.iter().map(|p| format!("p:{}", p.id)).collect(), later)
}
