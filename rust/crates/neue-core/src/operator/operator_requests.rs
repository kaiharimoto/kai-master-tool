//! `core/operator/OperatorRequests.kt`: an operate call made safe to send again: the same id within a day is given the first
//! answer, and nothing runs twice.
//!
//! Parity lane: `operator-log`.

use super::operator_log::{LENIENT, read_lines};
use crate::ai::take;
use crate::kotlinx;
use crate::kotlinx_class;

/// `FILE`.
pub const FILE: &str = "requests.jsonl";
/// `KEEP_MS`.
pub const KEEP_MS: i64 = 24 * 3_600_000;
/// `MAX`.
pub const MAX: usize = 500;
/// `TEXT_MAX`.
pub const TEXT_MAX: usize = 4_000;
/// `ID_MAX`.
pub const ID_MAX: usize = 128;

kotlinx_class! {
    /// `Answered`: a request's answer.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Answered {
        /// The id Claude chose.
        "id" => pub id: String,
        /// The tool.
        "tool" => pub tool: String,
        /// When it was answered.
        "at" => pub at: i64,
        /// The answer.
        "text" => pub text: String,
        /// Whether it was an error.
        "error" => pub error: bool,
    }
}

/// `OperatorRequests`, its clock handed in.
#[derive(Debug, Clone, Default)]
pub struct OperatorRequests {
    answered: Vec<Answered>,
    running: Vec<String>,
}

impl OperatorRequests {
    /// `restore(lines)`.
    pub fn restore(&mut self, text: &str, now: i64) {
        for a in read_lines(text, &LENIENT) {
            self.put(a);
        }
        self.prune(now);
    }

    /// A map's `put`: an id known already keeps its place.
    fn put(&mut self, a: Answered) {
        match self.answered.iter_mut().find(|k| k.id == a.id) {
            Some(old) => *old = a,
            None => self.answered.push(a),
        }
    }

    /// `before(id, tool)`: what to answer without running it, or none to run it, which this marks as under way.
    pub fn before(&mut self, id: &str, tool: &str, now: i64) -> Option<Answered> {
        self.prune(now);
        if let Some(a) = self.answered.iter().find(|a| a.id == id) {
            let (text, error) = if a.tool == tool {
                (format!("(Answered before for request {id}, nothing run again.) {}", a.text), a.error)
            } else {
                (format!("request_id {id} was used for {}: choose a new id for each request.", a.tool), true)
            };
            return Some(Answered { text, error, ..a.clone() });
        }
        if self.running.iter().any(|r| r == id) {
            let text = format!("Request {id} is still under way: its answer comes when it ends. Send it again then.");
            return Some(Answered { id: id.to_string(), tool: tool.to_string(), at: now, text, error: true });
        }
        self.running.push(id.to_string());
        None
    }

    /// `after(id, tool, text, error)`: its answer, kept; the line for the file.
    pub fn after(&mut self, id: &str, tool: &str, text: &str, error: bool, now: i64) -> String {
        self.running.retain(|r| r != id);
        let a = Answered { id: id.to_string(), tool: tool.to_string(), at: now, text: take(text, TEXT_MAX), error };
        let line = kotlinx::encode(&a, &LENIENT).unwrap_or_default();
        self.put(a);
        self.prune(now);
        line
    }

    fn prune(&mut self, now: i64) {
        let cut = now.wrapping_sub(KEEP_MS);
        self.answered.retain(|a| a.at >= cut);
        self.answered.drain(..self.answered.len().saturating_sub(MAX));
    }
}
