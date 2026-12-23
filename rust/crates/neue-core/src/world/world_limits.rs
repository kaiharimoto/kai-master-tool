//! `core/world/WorldLimits.kt`: the World's limits, where a run's whole output goes, and a file read a page at a time.
//!
//! Parity lane: `world-pages`.

use crate::ai::{text_of, units};
use crate::kotlin;

use super::desk::world_address::base_36;

/// `WorldLimits.MAX_FILE`: a world file, in characters.
pub const MAX_FILE: usize = 16 * 1024 * 1024;
/// `WorldLimits.RUN_OUTPUT`: a run's output kept in the Terminal and the record.
pub const RUN_OUTPUT: usize = 64_000;
/// `WorldLimits.EDITOR_IN_PLACE`: the Editor edits a file in place up to this.
pub const EDITOR_IN_PLACE: usize = 1024 * 1024;
/// `WorldLimits.READ_PAGE`: `world_read`'s page.
pub const READ_PAGE: i32 = 16_000;
/// `WorldLimits.SCRIPT_READ_PAGE`: `ygo.read`'s page.
pub const SCRIPT_READ_PAGE: i32 = 256 * 1024;
/// `WorldLimits.KNOWLEDGE_PAGE`: `ygo.knowledge.read`'s page.
pub const KNOWLEDGE_PAGE: i32 = 256 * 1024;
/// `WorldLimits.KNOWLEDGE_HITS`: `ygo.knowledge.search`'s hits.
pub const KNOWLEDGE_HITS: i32 = 200;
/// `WorldLimits.RUN_SECONDS`: a run's time by default,
pub const RUN_SECONDS: i32 = 30;
/// `WorldLimits.RUN_SECONDS_MAX`: and at most when Ai asks.
pub const RUN_SECONDS_MAX: i32 = 120;

/// `RunLog.path(runAt)`: the log's path under `files/`.
#[must_use]
pub fn log_path(run_at: i64) -> String {
    format!("out/{}.log", base_36(run_at))
}

/// `RunLog.pointer(runAt)`: the line the Terminal and the record end with when the output was cut.
#[must_use]
pub fn pointer(run_at: i64) -> String {
    format!("\u{2026} the whole output is in {}", log_path(run_at))
}

/// `RunLog.Collector`: a run's every line, written down only when there is more than is kept.
#[derive(Debug, Clone, Default)]
pub struct Collector {
    out: String,
    length: usize,
    full: bool,
    needed: bool,
}

impl Collector {
    /// `line(text)`.
    pub fn line(&mut self, text: &str) {
        let next = self.length + kotlin::length(text) + 1;
        if next > RUN_OUTPUT {
            self.needed = true;
        }
        if self.full {
            return;
        }
        if next > MAX_FILE {
            let megabytes = MAX_FILE / (1024 * 1024);
            self.out.push_str(&format!("\u{2026} (past {megabytes} MB, the rest was not kept)\n"));
            self.full = true;
            return;
        }
        self.out.push_str(text);
        self.out.push('\n');
        self.length = next;
    }

    /// `text()`.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.out
    }

    /// `full`: a runaway loop filled it.
    #[must_use]
    pub fn full(&self) -> bool {
        self.full
    }

    /// `needed`: more was printed than is kept.
    #[must_use]
    pub fn needed(&self) -> bool {
        self.needed
    }
}

/// `WorldPage`: a page of a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldPage {
    /// The page.
    pub text: String,
    /// Where it starts.
    pub from: usize,
    /// Where the next one starts, none at the end.
    pub next: Option<usize>,
    /// The file's length.
    pub total: usize,
}

impl WorldPage {
    /// `WorldPage.of(content, from, size)`: a page ends at a line break where one is near.
    #[must_use]
    pub fn of(content: &str, from: i32, size: i32) -> Self {
        let all = units(content);
        let total = all.len();
        let start = usize::try_from(from).unwrap_or(0).min(total);
        let long = usize::try_from(size.max(1)).unwrap_or(1);
        let mut end = total.min(start + long);
        if end < total
            && let Some(nl) = all[..end].iter().rposition(|u| *u == u16::from(b'\n'))
            && nl >= start + usize::try_from(size / 2).unwrap_or(0)
        {
            end = nl + 1;
        }
        Self { text: text_of(&all[start..end]), from: start, next: Some(end).filter(|e| *e < total), total }
    }

    /// `footer(path)`: where the page was, and how to read on.
    #[must_use]
    pub fn footer(&self, path: &str) -> String {
        let (from, total) = (self.from, self.total);
        match self.next {
            None if from == 0 => String::new(),
            None => format!("({path}: characters {from}\u{2013}{total} of {total}, the end.)"),
            Some(next) => {
                format!("({path}: characters {from}\u{2013}{next} of {total}. world_read with from: {next} reads on.)")
            }
        }
    }
}
