//! The inbox as the operator holds it: `operator/inbox.jsonl` and Ai's own store beside it, and the readers who wait on it.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_core::kotlin;
use neue_core::operator::claude_channel::ChannelVerdict;
use neue_core::operator::operator_inbox::{
    AI_FILE, FILE, FILE_LIMIT, InboxFiles, InboxMessage, Judged, KEEP, OperatorInbox,
};
use neue_core::operator::operator_log::FOLDER;
use neue_profile::DataRoot;

/// How often one who waits is looked for: whether they are still there.
const LOOK: Duration = Duration::from_secs(1);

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
        self.root.append_entry(&at, format!("{line}\n").as_bytes()).map_err(|why| kind(&why))
    }

    fn save_ai(&mut self, text: &str) -> Result<(), String> {
        self.root.create_dir(FOLDER).map_err(|why| kind(&why))?;
        self.root.write(&path(AI_FILE), text.as_bytes()).map_err(|why| kind(&why))
    }

    fn failed(&mut self, words: &str) {
        (self.says)(&format!("Claude at your desk: {words}"));
    }
}

/// `FileToChange.read`: a file that is about to be changed, or whose being empty lets something go; none when there is none.
///
/// # Errors
///
/// It is there and cannot be read, so it is not to be written over.
pub(crate) fn to_change(root: &DataRoot, name: &str) -> Result<Option<String>, String> {
    let at = path(name);
    match root.read(&at) {
        Ok(bytes) => Ok(Some(kotlin::decode_to_string(&bytes))),
        Err(why) => match root.file_path(&at) {
            Ok(file) if std::fs::symlink_metadata(&file).is_err() => Ok(None),
            _ => Err(format!("{name} is there and could not be read, so it is left as it is ({why})")),
        },
    }
}

/// What the files held, or none while one that is there does not read: then nothing is posted or written, what is waiting
/// is not known, and they are read again by whoever asks next.
type Held = Option<OperatorInbox<Kept>>;

/// The inbox, for every thread that posts or reads.
pub struct Inbox {
    root: DataRoot,
    says: Arc<dyn Fn(&str) + Send + Sync>,
    clock: fn() -> i64,
    kept: Mutex<Held>,
    /// Why they do not read; empty while they do. Said once in the log.
    why: Mutex<String>,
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
    pub fn new(root: &DataRoot, clock: fn() -> i64, says: Says) -> Self {
        let inbox = Self {
            root: root.clone(),
            says: says.into(),
            clock,
            kept: Mutex::default(),
            why: Mutex::default(),
            posted: Condvar::new(),
        };
        drop(inbox.held());
        inbox
    }

    fn read(&self) -> Result<OperatorInbox<Kept>, String> {
        let (own, of_ai) = (to_change(&self.root, FILE)?, to_change(&self.root, AI_FILE)?);
        let says = Arc::clone(&self.says);
        let mut kept = OperatorInbox::new(Kept { root: self.root.clone(), says: Box::new(move |words| says(words)) });
        kept.restore(&own.unwrap_or_default(), of_ai.as_deref(), (self.clock)());
        Ok(kept)
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        if kept.is_none() {
            let mut why = self.why.lock().unwrap_or_else(PoisonError::into_inner);
            match self.read() {
                Ok(read) => {
                    *kept = Some(read);
                    why.clear();
                }
                Err(now) => {
                    if why.is_empty() {
                        (self.says)(&format!("Claude at your desk: {now}. What acts waits until it reads"));
                    }
                    *why = now;
                }
            }
        }
        kept
    }

    fn of<T: Default>(&self, does: impl FnOnce(&mut OperatorInbox<Kept>) -> T) -> T {
        self.held().as_mut().map(does).unwrap_or_default()
    }

