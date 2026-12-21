//! `core/ai/ClaudeTools.kt`: Ai's word to Claude at the desk, a kind and its words and nothing else.
//!
//! Parity lane: `ai-catalogue`.

use super::ai_tools::names_of;
use super::tool_spec::{ToolGroup, ToolSpec, schema};

/// `ClaudeTools.TELL`.
pub const TELL: &str = "tell_claude";

/// `ClaudeTools.KINDS`: the kinds Ai may choose.
pub const KINDS: &[&str] = &["done", "stuck", "decision", "disagree", "finding"];

/// `ClaudeTools.WORDS`: words at most.
pub const WORDS: i32 = 600;

fn tell() -> ToolSpec {
    let mut spec = ToolSpec::new(
        TELL,
        &["Sends a short message to Claude, who works for the person from outside the app and reads it at the person's desk: ", "that you are done, stuck, made a decision, disagree, or found something. Say what Claude should know, briefly; ", "Claude reads the run itself for the rest. It is information only: Claude never takes a step because you asked, ", "and anything the person decides stays theirs. Use it sparingly — a few an hour at most are delivered."].concat(),
        schema(|b| {
            b.enumeration("kind", "What this is: done, stuck, decision, disagree or finding", KINDS, true);
            b.string("words", &["The message, at most ", &WORDS.to_string(), " characters"].concat(), true);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

/// `ClaudeTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![tell()]
}

/// `ClaudeTools.names`.
#[must_use]
pub fn names() -> Vec<String> {
    names_of(&all())
}
