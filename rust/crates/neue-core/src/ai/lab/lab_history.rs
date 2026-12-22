//! `core/ai/lab/LabHistory.kt`: the lab's history edits: a chapter the book kept stays in the history as a line naming it
//! ([`clear_written`]), and the newest result says how many rounds are left ([`steps_left`]). A turn carrying a provider's
//! own blocks is left whole.
//!
//! Parity lane: `harness-lab`.

use crate::ai::chat::{ChatTurn, Part, Role, ToolUse};
use crate::ai::tool_spec;
use crate::json::{Element, Object};

/// `LabHistory.KEPT_LINE`.
pub const KEPT_LINE: &str = "kept in the book: its words are on disk, read_chapter reads them";

fn opaque(t: &ChatTurn) -> bool {
    t.parts.iter().any(|p| matches!(p, Part::Opaque(_)))
}

/// `LabHistory.clearWritten(turns, after)`: every kept chapter's call cut to a line, once `after` newer turns stand after it.
#[must_use]
pub fn clear_written(turns: &[ChatTurn], after: usize) -> Vec<ChatTurn> {
    let until = turns.len().saturating_sub(after);
    // The calls whose result says the chapter was kept.
    let results = turns.iter().flat_map(ChatTurn::tool_results);
    let kept: Vec<&str> =
        results.filter(|r| !r.is_error && r.content.starts_with("Kept ")).map(|r| r.id.as_str()).collect();
    let mut out = turns.to_vec();
    for t in out.iter_mut().take(until).filter(|t| t.role == Role::Assistant && !opaque(t)) {
        for p in &mut t.parts {
            if let Part::ToolUse(call) = p
                && kept.contains(&call.id.as_str())
                && let Some(chapter) = written(call)
            {
                call.input = stub(chapter);
            }
        }
    }
    out
}

/// `LabHistory.stepsLeft(turns, left)`: the newest turn's last tool result ends with the rounds left; a turn already told,
/// or one with no result, is left alone.
#[must_use]
pub fn steps_left(turns: &[ChatTurn], left: i32) -> Vec<ChatTurn> {
    let mut out = turns.to_vec();
    if let Some(last) = out.last_mut().filter(|t| left >= 1 && t.role == Role::User && !opaque(t)) {
        let result = last.parts.iter_mut().rev().find_map(|p| match p {
            Part::ToolResult(r) => Some(r),
            _ => None,
        });
        if let Some(result) = result.filter(|r| !r.content.contains(LEFT_MARK)) {
            result.content = format!("{}\n\n{}", result.content, left_line(left));
        }
    }
    out
}

/// `LabHistory.LEFT_MARK`.
pub const LEFT_MARK: &str = "(Rounds left in this run:";

/// `LabHistory.leftLine(left)`.
#[must_use]
pub fn left_line(left: i32) -> String {
    let then = if left == 1 {
        "This is the last: write what you have now.)"
    } else {
        "Write what you have before they run out.)"
    };
    format!("{LEFT_MARK} {left}. {then}")
}

/// The chapter a call writes, when it is such a call.
fn written(call: &ToolUse) -> Option<&Object> {
    let name = call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name);
    if name != "reader_guide" || tool_spec::string(&call.input, "action") != Some("write_chapter") {
        return None;
    }
    call.input.get("chapter").and_then(Element::as_object)
}

fn stub(chapter: &Object) -> Object {
    let title = chapter.get("title").and_then(Element::content).unwrap_or_default();
    let mut line = Object::default();
    line.put("title", Element::string(title));
    line.put("note", Element::string(KEPT_LINE));
    let mut input = Object::default();
    input.put("action", Element::string("write_chapter"));
    input.put("chapter", Element::Object(line));
    input
}
