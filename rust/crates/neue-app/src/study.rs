//! What a course's study needs of this computer (`neue_pages::study::ways`): the person's own browser, a model of its own for
//! each step, the clock and the log.

use std::any::Any;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::path::PathBuf;
use std::sync::Arc;

use neue_ai::connect::{self, Keys, With};
use neue_ai::mcp_desk;
use neue_ai::private_folders;
use neue_ai::talk::window;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, WebSurface};
use neue_core::ai::trace::run_trace;
use neue_net::browser;
use neue_net::live::Stop;
use neue_pages::library::{day, now};
use neue_pages::study::halt::Halt;
use neue_pages::study::ways::{Model, Wanted, Ways};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

/// `CourseStudies.PROFILE`: the study's browser profile, with the person's login to the course: on this device alone.
const PROFILE: &str = "browser";
/// What a build without a voice model that listens says.
const DEAF: &str = "This version cannot listen to a video yet. The app you have now can.";

/// The keys, as Ai's connections ask for them.
struct Kept(Secrets);

impl Keys for Kept {
    fn get(&self, name: &str) -> Option<String> {
        self.0.get(name)
    }

    fn all(&self) -> Vec<String> {
        self.0.values()
    }
}

struct Here;

impl Clock for Here {
    fn now(&self) -> i64 {
        now()
    }

    fn today(&self) -> String {
        day(now())
    }
}

/// This computer's ways.
pub struct Desk {
    root: DataRoot,
    keys: Arc<dyn Keys>,
    traces: Traces,
    version: String,
}

impl Desk {
    /// With the app's folder, its keys, and the version its tools' server says.
    pub fn new(root: DataRoot, secrets: Secrets, version: &str) -> Self {
        let traces = Traces::new(root.clone(), Arc::new(Here));
        Desk { root, keys: Arc::new(Kept(secrets)), traces, version: version.to_string() }
    }

    fn folder(&self, name: &str) -> Result<PathBuf, String> {
        self.root.file_path(name).map_err(|why| why.to_string())
    }
}

impl Ways for Desk {
    fn missing(&self, custom: &str) -> Option<String> {
        browser::missing(custom).map(str::to_string)
    }

    fn launch(
        &self,
        root: &DataRoot,
        start: &str,
        custom: &str,
        stops: Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Result<Box<dyn WebSurface>, Fault> {
        let none = || Fault::Said(browser::missing(custom).unwrap_or("The browser did not start.").to_string());
        let program = browser::find(custom).ok_or_else(none)?;
        let profile = root.file_path(PROFILE).map_err(|why| Fault::Said(why.to_string()))?;
        Ok(Box::new(browser::launch(&program, &profile, start, true, &[], stops)?))
    }

    fn model(&self, wanted: Wanted) -> Result<Model, String> {
        let Wanted { connection, offered, runners, of: (mode, about), sends_effort, halt, .. } = wanted;
        let stop = Stop::new();
        let ends = stop.clone();
        let halts = halt.also(Box::new(move || ends.stop()));
        let served = if connect::runs_as_cli(&connection) {
            let runners = Box::new(move || runners());
            let served = mcp_desk::own(&self.version, offered, runners);
            Some(served.map_err(|_| "The app could not open the tools to the command-line app.")?)
        } else {
            None
        };
        let (work, pictures) = (self.folder(private_folders::CLI_RUN)?, self.folder("ai")?);
        let backend = connect::backend(
            &connection,
            With {
                keys: Arc::clone(&self.keys),
                folders: (&work, &pictures),
                reaches: served.as_ref().map(|s| s.reaches().clone()),
                stop,
                now,
                sends_effort,
            },
        )?;
        // A course's id is its address's last words: the trace keeps a hash of it, never what was studied. A lab's run is its own.
        let session = if mode.starts_with("lab") { about } else { run_trace::session("course", &about) };
        let tracing = self.traces.begin(mode, &session, &connection);
        let mut tracing = Some(tracing);
        let trace = Box::new(move |event: &AgentEvent| {
            if let Some(run) = &tracing {
                run.event(event);
            }
            // One let go of before its end was stopped.
            if matches!(event, AgentEvent::Done { .. } | AgentEvent::Failed { .. })
                && let Some(run) = tracing.take()
            {
                run.end(false);
            }
        });
        let held: Box<dyn Any> = Box::new((halts, served));
        Ok(Model { backend, budget: window(&connection), trace, held })
    }

    fn deaf(&self, _model: &str) -> Option<String> {
        Some(DEAF.to_string())
    }

    fn transcribe(&self, _: &[u8], _: &str, _: f64, _: &Halt) -> Result<Vec<Line>, String> {
        Err(DEAF.to_string())
    }

    fn event(&self, words: &str) {
        crate::crashes::event(words);
    }

    fn now(&self) -> i64 {
        now()
    }

    fn chance(&self) -> f64 {
        // When a page is loaded is nothing secret: the standard library's hasher, which the system's own chance keys.
        let drawn = RandomState::new().build_hasher().finish();
        // 53 bits, which a double holds whole.
        let whole = u32::try_from(drawn >> 32).unwrap_or(0);
        f64::from(whole) / (f64::from(u32::MAX) + 1.0)
    }
}
