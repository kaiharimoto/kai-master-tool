//! `core/ai/Queued.kt`: a message the person wrote while Ai worked, and how its words travel and are read back.
//!
//! On an API they ride on the last result of the next results turn ([`ToolResult::queued`], added to its content on
//! the wire), so the turn stays all results on every wire and in every build. On Claude Code they go in through stdin
//! and are kept as a user turn of text parts led by [`LEAD`]. Either way the model reads them led by [`LEAD`]. No new
//! part.
//!
//! Parity lane: `ai-session`.

use super::chat::{ChatTurn, Part, Role, Text, ToolResult};

/// `Queued`: a message the person wrote while Ai worked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Queued {
    /// Its words.
    pub text: String,
}

/// `QueuedWords.LEAD`.
pub const LEAD: &str = "While you worked, the person wrote: ";

/// `QueuedWords.appended(content, words)`: `content`, then each of `words`, led by [`LEAD`].
#[must_use]
pub fn appended(content: &str, words: &[String]) -> String {
    let mut out = content.to_string();
    for word in words {
        out.push_str("\n\n");
        out.push_str(LEAD);
        out.push_str(word);
    }
    out
}

/// `QueuedWords.onResults(results, q)`: the results with `q` on the last of them.
#[must_use]
pub fn on_results(results: Vec<ToolResult>, q: &[Queued]) -> Vec<ToolResult> {
    let mut results = results;
    if q.is_empty() {
        return results;
    }
    if let Some(last) = results.last_mut() {
        last.queued.extend(q.iter().map(|it| it.text.clone()));
    }
    results
}

/// `QueuedWords.turn(q, at)`: the turn a command-line app read `q` in, one text part a message, each led.
#[must_use]
pub fn turn(q: &[Queued], at: i64) -> ChatTurn {
    ChatTurn::new(Role::User, q.iter().map(|it| Part::Text(Text { text: format!("{LEAD}{}", it.text) })).collect(), at)
}

/// `QueuedWords.of(part)`: the person's words, when `part` is queued words a command-line app read.
#[must_use]
pub fn of(part: &Part) -> Option<&str> {
    match part {
        Part::Text(t) => t.text.strip_prefix(LEAD),
        _ => None,
    }
}

/// `QueuedWords.line(q)`: the words for a command-line app's stdin, every message led, in order.
#[must_use]
pub fn line(q: &[Queued]) -> String {
    q.iter().map(|it| format!("{LEAD}{}", it.text)).collect::<Vec<_>>().join("\n\n")
}
