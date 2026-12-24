//! `core/async/Background.kt`: work that outlives a screen: a job that fails is a line written down and a quiet word, never the
//! app's end. (`async` is a word of Rust's own.) Kotlin's scopes and handlers are its coroutines'; here a job's own runner
//! hands over what it failed with.
//!
//! Parity lane: `operator-updates`.

use crate::ai::take;

/// What a job failed with: its kind, what it said, and the kind and words of what caused it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Thrown {
    /// Its kind, when it has a name.
    pub kind: Option<String>,
    /// What it said.
    pub message: Option<String>,
    /// What caused it.
    pub cause: Option<Box<Thrown>>,
}

/// `Background.Failure`: one job that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// Its scope's name.
    pub place: String,
    /// What it failed with, in words.
    pub what: String,
    /// When.
    pub at: i64,
}

/// `Background.words(e)`: its kind and message and its cause's, one line.
#[must_use]
pub fn words(e: &Thrown) -> String {
    let said = |t: &Thrown, unnamed: &str| {
        let message = t.message.as_ref().map(|m| format!(": {m}")).unwrap_or_default();
        format!("{}{message}", t.kind.as_deref().unwrap_or(unnamed))
    };
    let cause = e.cause.as_ref().map(|c| format!(" ({})", said(c, "null"))).unwrap_or_default();
    take(&format!("{}{cause}", said(e, "Error")).replace('\n', " "), 300)
}
