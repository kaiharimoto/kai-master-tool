//! `core/ai/crew/Assumptions.kt`: what a crew that assumes no went on without, read off an agent's own transcript.
//!
//! Parity lane: `crew-words`.

use crate::ai::chat::{ChatTurn, Part};
use crate::ai::distinct_by;
use crate::kotlin;

/// `Assumptions.PREFIX`.
pub const PREFIX: &str = "Not done:";
const MARK: &str = ", and this crew assumes no";
/// `Assumptions.HEADING`.
pub const HEADING: &str = "Assumed while you were away (counted by the app):";

/// `Assumptions.assumedNo(tool, title)`: what an agent is answered when its crew assumes no.
#[must_use]
pub fn assumed_no(tool: &str, title: &str) -> String {
    format!(
        "{PREFIX} {tool} needs the person's yes ({title}){MARK}. Go on without it, and say in your report what you would have done and why."
    )
}

/// `Assumptions.of(turns)`: each assumption, in order, once.
#[must_use]
pub fn of(turns: &[ChatTurn]) -> Vec<String> {
    let said = turns.iter().flat_map(|t| &t.parts).filter_map(|p| match p {
        Part::ToolResult(r) => {
            let (assumed, _) = r.content.strip_prefix(PREFIX).filter(|_| r.content.contains(MARK))?.split_once(MARK)?;
            Some(kotlin::trim(assumed).to_string())
        }
        _ => None,
    });
    distinct_by(said, Clone::clone)
}

/// `Assumptions.appended(report, turns)`: the report with the app's own list under it.
#[must_use]
pub fn appended(report: &str, turns: &[ChatTurn]) -> String {
    let all = of(turns);
    if all.is_empty() {
        return report.to_string();
    }
    let list: Vec<String> = all.iter().map(|a| format!("- Assumed no: {a}")).collect();
    format!("{}\n\n{HEADING}\n{}", kotlin::trim_end(report), list.join("\n"))
}
