//! What a run on a deck's goals ([`super::goal`]) may read of them, and say of the one it works on: why it matters, what would prove it
//! done and what comes next. Never that it is done: the app looks at that itself. Kotlin has none of it.

use super::ai_tools::names_of;
use super::goal::record::{CHAPTER, COUNT_MAX, ENTRY, LINE, PLAN};
use super::tool_spec::{ToolGroup, ToolSpec, schema};

/// The tool.
pub const GOAL: &str = "goal";
/// Its action that only reads.
pub const READ: &str = "read";
/// Its action that says something of a goal.
pub const SUGGEST: &str = "suggest";
/// A phase no build is at.
const GIVEN: i32 = 99;
/// The kinds of proof the app can tell today.
pub const PROOFS: &[&str] = &[LINE, ENTRY, CHAPTER, PLAN];

fn goal() -> ToolSpec {
    let mut spec = ToolSpec::new(
        GOAL,
        "The goals of the deck this run works on, kept by the app over every night. read: the goal you work on now as it stands, with what was tried and refused, and the others in a line each. suggest: for the goal you work on, say why it matters for winning (why), what would prove it done (proves, said once and before the work: it stays as it is said) and what comes next (next). The app alone says whether a goal is done, by what is newly proven of the deck, and gives you the next one after your answer.",
        schema(|b| {
            b.enumeration("action", "read or suggest", &[READ, SUGGEST], true);
            b.string("deck_id", "The deck's id, as the app gave it to you", true);
            b.string("why", "suggest: why it matters for winning, in a sentence", false);
            b.string("next", "suggest: what comes next, in a sentence", false);
            b.objects("proves", "suggest: what would prove it done", false, |b| {
                b.enumeration("kind", "line: a line the engine followed (playbook_check). entry: any playbook entry the app's own check stands behind (brain_check). chapter: a chapter of the guide. siding: a siding plan that can be played", PROOFS, true);
                b.string("about", "The part of the deck: plan, lines, decisions, rulings, matchup:<deck id>, siding:<deck id> or guide; leave out for any", false);
                b.integer("count", "How many of them, new ones; default 1", false, Some(1), Some(COUNT_MAX));
            });
        }),
        ToolGroup::Meta,
    );
    // No conversation is offered it as such: the run that works on goals is given it by the code that begins it.
    spec.phase = GIVEN;
    spec
}

/// The one tool.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![goal()]
}

/// Its name, in a list.
#[must_use]
pub fn names() -> Vec<String> {
    names_of(&all())
}
