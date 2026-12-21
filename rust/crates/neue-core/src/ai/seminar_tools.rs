//! `core/ai/SeminarTools.kt`: the seminars the person recorded, read by Ai; both only read.
//!
//! Parity lane: `ai-catalogue`.

use super::ai_tools::names_of;
use super::tool_spec::{ToolGroup, ToolSpec, schema};

fn seminar_search() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "seminar_search",
        &["Searches the seminars the person recorded — what they said while teaching a deck, and what they did in the builder and ", "at the duel table — and lists each line found with its seminar and moment (cite it as seminar:<id>@mm:ss). With no ", "query, lists the seminars kept for the deck, newest first. Read around a hit with seminar_read."].concat(),
        schema(|b| {
            b.string("query", "Words to find (a card, a situation, a reason)", false);
            b.integer("limit", "How many hits (default 20)", false, Some(1), Some(40));
            b.string("deck_id", "Another deck's seminars (default: the deck in view; \"all\" for every deck)", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn seminar_read() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "seminar_read",
        &["Reads one seminar's timeline a part at a time: each line `[mm:ss] You: \"…\"` (what the person said, from its start to its ", "end) or `[mm:ss] Builder · …` / `Duel · …` (what they did), in time order. Give part to go on (the answer says how many ", "there are), or from/to (mm:ss) for a stretch. The person's words are theirs: cite each thing learned as ", "seminar:<id>@mm:ss."].concat(),
        schema(|b| {
            b.string("id", "The seminar's id, from seminar_search", true);
            b.integer("part", "Which part, from 1 (default 1)", false, Some(1), None);
            b.string("from", "Read from this moment (mm:ss), instead of a part", false);
            b.string("to", "Read up to this moment (mm:ss)", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

/// `SeminarTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![seminar_search(), seminar_read()]
}

/// `SeminarTools.names`.
#[must_use]
pub fn names() -> Vec<String> {
    names_of(&all())
}
