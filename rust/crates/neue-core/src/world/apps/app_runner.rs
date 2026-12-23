//! `core/world/apps/AppRunner.kt`: what an engine that runs an app must answer. State goes in and comes out as JSON text;
//! nothing of the script's lives between calls.
//!
//! Parity lane: `world-apps`.

use crate::kotlin;
use crate::world::world_api::Shown;

use super::ui_tree::UiTree;

/// `AppCode`: an app's code at one version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppCode {
    /// The app.
    pub slug: String,
    /// The version.
    pub version: i32,
    /// `main.js`.
    pub source: String,
}

/// `AppCall`: what one call of an app came to.
#[derive(Debug, Clone, PartialEq)]
pub enum AppCall<T> {
    /// It answered.
    Ok {
        /// What.
        value: T,
        /// How long it took.
        ms: i64,
        /// The pages it pinned.
        shown: Vec<Shown>,
        /// What it printed.
        printed: Vec<String>,
    },
    /// A throw, a stop or a limit.
    Failed(Failed),
}

/// `AppCall.Failed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// The function and the event: `on(press draw)`.
    pub call: String,
    /// The error in words.
    pub error: String,
    /// Where in `main.js`.
    pub line: Option<i32>,
    /// How long it took.
    pub ms: i64,
    /// It was stopped.
    pub stopped: bool,
}

impl Failed {
    /// `words`: one line for over the app.
    #[must_use]
    pub fn words(&self) -> String {
        let at = self.line.map(|l| format!(" at line {l}")).unwrap_or_default();
        let first = kotlin::lines(&self.error).first().copied().unwrap_or_default();
        format!("{} failed{at}: {first}", self.call)
    }
}

/// `AppRunner`, the part of it that is no engine's: a new app checked before anything opens, `init` and then `view` once.
pub fn check(init: impl FnOnce() -> AppCall<String>, view: impl FnOnce(&str) -> AppCall<UiTree>) -> AppCall<UiTree> {
    match init() {
        AppCall::Failed(f) => AppCall::Failed(f),
        AppCall::Ok { value, .. } => view(&value),
    }
}
