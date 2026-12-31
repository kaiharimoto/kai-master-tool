//! `core/ai/brain/sleep/SleepWords.kt`: a sleep in words, for its review: what it measured before and after, and each
//! change.
//!
//! Parity lane: `ai-sleep`.

use std::fmt::Write as _;

use crate::ai::providers::prices;
use crate::ai::take;
use crate::ai::web::one_line;
use crate::kotlin;

use super::sleep::{
    AI, COOL, DEEP, DISTIL, KEPT, MERGE, REFUSED, RESTATE, REWORD, STANDARD, SleepOp, SleepRecord, UNDONE,
};
use super::sleep_answers;
use super::sleep_ops::raw;

/// `SleepWords.summary(r)`.
#[must_use]
pub fn summary(r: &SleepRecord) -> String {
    let refused = r.ops.iter().filter(|op| op.status == REFUSED).count();
    let passing = r.ops.len() - refused;
    let mut out = format!("Sleep {}: ", r.n);
    if r.ops.is_empty() {
        out.push_str("nothing to tidy. ");
    } else {
        let s = if passing == 1 { "" } else { "s" };
        let no = if refused > 0 { format!(", {refused} refused by the checks") } else { String::new() };
        let _ = write!(out, "{passing} change{s} to review{no}. ");
    }
    let _ = write!(
        out,
        "With every one kept: recall at the table {} of {} (before {}), in chat {} of {} (before {}); entries {} → {}, in \
         view {} → {}.",
        r.after.table,
        r.probes.table.len(),
        r.before.table,
        r.after.chat,
        r.probes.chat.len(),
        r.before.chat,
        r.before.entries,
        r.after.entries,
        r.before.warm,
        r.after.warm
    );
    if r.level == STANDARD {
        let late =
            if r.not_reached > 0 { format!(", {} not reached in its minutes", r.not_reached) } else { String::new() };
        let _ = write!(out, " {} shown to Ai{late}; ", r.ai_shown);
        if r.cost_unknown {
            out.push_str("its cost is not known at list prices.");
        } else {
            let _ = write!(out, "Ai's part cost ≈ {} at list prices.", prices::dollars(r.spent));
        }
    }
    if r.level == DEEP {
        out.push(' ');
        match &r.answers {
            Some(a) => out.push_str(&sleep_answers::words(a)),
            None if !r.batch.is_empty() => {
                let _ = write!(
                    out,
                    "Waiting for the batch of {} answers (up to a day); Ai's ops wait with it.",
                    sleep_answers::calls(r.questions.len())
                );
            }
            None => out.push_str("The answers did not come back."),
        }
        if let Some(said) = r.estimate {
            let _ = write!(out, " Said before it began: ≈ {}.", prices::dollars(said));
        }
    }
    if !r.exam_before.is_empty() {
        let _ = write!(out, " The deck's exam when it began: {}.", r.exam_before);
    }
    if !r.rechecked.is_empty() {
        let s = if r.rechecked.len() == 1 { "" } else { "s" };
        let left = if r.recheck_left > 0 {
            format!("; {} lines wait for the next sleep.", r.recheck_left)
        } else {
            ".".to_string()
        };
        let _ = write!(out, " Ran {} stale item{s} again{left}", r.rechecked.len());
    }
    out
}

/// `SleepWords.op(op)`.
#[must_use]
pub fn op(op: &SleepOp) -> String {
    let ids = op.ids.iter().map(|id| raw(id)).collect::<Vec<_>>().join(", ");
    let why = &op.why;
    let title = op.before.first().map_or_else(String::new, |p| one_line::joined(&p.title));
    match op.kind.as_str() {
        MERGE => {
            let who = if op.by == AI { "Ai: " } else { "" };
            let content = op.content.as_ref().map_or_else(String::new, |c| {
                let body =
                    if kotlin::is_blank(&c.body) { String::new() } else { format!(" — {}", take(&c.body, 300)) };
                format!("\nAs: {}{body}", one_line::joined(&c.title))
            });
            format!("{who}One entry: {ids} — {why}{content}")
        }
        REWORD => format!("Ai: reword {ids} — {why}\nAs: {}", op.content.as_ref().map_or("", |c| c.title.as_str())),
        DISTIL => {
            let made: Vec<String> = op.guide_after.iter().map(|e| format!("• {}", take(e, 200))).collect();
            format!(
                "Ai: {} guide entries as {} — {why}\n{}",
                op.guide_before.len(),
                op.guide_after.len(),
                made.join("\n")
            )
        }
        RESTATE => format!("Ran {ids} ({title}) again — {why}"),
        COOL => format!("Cool {ids} ({title}) — {why}"),
        _ => why.clone(),
    }
}

/// `SleepWords.status(op)`.
#[must_use]
pub fn status(op: &SleepOp) -> &'static str {
    match op.status.as_str() {
        KEPT => "kept",
        UNDONE => "undone",
        REFUSED => "refused",
        _ => "to review",
    }
}
