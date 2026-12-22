//! `core/ai/lab/LabTools.kt`: the tools of a lab run, answered by its own host, deny by default.
//!
//! Parity lane: `harness-lab`.

use super::distinct;
use super::harness_variant::HarnessVariant;
use crate::ai::providers::providers;
use crate::ai::tool_spec::ToolSpec;

/// `LabTools.LAB_OWN`: what the lab answers itself, on the run's own copies.
pub const LAB_OWN: &[&str] = &["reader_guide", "memory_read", "memory", "skill_view", "todo_write"];

/// `LabTools.PASS_THROUGH`: what only reads the app's state, answered by the app's own handlers.
pub const PASS_THROUGH: &[&str] = &[
    "get_deck",
    "list_webs",
    "get_web",
    "get_siding",
    "search_cards",
    "card_info",
    "resolve_cards",
    "calculate",
    "hand_odds",
    "playbook_search",
    "playbook_read",
];

/// `LabTools.NOT_HERE`: what a tool the lab does not answer says.
pub const NOT_HERE: &str = "This tool is not available in this conversation.";

/// `LabTools.ANSWERED`: what a lab run answers: all a variant may offer.
#[must_use]
pub fn answered() -> Vec<&'static str> {
    [LAB_OWN, PASS_THROUGH].concat()
}

/// `LabTools.EFFORTS`: every effort a provider takes, each once.
#[must_use]
pub fn efforts() -> Vec<&'static str> {
    distinct(providers::ALL.iter().flat_map(|p| p.efforts.iter().copied()))
}

/// `LabTools.offered(shipped, variant, catalogue)`: the tools an arm is offered, in the shipped order, added ones after,
/// so a baseline arm sends exactly the shipped list.
#[must_use]
pub fn offered(
    shipped: &[ToolSpec],
    variant: &HarnessVariant,
    catalogue: &dyn Fn(&str) -> Option<ToolSpec>,
) -> Vec<ToolSpec> {
    let e = &variant.tools;
    let has = |list: &[ToolSpec], name: &str| list.iter().any(|t| t.name == name);
    let mut base: Vec<ToolSpec> = match &e.only {
        None => shipped.to_vec(),
        Some(only) => {
            let kept = shipped.iter().filter(|t| only.contains(&t.name)).cloned();
            kept.chain(only.iter().filter(|n| !has(shipped, n)).filter_map(|n| catalogue(n))).collect()
        }
    };
    let added: Vec<ToolSpec> = e.add.iter().filter(|n| !has(&base, n)).filter_map(|n| catalogue(n)).collect();
    base.extend(added);
    let answered = answered();
    base.retain(|t| !e.remove.contains(&t.name) && (answered.contains(&t.name.as_str()) || has(shipped, &t.name)));
    for t in &mut base {
        if let Some((_, words)) = e.describe.0.iter().find(|(name, _)| *name == t.name) {
            t.description.clone_from(words);
        }
    }
    base
}
