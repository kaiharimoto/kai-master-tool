//! `AiTraces.kt`: every run of Ai's, kept for this launch and written a line a run into `ai/traces/<day>.jsonl`, the days
//! past two weeks deleted. This device's alone, and never a word of the conversation: when it ran, which tools, how long,
//! what it cost.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::agent_loop::{AgentEvent, BackendEvent, ModelBackend};
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::trace::run_trace::{self, RunTrace, RunTracer};
use neue_core::ai::usage::spend;
use neue_core::stored::generated::AiConnection;
use neue_profile::DataRoot;

use crate::counted::{Calls, Counted, Left};
use crate::programs::find;

/// Where they are, in the data folder.
const FOLDER: &str = "ai/traces";
/// `AiTraces.MAX`: how many of this launch's are kept at hand.
const MOST: usize = 200;

/// Whether a key stands in the environment that `provider`'s app is started in and takes before the plan: by Claude Code's documentation with
/// `-p` always, and by Codex's in `codex exec`. That there is one, and nothing of it.
fn key_in_the_environment(provider: &str) -> bool {
    let name = match providers::by_id(Some(provider)).map(|p| p.wire) {
        Some(Wire::ClaudeCli) => "ANTHROPIC_API_KEY",
        Some(Wire::CodexCli) => "CODEX_API_KEY",
        _ => return false,
    };
    find::env(name).is_some()
}

/// The clock a run is dated by.
pub trait Clock: Send + Sync {
    /// Now, epoch ms.
    fn now(&self) -> i64;
    /// Today here, `YYYY-MM-DD`.
    fn today(&self) -> String;
}

/// The traces of a data folder.
#[derive(Clone)]
pub struct Traces(Arc<Book>);

struct Book {
    root: DataRoot,
    clock: Arc<dyn Clock>,
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    recent: Vec<RunTrace>,
    live: Vec<(u64, RunTracer)>,
    begun: u64,
    /// The ids given since the app was opened.
    given: HashSet<String>,
    /// The day the old ones were last looked for.
    pruned: String,
    /// What each plan's command-line app last said of who pays for it: whether an API key does.
    keys: HashMap<String, bool>,
}

impl Held {
    /// `idOf(session, now)`: the id of a run begun now: a crew's agents are all of one conversation, and begin at once (B1270).
    fn id_of(&mut self, session: &str, now: i64) -> String {
        let mut id = format!("{session}-{now}");
        let mut n = 1;
        while !self.given.insert(id.clone()) {
            n += 1;
            id = format!("{session}-{now}-{n}");
        }
        id
    }
}

impl std::fmt::Debug for Traces {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Traces").finish_non_exhaustive()
    }
}

/// A run under way, traced. One let go of without an end was stopped.
#[derive(Debug)]
pub struct Tracing {
    book: Traces,
    id: Option<u64>,
    calls: Calls,
}

impl Traces {
    /// Those of `root`, by `clock`.
    #[must_use]
    pub fn new(root: DataRoot, clock: Arc<dyn Clock>) -> Self {
        Self(Arc::new(Book { root, clock, held: Mutex::default() }))
    }

