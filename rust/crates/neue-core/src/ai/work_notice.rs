//! `core/ai/WorkNotice.kt`: what Ai's notification says on a phone or a tablet, while it works out of sight and when it
//! has answered. Words only; the APK's service shows them.
//!
//! Parity lane: `ai-words`.

use crate::kotlin;

/// `WorkNotice.working(name, doing)`: the ongoing notification's title and words: what it is doing (its first 120
/// units), else that it is answering.
#[must_use]
pub fn working(name: &str, doing: Option<&str>) -> (String, String) {
    let words = doing
        .map(kotlin::trim)
        .filter(|d| !d.is_empty())
        .map_or_else(|| "Answering \u{2014} you can switch apps; it carries on.".to_string(), |d| super::take(d, 120));
    (format!("{name} is working"), words)
}

/// `WorkNotice.answered(name, firstLine, problem)`: the notification when it has answered: what stopped it, else the
/// start of the answer, else that it is done.
#[must_use]
pub fn answered(name: &str, first_line: Option<&str>, problem: Option<&str>) -> (String, String) {
    if let Some(problem) = problem {
        return (format!("{name} stopped"), super::take(kotlin::trim(problem), 160));
    }
    match first_line.filter(|l| !kotlin::is_blank(l)) {
        Some(line) => (format!("{name} answered"), super::take(kotlin::trim(line), 160)),
        None => (format!("{name} is done"), "Open the app to see what it did.".to_string()),
    }
}