    /// Why what is waiting is not known now; none while it is.
    pub fn unread(&self) -> Option<String> {
        let shut = self.held().is_none();
        shut.then(|| self.why.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }

    /// `post(kind, words, about)`: the app's own word, and whoever waits is woken.
    ///
    /// # Errors
    ///
    /// Not a kind of the app's own, or the inbox does not read.
    pub fn post(&self, kind: &str, words: &str, about: &[String], now: i64) -> Result<Option<InboxMessage>, String> {
        if let Some(why) = self.unread() {
            return Err(format!("a message was not kept: {why}"));
        }
        let posted = self.of(|kept| Some(kept.post(kind, words, about, "", now)));
        self.posted.notify_all();
        posted.unwrap_or(Ok(None))
    }

    /// `postAi(draft, judge)`: a word of Ai's, judged on every message kept, and whoever waits is woken.
    ///
    /// # Errors
    ///
    /// It is not one of Ai's, or the inbox does not read.
    pub fn post_ai(
        &self,
        draft: InboxMessage,
        judge: impl FnOnce(&[InboxMessage], i64) -> ChannelVerdict,
        now: i64,
    ) -> Result<Judged, String> {
        let judged = match self.held().as_mut() {
            Some(kept) => kept.post_ai(draft, judge, now),
            None => return Err(self.unread().unwrap_or_else(|| "try again".to_string())),
        };
        self.posted.notify_all();
        judged
    }

    /// `holdTurn(conversation, turnAt, taint)`; none where the inbox does not read, and then nothing holds.
    pub fn hold_turn(&self, conversation: &str, turn_at: i64, taint: &[String], now: i64) -> Option<InboxMessage> {
        let held = self.of(|kept| Some(kept.hold_turn(conversation, turn_at, taint, now)));
        self.posted.notify_all();
        held
    }

    /// `endTurn(conversation, turnAt, words)`, with what was kept there by then; none where the inbox does not read.
    pub fn end_turn(
        &self,
        conversation: &str,
        turn_at: i64,
        words: &str,
        changes: i64,
        now: i64,
    ) -> Option<InboxMessage> {
        let ended = self.of(|kept| Some(kept.end_turn(conversation, turn_at, words, changes, now)));
        self.posted.notify_all();
        ended
    }

    /// `after(cursor, limit)`.
    pub fn after(&self, cursor: i64, limit: usize) -> Vec<InboxMessage> {
        self.of(|kept| kept.after(cursor, limit))
    }

    /// `last`.
    pub fn last(&self) -> i64 {
        self.of(|kept| kept.last())
    }

    /// `missed(cursor)`.
    pub fn missed(&self, cursor: i64) -> bool {
        self.of(|kept| kept.missed(cursor))
    }

    /// `fromAi()`.
    pub fn from_ai(&self, now: i64) -> Vec<InboxMessage> {
        self.of(|kept| kept.from_ai(now))
    }

    /// `everything()`.
    pub fn everything(&self, now: i64) -> Vec<InboxMessage> {
        self.of(|kept| kept.everything(now))
    }

    /// `wait(cursor, ms, limit)`: what came after `cursor`, waited for as long as `within`, and no longer than `over` is unsaid
    /// and whoever waits is not `gone`. One who is gone is given nothing: what came would be kept as read by nobody.
    pub fn wait(
        &self,
        cursor: i64,
        within: Duration,
        limit: usize,
        (over, gone): (&AtomicBool, &dyn Fn() -> bool),
    ) -> Vec<InboxMessage> {
        let until = Instant::now() + within;
        let mut kept = self.held();
        loop {
            if gone() {
                return Vec::new();
            }
            if let Some(came) = kept.as_mut().and_then(|kept| kept.look(cursor, limit)) {
                return came;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() || over.load(Ordering::SeqCst) {
                return Vec::new();
            }
            kept = self.posted.wait_timeout(kept, left.min(LOOK)).unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// Whoever waits looks again at whether they still should.
    pub fn nudge(&self) {
        drop(self.held());
        self.posted.notify_all();
    }
}