    /// The clock they are dated by.
    #[must_use]
    pub fn clock(&self) -> Arc<dyn Clock> {
        self.0.clock.clone()
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `tracedFor(ai, mode, session, connection)`: a run begun. Every run of Ai's goes through this.
    #[must_use]
    pub fn begin(&self, mode: &str, session: &str, connection: &AiConnection) -> Tracing {
        let now = self.0.clock.now();
        let mut held = self.held();
        let id = held.id_of(session, now);
        let tracer = RunTracer::new(&id, session, mode, &connection.provider, &connection.model, now)
            .at(connection.base_url.as_deref());
        held.begun += 1;
        let id = held.begun;
        held.live.push((id, tracer));
        drop(held);
        let calls = Calls::default();
        calls.traced_in(self, id);
        Tracing { book: self.clone(), id: Some(id), calls }
    }

    /// This launch's runs, the newest last.
    #[must_use]
    pub fn recent(&self) -> Vec<RunTrace> {
        self.held().recent.clone()
    }

    /// The runs under way, what they spent so far counted.
    #[must_use]
    pub fn live(&self) -> Vec<RunTrace> {
        self.held().live.iter().map(|(_, tracer)| tracer.live()).collect()
    }

    /// `read(days)`: the runs of the last `days` days on this device, the oldest first; a line that does not read is passed by.
    #[must_use]
    pub fn read(&self, days: usize) -> Vec<RunTrace> {
        let mut files = self.0.root.list(FOLDER).unwrap_or_default();
        files.retain(|name| name.strip_suffix(".jsonl").is_some());
        files.sort();
        let from = files.len().saturating_sub(days);
        let texts = files[from..].iter().filter_map(|name| self.0.root.read(&format!("{FOLDER}/{name}")).ok());
        texts.flat_map(|bytes| run_trace::read(&String::from_utf8_lossy(&bytes))).collect()
    }

    /// `readKnown(days)`: the same for whoever must not take what does not read for nothing: every run of those days, and those
    /// under way, each counted once.
    ///
    /// # Errors
    ///
    /// The folder is there and cannot be listed, or a file of it does not read: what the runs used is not known.
    pub fn read_known(&self, days: usize) -> Result<Vec<RunTrace>, String> {
        // Before the files: one that ends meanwhile is in both, and is counted by its file.
        let live = self.live();
        let root = &self.0.root;
        let mut files = match root.list(FOLDER) {
            Ok(files) => files,
            Err(why) => match root.file_path(FOLDER).map(std::fs::symlink_metadata) {
                Ok(Err(gone)) if gone.kind() == std::io::ErrorKind::NotFound => Vec::new(),
                _ => return Err(why.to_string()),
            },
        };
        files.retain(|name| name.strip_suffix(".jsonl").is_some());
        files.sort();
        let mut all = Vec::new();
        for name in &files[files.len().saturating_sub(days)..] {
            let bytes = root.read(&format!("{FOLDER}/{name}")).map_err(|why| why.to_string())?;
            all.extend(run_trace::read_strict(&String::from_utf8_lossy(&bytes))?);
        }
        let under_way: Vec<RunTrace> = live.into_iter().filter(|run| !all.iter().any(|t| t.id == run.id)).collect();
        all.extend(under_way);
        Ok(all)
    }

    /// What a call of the run `id` used that nobody took: a round of its, while it is under way.
    pub(crate) fn cut(&self, id: u64, left: Left) {
        if let Some((_, tracer)) = self.held().live.iter_mut().find(|(live, _)| *live == id) {
            let costed = tracer.live().usage.cost_usd.is_some();
            tracer.round(&left.beside(costed));
        }
    }

    /// What `provider`'s command-line app says of who pays: its own word as it runs, or as it is asked who is signed in.
    pub fn paid(&self, provider: &str, by_key: bool) {
        self.held().keys.insert(provider.to_string(), by_key);
    }

    /// Whether what `connection` runs in a plan's command-line app is paid for by an API key: by what the app last said, and until it says
    /// anything by whether there is a key in the environment it is started in, which it takes before the plan.
    #[must_use]
    pub fn by_key(&self, connection: &AiConnection) -> bool {
        self.pays_by_key(&connection.provider)
    }

    fn pays_by_key(&self, provider: &str) -> bool {
        let said = self.held().keys.get(provider).copied();
        said.unwrap_or_else(|| key_in_the_environment(provider))
    }

    fn keep(&self, trace: RunTrace) {
        let by_key = spend::is_plan(&trace.provider) && self.pays_by_key(&trace.provider);
        let trace = RunTrace { by_key, ..trace };
        let today = self.0.clock.today();
        let mut held = self.held();
        // Written while it is held: two runs ending together never run their lines into each other.
        if let Ok(line) = run_trace::line(&trace) {
            let root = &self.0.root;
            let file = format!("{FOLDER}/{}", run_trace::file(&today));
            let _ = root.create_dir(FOLDER).and_then(|()| root.append_entry(&file, format!("{line}\n").as_bytes()));
            if held.pruned != today {
                let all = root.list(FOLDER).unwrap_or_default();
                let names: Vec<&str> = all.iter().map(String::as_str).collect();
                for old in run_trace::stale(&names, &today) {
                    let _ = root.remove_file(&format!("{FOLDER}/{old}"));
                }
                held.pruned = today;
            }
        }
        held.recent.push(trace);
        let over = held.recent.len().saturating_sub(MOST);
        held.recent.drain(..over);
    }
}

impl Tracing {
    /// Its calls are counted among `calls`, which outlive it.
    #[must_use]
    pub fn of(mut self, calls: &Calls) -> Self {
        if let Some(id) = self.id {
            calls.traced_in(&self.book, id);
        }
        self.calls = calls.clone();
        self
    }

