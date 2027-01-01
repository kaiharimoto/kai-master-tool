//! `core/operator/RunsBrief.kt`: a crew's state in one compact read: a line for the crew, then one a task, never a brief or a
//! report.
//!
//! Parity lane: `operator-digest`.

use std::fmt::Write;

use crate::ai::crew::crew_fold::{CrewSnapshot, TaskState, TaskView};
use crate::ai::web::one_line;
use crate::ai::{first_max, long_to_double};
use crate::kotlin::{self, double_to_string, round_to_long};

/// `PROGRESS`.
pub const PROGRESS: usize = 80;
/// `WHY`.
pub const WHY: usize = 140;

fn some(text: &str) -> Option<&str> {
    Some(text).filter(|t| !kotlin::is_blank(t))
}

fn named(text: &str) -> String {
    one_line::called(text, one_line::MAX)
}

/// `crew(conversation, s, now)`. Every word out of its log is on this line and quoted, where Kotlin gives some as they stand.
#[must_use]
pub fn crew(conversation: &str, s: &CrewSnapshot, now: i64) -> String {
    let counts = tallied(s.tasks.iter().map(|t| t.state.word().to_string()));
    let counts: Vec<String> = counts.iter().map(|(word, n)| format!("{n} {word}")).collect();
    let state = if s.over {
        "over"
    } else if s.active().next().is_some() {
        "working"
    } else {
        "idle"
    };
    let mut out = format!("crew {} \u{b7} {state} \u{b7} {} tasks", named(conversation), s.tasks.len());
    if !counts.is_empty() {
        let _ = write!(out, " ({})", counts.join(", "));
    }
    out += " \u{b7} ";
    out += &spend(s.spent.input.wrapping_add(s.spent.output), s.spent.cost_usd);
    if let Some(limit) = &s.limit {
        let _ = write!(out, " \u{b7} {}", one_line::quoted(limit, WHY));
    }
    if let Some(why) = &s.over_why {
        let _ = write!(out, " \u{b7} ended: {}", one_line::quoted(why, WHY));
    }
    if let Some(asking) = &s.asking {
        let _ = write!(out, " \u{b7} budget asks: {}", one_line::quoted(asking, WHY));
    }
    let short = |t: &&TaskView| t.state.ended() && t.state != TaskState::Done && !kotlin::is_blank(&t.why);
    if let Some(t) = first_max(s.tasks.iter().filter(short), |t| t.ended_at.unwrap_or(0)) {
        let _ = write!(out, " \u{b7} last error: {}: {}", named(&t.id), one_line::quoted(&t.why, WHY));
    }
    for t in &s.tasks {
        out += &task(t, now);
    }
    out
}

fn task(t: &TaskView, now: i64) -> String {
    let mut out = format!("\n- {} {} \u{b7} {}", named(&t.id), named(&t.role), t.state.word());
    if let Some(model) = some(&t.served).or_else(|| some(&t.model)) {
        let _ = write!(out, " \u{b7} {}", named(model));
    }
    if t.spawned_at > 0 {
        let ms = t.ended_at.unwrap_or(now).wrapping_sub(t.spawned_at).max(0);
        let _ = write!(out, " \u{b7} {} min", round_to_long(long_to_double(ms) / 60_000.0));
    }
    let _ = write!(out, " \u{b7} {}", spend(t.spent.input.wrapping_add(t.spent.output), t.spent.cost_usd));
    if let Some(part) = some(&t.part) {
        let _ = write!(out, " \u{b7} part {}", one_line::quoted(part, 40));
    }
    if let Some(asked) = &t.waiting_on {
        let _ = write!(out, " \u{b7} waiting on the person: {}", one_line::quoted(asked, PROGRESS));
    } else if let Some(why) = some(&t.why).filter(|_| t.state.ended()) {
        let _ = write!(out, " \u{b7} {}", one_line::quoted(why, WHY));
    } else if let Some(progress) = some(&t.progress) {
        let _ = write!(out, " \u{b7} {}", one_line::quoted(progress, PROGRESS));
    }
    out
}

fn spend(tokens: i64, usd: Option<f64>) -> String {
    let k = if tokens >= 1000 {
        let tenths = round_to_long(long_to_double(tokens) / 100.0);
        format!("{}k tok", double_to_string(long_to_double(tenths) / 10.0))
    } else {
        format!("{tokens} tok")
    };
    match usd {
        None => k,
        Some(usd) => format!("{k} ${}", double_to_string(long_to_double(round_to_long(usd * 100.0)) / 100.0)),
    }
}

/// `groupingBy { it }.eachCount()`: each value and how many, in the order they first came.
pub(super) fn tallied<T: PartialEq>(items: impl IntoIterator<Item = T>) -> Vec<(T, usize)> {
    let mut out: Vec<(T, usize)> = Vec::new();
    for item in items {
        match out.iter_mut().find(|(k, _)| *k == item) {
            Some((_, n)) => *n += 1,
            None => out.push((item, 1)),
        }
    }
    out
}
