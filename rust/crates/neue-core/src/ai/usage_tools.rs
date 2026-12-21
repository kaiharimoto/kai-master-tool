//! `core/ai/UsageTools.kt`: what Ai's runs have used, reading only.
//!
//! Parity lane: `ai-catalogue`.

use super::ai_tools::names_of;
use super::tool_spec::{ToolGroup, ToolSpec, schema};

fn status() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "usage_status",
        &["What your runs have used, by connection: an API's dollars at list prices (dated, '≈'; a model with no price in ", "tokens only) today and this week, and a plan's use as the app counted it over five hours and the week — an ", "estimate, not the plan's own meter, which the app cannot read yet. With a crew running, its budget and how ", "much of it is used. Read it before starting work that will take long."].concat(),
        schema(|_| {}),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

/// `UsageTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![status()]
}

/// `UsageTools.names`.
#[must_use]
pub fn names() -> Vec<String> {
    names_of(&all())
}
