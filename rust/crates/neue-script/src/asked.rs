//! What a script is run with and what comes of it, wherever it runs.

use std::sync::Arc;

use neue_core::json::Element;
use neue_core::world::world_api::{Shown, WorldHost};

/// The app a script asks, as it stood when the run began: a script's own thread reads it.
pub type Host = Arc<dyn WorldHost + Send + Sync>;

/// What to run.
#[derive(Debug, Clone, Copy)]
pub struct Script<'s> {
    /// The code.
    pub code: &'s str,
    /// The name it goes by in an error.
    pub name: &'s str,
    /// The last value is read as data: a function in it fails the run.
    pub data: bool,
}

/// Who hears a run as it goes, from the script's own thread.
#[derive(Clone)]
pub struct Ears {
    /// Each line that is kept, as it is printed.
    pub line: Arc<dyn Fn(&str) + Send + Sync>,
    /// Every line, past what is kept too.
    pub every_line: Arc<dyn Fn(&str) + Send + Sync>,
    /// Asked as the script runs: whether to stop it.
    pub stop: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl Default for Ears {
    fn default() -> Self {
        Self { line: Arc::new(|_| ()), every_line: Arc::new(|_| ()), stop: Arc::new(|| false) }
    }
}

/// `JsRuntime.Result`, with the boards the run asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    /// It came to its end.
    pub ok: bool,
    /// What it printed, as far as that is kept.
    pub out: String,
    /// Why it did not, in words.
    pub err: String,
    /// How long it took.
    pub ms: u64,
    /// More was printed than is kept.
    pub cut: bool,
    /// The last expression's value, when it had one.
    pub value: Option<String>,
    /// The last value as data, when that was asked for.
    pub data: Option<Element>,
    /// The boards it asked for.
    pub shown: Vec<Shown>,
}

/// `JsRuntime.Limits`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The most steps. The engine counts turns of a loop and calls, where Rhino counted each instruction, so the same
    /// number lets a script go further here, never less far.
    pub steps: u64,
    /// The most milliseconds.
    pub millis: u64,
    /// The most characters printed that are kept.
    pub output: usize,
    /// The most memory, in megabytes.
    pub heap_mb: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { steps: 4_000_000_000, millis: 30_000, output: 64_000, heap_mb: 256 }
    }
}
