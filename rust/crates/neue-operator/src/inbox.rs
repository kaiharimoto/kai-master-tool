//! The inbox as the operator holds it: `operator/inbox.jsonl` and Ai's own store beside it, and the readers who wait on it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_core::kotlin;
use neue_core::operator::operator_inbox::{AI_FILE, FILE, FILE_LIMIT, InboxFiles, InboxMessage, KEEP, OperatorInbox};
use neue_core::operator::operator_log::FOLDER;
use neue_profile::DataRoot;

/// Where a failure is said: the app's log.
pub type Says = Box<dyn Fn(&str) + Send + Sync>;

struct Kept {
    root: DataRoot,
    says: Says,
}

fn path(name: &str) -> String {
    format!("{FOLDER}/{name}")
}

fn kind(why: &neue_profile::Refusal) -> String {
    why.to_string()
}

impl InboxFiles for Kept {
    fn append(&mut self, line: &str) -> Result<(), String> {
        let at = path(FILE);
        self.root.create_dir(FOLDER).map_err(|why| kind(&why))?;
        if self.root.size(&at).is_ok_and(|size| i64::try_from(size).is_ok_and(|size| size > FILE_LIMIT)) {
            let text = kotlin::decode_to_string(&self.root.read(&at).map_err(|why| kind(&why))?);
            let lines: Vec<&str> = text.lines().collect();
            let tail = lines[lines.len().saturating_sub(KEEP)..].join("\n") + "\n";
            self.root.write(&at, tail.as_bytes()).map_err(|why| kind(&why))?;
        }
        self.root.append(&at, format!("{line}\n").as_bytes()).map_err(|why| kind(&why))
    }

    fn save_ai(&mut self, text: &str) -> Result<(), String> {
        self.root.create_dir(FOLDER).map_err(|why| kind(&why))?;
        self.root.write(&path(AI_FILE), text.as_bytes()).map_err(|why| kind(&why))
    }

    fn failed(&mut self, words: &str) {
        (self.says)(&format!("Claude at your desk: {words}"));
    }
}

/// The inbox, for every thread that posts or reads.
pub struct Inbox {
    kept: Mutex<OperatorInbox<Kept>>,
    posted: Condvar,
}

impl std::fmt::Debug for Inbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Inbox").finish_non_exhaustive()
    }
}

impl Inbox {
    /// What the files of `root` held.
    #[must_use]
    pub fn new(root: &DataRoot, now: i64, says: Says) -> Self {
        let read = |name: &str| root.read(&path(name)).ok().map(|bytes| kotlin::decode_to_string(&bytes));
        let mut kept = OperatorInbox::new(Kept { root: root.clone(), says });
        kept.restore(&read(FILE).unwrap_or_default(), read(AI_FILE).as_deref(), now);
        Self { kept: Mutex::new(kept), posted: Condvar::new() }
    }

    fn held(&self) -> MutexGuard<'_, OperatorInbox<Kept>> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `post(kind, words, about)`: the app's own word, and whoever waits is woken.
    ///
    /// # Errors
    ///
    /// Not a kind of the app's own.
    pub fn post(&self, kind: &str, words: &str, about: &[String], now: i64) -> Result<Option<InboxMessage>, String> {
        let posted = self.held().post(kind, words, about, "", now).map_err(|why| format!("{why:?}"));
        self.posted.notify_all();
        posted
    }

    /// `after(cursor, limit)`.
    pub fn after(&self, cursor: i64, limit: usize) -> Vec<InboxMessage> {
        self.held().after(cursor, limit)
    }

    /// `last`.
    pub fn last(&self) -> i64 {
        self.held().last()
    }

    /// `missed(cursor)`.
    pub fn missed(&self, cursor: i64) -> bool {
        self.held().missed(cursor)
    }

    /// `fromAi()`.
    pub fn from_ai(&self, now: i64) -> Vec<InboxMessage> {
        self.held().from_ai(now)
    }

    /// `everything()`.
    pub fn everything(&self, now: i64) -> Vec<InboxMessage> {
        self.held().everything(now)
    }

    /// `wait(cursor, ms, limit)`: what came after `cursor`, waited for as long as `within`, and no longer than `over` is unsaid.
    pub fn wait(&self, cursor: i64, within: Duration, limit: usize, over: &AtomicBool) -> Vec<InboxMessage> {
        let until = Instant::now() + within;
        let mut kept = self.held();
        loop {
            if let Some(came) = kept.look(cursor, limit) {
                return came;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || over.load(Ordering::SeqCst) {
                return Vec::new();
            }
            kept = self.posted.wait_timeout(kept, left).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// Whoever waits looks again at whether they still should.
    pub fn nudge(&self) {
        drop(self.held());
        self.posted.notify_all();
    }
}