    /// `model` of `on`, its calls counted here though it is stopped under them.
    pub(crate) fn counted<'a, M: ModelBackend>(&self, model: M, on: &AiConnection) -> Counted<'a, M> {
        Counted::new(model, on, self.book.clock(), self.calls.clone())
    }

    /// The same, for whoever keeps it.
    #[must_use]
    pub fn counts(&self, model: Box<dyn ModelBackend>, on: &AiConnection) -> Box<dyn ModelBackend> {
        self.calls.counts(model, on, self.book.clock())
    }

    /// What a call used that nobody took, put in here by whoever counts it elsewhere too.
    pub(crate) fn cut(&self, left: Left) {
        if let Some(id) = self.id {
            self.book.cut(id, left);
        }
    }

    fn with(&self, what: impl FnOnce(&mut RunTracer, i64)) {
        let now = self.book.0.clock.now();
        let mut held = self.book.held();
        if let Some((_, tracer)) = held.live.iter_mut().find(|(id, _)| Some(*id) == self.id) {
            what(tracer, now);
        }
    }

    /// The loop's event, its words passed over.
    pub fn event(&self, event: &AgentEvent) {
        self.with(|tracer, now| run_trace::feed(tracer, event, now));
        if matches!(event, AgentEvent::Round { .. }) {
            self.calls.taken();
        }
    }

    /// A backend's event, of a turn asked of it alone.
    pub fn turn_event(&self, event: &BackendEvent) {
        self.with(|tracer, _| match event {
            BackendEvent::Finished { usage, served, .. } => {
                tracer.served(served);
                if let Some(usage) = usage {
                    tracer.round(usage);
                }
            }
            BackendEvent::Spent(usage) | BackendEvent::Lost { usage: Some(usage), .. } => tracer.round(usage),
            BackendEvent::Failed { message, .. } => tracer.failed(message),
            _ => {}
        });
        if matches!(
            event,
            BackendEvent::Finished { .. } | BackendEvent::Spent(_) | BackendEvent::Lost { usage: Some(_), .. }
        ) {
            self.calls.taken();
        }
    }

    /// It is over, by itself or stopped.
    pub fn end(mut self, stopped: bool) {
        self.over(stopped);
    }

    fn over(&mut self, stopped: bool) {
        let Some(id) = self.id.take() else { return };
        let now = self.book.0.clock.now();
        let tracer = {
            let mut held = self.book.held();
            held.live.iter().position(|(live, _)| *live == id).map(|at| held.live.remove(at).1)
        };
        if let Some(mut tracer) = tracer {
            self.book.keep(tracer.finish(now, stopped));
        }
    }
}

impl Drop for Tracing {
    fn drop(&mut self) {
        self.over(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The time is read before the book is held: agents on two threads may come with it out of order.
    #[test]
    fn a_moment_that_comes_late_gives_no_id_twice() {
        let mut held = Held::default();
        let ids: Vec<String> = [1_000, 1_001, 1_000, 1_001].map(|now| held.id_of("crew", now)).into();
        assert_eq!(ids, ["crew-1000", "crew-1001", "crew-1000-2", "crew-1001-2"]);
    }
}
