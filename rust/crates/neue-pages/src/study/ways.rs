//! What a study needs of the app that these pages do not reach themselves: a browser, a model, a voice model that listens, the
//! clock and the log. The app hands them over ([`super::opened_by`]); without them no study begins.

use std::any::Any;
use std::sync::Arc;

use neue_core::ai::agent_loop::{AgentEvent, ModelBackend, ToolRunner};
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, WebSurface};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_profile::DataRoot;

use super::halt::Halt;
use crate::library;

/// Who runs a call: made for each one, on the thread that waits for it.
pub type Runners = Arc<dyn Fn() -> Box<dyn ToolRunner> + Send + Sync>;

/// A model wanted for one piece of work of its own.
pub struct Wanted {
    /// The connection it runs on.
    pub connection: AiConnection,
    /// The settings as they stand now.
    pub prefs: AiPrefs,
    /// The tools it is offered, and no others.
    pub offered: Vec<ToolSpec>,
    /// What runs them, for a command-line app that calls them itself.
    pub runners: Runners,
    /// What its run is traced as, and whose: "study" and the course.
    pub of: (&'static str, String),
    /// Whether an effort is sent where the provider is sent none: an arm of the lab's own.
    pub sends_effort: bool,
    /// Ends its requests.
    pub halt: Halt,
}

/// A model of one piece of work's own.
pub struct Model {
    /// It.
    pub backend: Box<dyn ModelBackend>,
    /// How much it can read, in tokens.
    pub budget: i32,
    /// Its run written down as it goes.
    pub trace: Box<dyn FnMut(&AgentEvent)>,
    /// What it needs for as long as it runs: the server its tools stand behind.
    pub held: Box<dyn Any>,
}

/// A phone's or a tablet's: what a course kept from the desk is read, copied and pointed at a deck with, its exam sat with a model
/// of this device's, and no browser to study one in (`WebSurfaces.android.kt`, `VideoListening.android.kt`).
pub struct Phone {
    /// Told what happened: its log.
    pub says: fn(&str),
    /// Its models ([`Ways::model`]).
    pub models: Models,
}

/// Where a piece of work's own model is had.
pub type Models = Box<dyn Fn(Wanted) -> Result<Model, String> + Send + Sync>;

/// What a phone says instead of studying (`WebSurfaces.missing`).
const DESK_ALONE: &str =
    "Studying a course needs the desktop app for now: it reads the course in Chrome or Edge there.";
/// What it says of a video (`VideoListening.missing`).
const DEAF: &str = "Listening to a course's videos needs the desktop app.";

impl Ways for Phone {
    fn missing(&self, _: &str) -> Option<String> {
        Some(DESK_ALONE.into())
    }

    fn launch(&self, _: &DataRoot, _: &str, _: &str, _: &Halt) -> Result<Box<dyn WebSurface>, Fault> {
        Err(Fault::Said(DESK_ALONE.into()))
    }

    fn model(&self, wanted: Wanted) -> Result<Model, String> {
        (self.models)(wanted)
    }

    fn deaf(&self, _: &str) -> Option<String> {
        Some(DEAF.into())
    }

    fn transcribe(&self, _: &[u8], _: &str, _: f64, _: &Halt) -> Result<Vec<Line>, String> {
        Err(DEAF.into())
    }

    fn event(&self, words: &str) {
        (self.says)(words);
    }

    fn now(&self) -> i64 {
        library::now()
    }

    fn chance(&self) -> f64 {
        0.5
    }
}

/// What the app hands over.
pub trait Ways: Send + Sync + 'static {
    /// `WebSurfaces.missing(custom)`: why there is no browser here to study in.
    fn missing(&self, custom: &str) -> Option<String>;

    /// `WebSurfaces.launch`: a browser on `start`, in the app's own profile under `root`. Whatever it waits for ends when
    /// `halt` stops, and it answers nothing after.
    ///
    /// # Errors
    ///
    /// Why it did not open.
    fn launch(&self, root: &DataRoot, start: &str, custom: &str, halt: &Halt) -> Result<Box<dyn WebSurface>, Fault>;

    /// A model of its own, for one piece of work.
    ///
    /// # Errors
    ///
    /// Why there is none, in words.
    fn model(&self, wanted: Wanted) -> Result<Model, String>;

    /// `VideoListening.missing(model)`: why a video cannot be listened to here.
    fn deaf(&self, model: &str) -> Option<String>;

    /// `VideoListening.transcribe`: what was said in a recording made at `rate`.
    ///
    /// # Errors
    ///
    /// Why it could not be heard.
    fn transcribe(&self, sound: &[u8], model: &str, rate: f64, halt: &Halt) -> Result<Vec<Line>, String>;

    /// `DiagnosticLog.event`.
    fn event(&self, words: &str);

    /// The time, in milliseconds.
    fn now(&self) -> i64;

    /// `Random.nextDouble()`.
    fn chance(&self) -> f64;

    /// `delay(ms)`: whether the whole of it was waited.
    fn rest(&self, ms: i64, halt: &Halt) -> bool {
        halt.rest(ms)
    }
}
