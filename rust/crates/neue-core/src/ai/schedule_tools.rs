//! `core/ai/ScheduleTools.kt`: a crew on a rhythm, never set without the person's yes.
//!
//! Parity lane: `ai-catalogue`.

use super::ai_tools::names_of;
use super::tool_spec::{ToolGroup, ToolSpec, schema};

fn run() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "schedule_run",
        &["Set a crew to run on a rhythm, when the person asked for that: what it should do, a preset (look-only, study, ", "free-hand), a budget per run in minutes, and how often ('daily', 'weekly', 'every N hours'). The person sees ", "it all on a card and says yes or no, every time; it runs only on this computer, while the app is open, each run ", "a new conversation."].concat(),
        schema(|b| {
            b.string("brief", "What each run should do", true);
            b.enumeration("preset", "Where each run starts from", &["look-only", "study", "free-hand"], false);
            b.integer("minutes", "Each run's budget in minutes", false, Some(1), Some(24 * 60));
            b.string("every", "How often: 'daily', 'weekly' or 'every N hours'", true);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

/// `ScheduleTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![run()]
}

/// `ScheduleTools.names`.
#[must_use]
pub fn names() -> Vec<String> {
    names_of(&all())
}
