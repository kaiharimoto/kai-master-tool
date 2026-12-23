//! `core/ai/crew/CrewLog.kt`: one line of a crew's log ([`CrewEntry`]), appended and never edited, and the log as a file
//! (`<data>/ai/crews/<conversation>/log-<started>.jsonl`): kai's stored data, read by every shape an older build wrote.
//!
//! A kind is a word, not an enum: a newer build's is read and passed over.
//!
//! Parity lane: `crew-log`.

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

kotlinx_class! {
    /// `CrewEntry`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct CrewEntry {
        /// Its place in the log.
        "seq" => pub seq: i32,
        /// When.
        "at" => pub at: i64,
        /// A task's id, [`ROOT`], [`PERSON`] or [`SUPERVISOR`].
        "from" => pub from: String,
        /// Whom it is for; empty for everyone.
        "to" => pub to: String = String::new(),
        /// What happened.
        "kind" => pub kind: String,
        /// In words.
        "text" => pub text: String = String::new(),
        /// On [`SPAWNED`]: the task's role.
        "role" => pub role: Option<String> = None,
        /// On [`SPAWNED`]: who started it.
        "parent" => pub parent: Option<String> = None,
        /// On [`SPAWNED`]: the rounds of tools it may take.
        "steps" => pub steps: Option<i32> = None,
        /// On [`ENDED`] and [`BUDGET`]: how.
        "state" => pub state: Option<String> = None,
        /// On [`SPENT`]: new tokens read.
        "input" => pub input: i64 = 0,
        /// Tokens written.
        "output" => pub output: i64 = 0,
        /// Tokens read from the cache.
        "cacheRead" => pub cache_read: i64 = 0,
        /// Tokens written to the cache.
        "cacheWrite" => pub cache_write: i64 = 0,
        /// What the call cost.
        "costUsd" => pub cost_usd: Option<f64> = None,
        /// On [`SPAWNED`]: the lane it runs in.
        "lane" => pub lane: Option<String> = None,
        /// On [`SPAWNED`]: the model its route resolved to.
        "model" => pub model: Option<String> = None,
        /// On [`SPAWNED`]: what it claimed.
        "claims" => pub claims: Option<Vec<String>> = None,
        /// On [`SPENT`] and [`ENDED`]: the model the provider said answered.
        "served" => pub served: Option<String> = None,
        /// On [`ROOT_IDLE`] and the run's end: why the root's run ended.
        "why" => pub why: Option<String> = None,
    }
}

impl CrewEntry {
    /// An entry of a kind, the rest at its defaults; its place is given as it is appended.
    #[must_use]
    pub fn new(at: i64, from: &str, kind: &str) -> Self {
        Self {
            seq: 0,
            at,
            from: from.to_string(),
            to: String::new(),
            kind: kind.to_string(),
            text: String::new(),
            role: None,
            parent: None,
            steps: None,
            state: None,
            input: 0,
            output: 0,
            cache_read: 0,
            cache_write: 0,
            cost_usd: None,
            lane: None,
            model: None,
            claims: None,
            served: None,
            why: None,
        }
    }
}

/// `CrewEntry.ROOT`: the panel's conversation.
pub const ROOT: &str = "root";
/// `CrewEntry.PERSON`.
pub const PERSON: &str = "person";
/// `CrewEntry.SUPERVISOR`.
pub const SUPERVISOR: &str = "supervisor";
/// `CrewEntry.SPAWNED`.
pub const SPAWNED: &str = "spawned";
/// `CrewEntry.STARTED`.
pub const STARTED: &str = "started";
/// `CrewEntry.PROGRESS`.
pub const PROGRESS: &str = "progress";
/// `CrewEntry.NOTE`.
pub const NOTE: &str = "note";
/// `CrewEntry.SPENT`.
pub const SPENT: &str = "spent";
/// `CrewEntry.REPORT`.
pub const REPORT: &str = "report";
/// `CrewEntry.ENDED`.
pub const ENDED: &str = "ended";
/// `CrewEntry.CLAIMED`: its claims taken.
pub const CLAIMED: &str = "claimed";
/// `CrewEntry.CONFLICT`: its claims waited for.
pub const CONFLICT: &str = "conflict";
/// `CrewEntry.RELEASED`: its claims let go of.
pub const RELEASED: &str = "released";
/// `CrewEntry.PROFILE`: the profile the crew runs under, its first entry.
pub const PROFILE: &str = "profile";
/// `CrewEntry.BUDGET`: its budget asked about or spent.
pub const BUDGET: &str = "budget";
/// `CrewEntry.ASKED`.
pub const ASKED: &str = "asked";
/// `CrewEntry.GOING_ON`.
pub const GOING_ON: &str = "going-on";
/// `CrewEntry.STOPPED`.
pub const STOPPED: &str = "stopped";
/// `CrewEntry.CLOSED`: a question the app closed under.
pub const CLOSED: &str = "closed";
/// `CrewEntry.OVER`: the crew's run is over.
pub const OVER: &str = "over";
/// `CrewEntry.RESUMED`.
pub const RESUMED: &str = "resumed";
/// `CrewEntry.PART`: a task's work begins a part.
pub const PART: &str = "part";
/// `CrewEntry.ALIVE`: once a minute while a budgeted crew works.
pub const ALIVE: &str = "alive";
/// `CrewEntry.TRANSCRIPT_FULL`: a task can no longer be resumed.
pub const TRANSCRIPT_FULL: &str = "transcript-full";
/// `CrewEntry.ROOT_BUSY`.
pub const ROOT_BUSY: &str = "root-busy";
/// `CrewEntry.ROOT_IDLE`.
pub const ROOT_IDLE: &str = "root-idle";
/// `CrewEntry.ROOT_WAITING`.
pub const ROOT_WAITING: &str = "root-waiting";
/// `CrewEntry.ROOT_WOKE`.
pub const ROOT_WOKE: &str = "root-woke";
/// `CrewEntry.WAITING`: a task waits on the person.
pub const WAITING: &str = "waiting";
/// `CrewEntry.ANSWERED`.
pub const ANSWERED: &str = "answered";
/// `CrewEntry.DONE`.
pub const DONE: &str = "done";
/// `CrewEntry.FAILED`.
pub const FAILED: &str = "failed";
/// `CrewEntry.CANCELLED`.
pub const CANCELLED: &str = "cancelled";

/// `CrewLog.FOLDER`.
pub const FOLDER: &str = "crews";

const JSON: Config = Config { ignore_unknown_keys: true, explicit_nulls: false, ..Config::DEFAULT };

/// `CrewLog.file(started)`: a crew's file for one run of the app.
#[must_use]
pub fn file(started: i64) -> String {
    format!("log-{started}.jsonl")
}

/// `CrewLog.line(entry)`.
///
/// # Errors
///
/// A cost that is no number, as Kotlin throws.
pub fn line(entry: &CrewEntry) -> Result<String, Failure> {
    kotlinx::encode(entry, &JSON)
}

/// `CrewLog.read(text)`: every line that reads as an entry, in order; a torn one is passed over.
#[must_use]
pub fn read(text: &str) -> Vec<CrewEntry> {
    kotlin::lines(text)
        .into_iter()
        .filter(|l| !kotlin::is_blank(l))
        .filter_map(|l| kotlinx::decode(l, &JSON).ok())
        .collect()
}
