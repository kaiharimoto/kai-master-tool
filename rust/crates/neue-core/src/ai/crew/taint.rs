//! `core/ai/crew/Taint.kt`: a task that read outside the app is tainted, and every knowledge write it makes waits for the
//! person's Keep. Taint travels with a report; nothing in one lifts it.
//!
//! Parity lane: `crew-words`.

use crate::ai::distinct_by;
use crate::ai::tool_spec;
use crate::ai::tool_tiers::OUTWARD;
use crate::ai::web::one_line;
use crate::json::Object;
use crate::kotlin;

/// `CliNames.CLAUDE_PREFIX`: the app's own tools, as a command-line app names them.
pub const OURS: &str = "mcp__neue__";

/// `Taint.readsOutside(tool)`: whether it brings outside words in.
#[must_use]
pub fn reads_outside(tool: &str) -> bool {
    OUTWARD.contains(&tool) || tool.starts_with("course_") || tool == "replay_library"
}

/// `Taint.KNOWLEDGE_READS`: reads of a deck's knowledge, which take on the sources of a tainted write that waits there.
pub const KNOWLEDGE_READS: &[&str] =
    &["playbook_read", "playbook_search", "memory_read", "brain_read", "brain_search", "recall", "reader_guide"];

/// `Taint.PROVIDER_WEB`.
pub const PROVIDER_WEB: &str = "the provider's own web search";

/// `Taint.UNREADABLE`: a record of outside reads that could not be read is tainted for every reader.
pub const UNREADABLE: &str = "unknown: its record of outside reads could not be read";

/// `Taint.providerReads(name)`: whether a tool the provider ran on its own side read outside the app; every one but the few
/// that only keep the model's own notes.
#[must_use]
pub fn provider_reads(name: &str) -> bool {
    !name.starts_with(OURS) && !PROVIDER_LOCAL.contains(&kotlin::lowercase(kotlin::trim(name)).as_str())
}

/// `Taint.PROVIDER_LOCAL`.
pub const PROVIDER_LOCAL: &[&str] = &["todowrite", "todo_write", "todoread", "exitplanmode", "consulted its advisor"];

const ASKED_BY: &[&str] = &["url", "query", "q", "name", "player", "card", "course_id", "id"];

/// `Taint.source(tool, input)`: the tool and what it was asked, one line.
#[must_use]
pub fn source(tool: &str, input: &Object) -> String {
    let what = ASKED_BY.iter().find_map(|key| tool_spec::string(input, key)).map(kotlin::trim);
    let said = what.map_or_else(|| tool.to_string(), |w| format!("{tool} {}", one_line::of(w, 120, false)));
    one_line::of(&said, one_line::MAX, false)
}

/// `Taint.words(sources)`: the first four, the rest counted.
#[must_use]
pub fn words(sources: &[String]) -> String {
    let all = distinct_by(sources, |s| s.as_str());
    let first: Vec<&str> = all.iter().take(MAX).map(|s| s.as_str()).collect();
    let more = if all.len() > MAX { format!("; and {} more", all.len() - MAX) } else { String::new() };
    format!("read from outside: {}{more}", first.join("; "))
}

/// `Taint.add(now, more)`: one line each, distinct, bounded.
#[must_use]
pub fn add(now: &[String], more: &[String]) -> Vec<String> {
    let lines = more.iter().map(|m| one_line::of(m, one_line::MAX, false)).filter(|m| !m.is_empty());
    let mut all = distinct_by(now.iter().cloned().chain(lines), Clone::clone);
    all.truncate(KEEP);
    all
}

const MAX: usize = 4;
const KEEP: usize = 40;
