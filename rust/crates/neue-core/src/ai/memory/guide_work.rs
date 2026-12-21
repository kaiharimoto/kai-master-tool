//! `core/ai/memory/GuideWork.kt`: what one Fine Tuning run may add to a deck's guide (`GuideBudget`), and the guide
//! rewritten whole (`GuideRewrite`). A run's room is cost control, never a cap on what Ai knows.
//!
//! `GuideBudget.leftOver` and `carryOver` read a session report's open questions; they are given those here, since
//! the report is a later slice.
//!
//! Parity lane: `ai-memory`.

use crate::ai::tune_intensity::TuneIntensity;
use crate::kotlin;

use super::ai_memory::{self, MemoryDoc, MemoryWrite};
use super::memory_budget::grouped;

/// `GuideBudget.NEXT_RUN`: what an open question begins with when a full run left it for the next.
pub const NEXT_RUN: &str = "Next run:";

/// `GuideBudget.refusal(startUsed, nextUsed, budget, intensity)`: the refusal Ai reads when a write would take this run
/// past its room; none when it fits.
#[must_use]
pub fn refusal(start_used: i32, next_used: i32, budget: i32, intensity: &str) -> Option<String> {
    let added = next_used.wrapping_sub(start_used);
    if added <= budget {
        return None;
    }
    Some(format!(
        "This run has room to add {} characters to the guide at {intensity}, and that would make it {}. The guide itself has no cap; the room is this run's. Tighten or merge entries (replace, remove) if that says it better; otherwise stop writing to the guide in this run, tell the person the run's room is full, and put what you still meant to write in session_report's open_questions, each beginning \u{201c}{NEXT_RUN}\u{201d}: the next run on this deck starts from them.",
        grouped(budget),
        grouped(added)
    ))
}

/// `GuideBudget.brief(intensity)`: how the run's room is said to the model at the start.
#[must_use]
pub fn brief(intensity: TuneIntensity) -> String {
    format!("You may add up to {} characters to the guide in this run.", grouped(intensity.guide_budget()))
}

/// `GuideBudget.leftOver(report)`: what a run that filled its room left for the next, given the report's open
/// questions (none for no report).
#[must_use]
pub fn left_over(open_questions: Option<&[String]>) -> Vec<String> {
    let mark = kotlin::length(NEXT_RUN);
    open_questions
        .unwrap_or_default()
        .iter()
        .map(|q| kotlin::trim(q))
        .filter(|q| q.get(..NEXT_RUN.len()).is_some_and(|head| kotlin::equals_ignore_case(head, NEXT_RUN)))
        .map(|q| kotlin::trim(&crate::ai::text_of(&crate::ai::units(q)[mark..])).to_string())
        .filter(|q| !q.is_empty())
        .collect()
}

/// `GuideBudget.carryOver(report)`: the words a new run on the deck begins with, when the last one filled its room.
#[must_use]
pub fn carry_over(open_questions: Option<&[String]>) -> Option<String> {
    let left = left_over(open_questions);
    if left.is_empty() {
        return None;
    }
    let joined = left.iter().map(|l| l.trim_end_matches('.')).collect::<Vec<_>>().join("; ");
    Some(format!(
        "The last run filled its room in the guide before it was done, and left this to write first: {joined}."
    ))
}

/// `GuideBudget.filled(budget, intensity)`: what the person is told when a run used all of its room.
#[must_use]
pub fn filled(budget: i32, intensity: &str) -> String {
    format!(
        "This run used all of its room in the guide ({} characters at {intensity}). The guide has no cap: what it had left is in its report, and the next Fine Tuning run on this deck carries on from there.",
        grouped(budget)
    )
}

/// `GuideRewrite.entries(text)`: the new guide, one `- ` entry per line, headings and blank lines dropped.
#[must_use]
pub fn rewrite_entries(text: &str) -> Vec<String> {
    let kept = kotlin::lines(text)
        .into_iter()
        .filter(|l| !kotlin::trim_start(l).starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    let parsed = ai_memory::parse(&kept);
    parsed
        .preamble
        .iter()
        .filter(|l| !kotlin::is_blank(l))
        .chain(parsed.entries.iter())
        .map(|e| {
            let t = kotlin::trim(e);
            kotlin::trim(t.strip_prefix("- ").unwrap_or(t)).to_string()
        })
        .filter(|e| !e.is_empty())
        .collect()
}

fn length(text: &str) -> i32 {
    i32::try_from(kotlin::length(text)).unwrap_or(i32::MAX)
}

/// `GuideRewrite.rewrite(doc, text, entryLimit)`: `doc` with its entries replaced by `text`'s.
#[must_use]
pub fn rewrite(doc: &MemoryDoc, text: &str, entry_limit: i32) -> MemoryWrite {
    let next = rewrite_entries(text);
    if next.is_empty() {
        return MemoryWrite::Refused(
            "That would leave the guide empty. Rewrite it with its entries, one \"- \" line each.".to_string(),
        );
    }
    let total = next.iter().map(|e| length(e)).fold(0, i32::wrapping_add);
    if doc.used() > 2000 && total < doc.used() / 10 {
        return MemoryWrite::Refused(format!(
            "That keeps under a tenth of the guide ({total} of {} characters). Rewrite all of it, not part.",
            doc.used()
        ));
    }
    if let Some(long) = next.iter().find(|e| length(e) > entry_limit) {
        return MemoryWrite::Refused(format!(
            "One entry is {} characters; keep each under {entry_limit}, or split it.",
            length(long)
        ));
    }
    let after = MemoryDoc { preamble: doc.preamble.clone(), entries: next };
    let words = summary(doc, &after);
    MemoryWrite::Done(after, words)
}

/// `GuideRewrite.summary(before, after)`.
#[must_use]
pub fn summary(before: &MemoryDoc, after: &MemoryDoc) -> String {
    let same = after.entries.iter().filter(|e| before.entries.contains(e)).count();
    format!(
        "Rewrote the guide: {} entries, {} characters \u{2192} {} entries, {} characters; {same} kept word for word. The person reviews every change when the session ends.",
        before.entries.len(),
        before.used(),
        after.entries.len(),
        after.used()
    )
}
