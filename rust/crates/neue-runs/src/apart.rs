//! A model for one piece of work of its own (`studyStep`): a course's step, an exam's position, an arm of the lab's. It has the
//! tools it is offered and no others, and its run is traced as its own. A phone has the same, but for a plan's command-line app.

use std::any::Any;
use std::path::PathBuf;
use std::sync::Arc;

use neue_ai::connect::{self, Keys, With};
use neue_ai::mcp_desk;
use neue_ai::private_folders;
use neue_ai::talk::window;
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::AgentEvent;
use neue_core::ai::providers::providers;
use neue_core::ai::trace::run_trace;
use neue_net::live::Stop;
use neue_pages::library::{day, now};
use neue_pages::study::ways::{Model, Wanted};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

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

/// Where such models are had from.
pub struct Apart {
    root: DataRoot,
    keys: Arc<dyn Keys>,
    traces: Traces,
    version: String,
    desk: bool,
}

impl Apart {
    /// With the app's folder, its keys, the version its tools' server says, and whether a plan's command-line app runs here.
    pub fn new(root: DataRoot, secrets: Secrets, version: &str, desk: bool) -> Self {
        let traces = Traces::new(root.clone(), Arc::new(Here));
        Apart { root, keys: Arc::new(Kept(secrets)), traces, version: version.to_string(), desk }
    }

    fn folder(&self, name: &str) -> Result<PathBuf, String> {
        self.root.file_path(name).map_err(|why| why.to_string())
    }

    /// A model of its own for one piece of work.
    ///
    /// # Errors
    ///
    /// Why there is none, in words.
    pub fn model(&self, wanted: Wanted) -> Result<Model, String> {
        let Wanted { connection, offered, runners, of: (mode, about), sends_effort, halt, .. } = wanted;
        let cli = connect::runs_as_cli(&connection);
        if cli && !self.desk {
            let label = providers::by_id(Some(&connection.provider)).map_or("It", |provider| provider.label);
            return Err(format!("{label} runs on the desktop app only."));
        }
        let stop = Stop::new();
        let ends = stop.clone();
        let halts = halt.also(Box::new(move || ends.stop()));
        let served = if cli {
            let runners = Box::new(move || runners());
            let served = mcp_desk::own(&self.version, offered, runners);
            Some(served.map_err(|_| "The app could not open the tools to the command-line app.")?)
        } else {
            None
        };
        let (work, pictures) = (self.folder(private_folders::CLI_RUN)?, self.folder("ai")?);
        // Past the hold that `Models::backend` puts on a model: a study and a trial stop by themselves as Ai is turned off, and a
        // connection removed under a step of theirs goes on to that step's end.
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
}

#[cfg(test)]
#[path = "apart_tests.rs"]
mod tests;
