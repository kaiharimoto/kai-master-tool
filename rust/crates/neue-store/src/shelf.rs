//! The library as the window holds it. What is written to it is written on a thread of its own, one thing after another, so that a
//! drive that takes its time, or sleeps, holds nobody's window (B1189).
//!
//! There is one connection, and it goes with the work: while anything is written the thread has it, and it comes back once nothing
//! waits any more. Whoever reads the library meanwhile waits for it, by reading ([`Deref`]), and so finds every save that was asked
//! for before. A second connection would find the file held by the first, and could read it as it was before a save.

use std::cell::OnceCell;
use std::ops::{Deref, DerefMut};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::ErrorCode;

use crate::Database;

/// What the thread is called.
pub const THREAD: &str = "the library";

/// How long another program that holds the file is waited for: rusqlite's own.
const WAITED: Duration = Duration::from_secs(5);
/// The same once it was waited for that long as the app closes ([`Shelf::waits_once`]).
const HARDLY: Duration = Duration::from_millis(20);

/// How long `library` waits now for another program that holds its file.
pub fn waited(library: &Database) -> Duration {
    let ms: Option<u32> = library.query_row("PRAGMA busy_timeout", [], |row| row.get(0)).ok();
    ms.map_or(WAITED, |ms| Duration::from_millis(ms.into()))
}

/// Something to do with the library.
type Job = Box<dyn FnOnce(&Database) + Send>;

/// Whoever is told that something was done.
type Wakes = Arc<dyn Fn() + Send + Sync>;

/// What waits for the thread, in order, each with what it is called; and whether the thread took its leave.
#[derive(Default)]
struct Waiting {
    jobs: Vec<(Option<&'static str>, Job)>,
    /// What is done once none of those waits.
    after: Vec<Job>,
    over: bool,
}

/// When something is done, of what waits.
#[derive(Clone, Copy)]
enum Turn {
    First,
    Next,
    Last,
}

/// The connection while the thread has it.
struct Away {
    waiting: Arc<Mutex<Waiting>>,
    back: Receiver<Database>,
}

/// The library, here or with the thread that writes to it.
pub struct Shelf {
    here: OnceCell<Database>,
    away: Option<Away>,
    /// Whom to tell where work is done away from the window; none where it is done at once, on the thread that asks.
    wakes: Option<Wakes>,
}

/// What was asked of the library, as it comes.
pub struct Asked<T>(Receiver<T>);

/// An answer, as far as it has come.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer<T> {
    /// It is done, and this came of it.
    Came(T),
    /// It is still to be done.
    Waits,
    /// It never will be: the same was asked again before it was begun, or it broke down.
    Never,
}

impl<T> Asked<T> {
    /// What came of it by now.
    pub fn now(&self) -> Answer<T> {
        match self.0.try_recv() {
            Ok(came) => Answer::Came(came),
            Err(TryRecvError::Empty) => Answer::Waits,
            Err(TryRecvError::Disconnected) => Answer::Never,
        }
    }

    /// What came of it, waited for `at_most` so long.
    pub fn within(&self, at_most: Duration) -> Answer<T> {
        match self.0.recv_timeout(at_most) {
            Ok(came) => Answer::Came(came),
            Err(RecvTimeoutError::Timeout) => Answer::Waits,
            Err(RecvTimeoutError::Disconnected) => Answer::Never,
        }
    }
}

fn held(waiting: &Mutex<Waiting>) -> MutexGuard<'_, Waiting> {
    waiting.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shelf {
    /// `library`, written to at once by whoever asks, until it is told otherwise ([`Shelf::goes_away`]).
    #[must_use]
    pub fn new(library: Database) -> Self {
        Shelf { here: OnceCell::from(library), away: None, wakes: None }
    }

    /// From here on what is asked is done on a thread of its own, and `wakes` is called as each is done.
    pub fn goes_away(&mut self, wakes: impl Fn() + Send + Sync + 'static) {
        self.wakes = Some(Arc::new(wakes));
    }

    /// Whether what is asked is done away from whoever asks.
    pub fn waits_for_nobody(&self) -> bool {
        self.wakes.is_some()
    }

    /// Another connection in the place of this one, which went with its drive.
    pub fn replace(&mut self, library: Database) {
        self.settle();
        self.here = OnceCell::from(library);
        self.away = None;
    }

    /// Whether nothing is being written, so that reading it waits for nobody.
    pub fn idle(&self) -> bool {
        self.here.get().is_some() || self.away.as_ref().is_some_and(|away| held(&away.waiting).over)
    }

    /// Everything that was asked is done, however long that takes.
    pub fn settle(&self) {
        let _: &Database = self;
    }

    /// The same, waited for no longer than `at_most`. Whether it is.
    pub fn settled_within(&self, at_most: Duration) -> bool {
        let (Some(away), None) = (&self.away, self.here.get()) else { return true };
        match away.back.recv_timeout(at_most) {
            Ok(library) => self.here.set(library).is_ok(),
            Err(_) => false,
        }
    }

    /// For an app that closes: another program that holds the file is waited for once more, as long as ever, and hardly at all by what
    /// is asked after that or waits already, or each write would wait for it anew.
    pub fn waits_once(&mut self) {
        self.asks(None, Turn::First, |library| {
            let code = library.execute_batch("BEGIN IMMEDIATE; ROLLBACK").err().and_then(|why| why.sqlite_error_code());
            if matches!(code, Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)) {
                let _ = library.busy_timeout(HARDLY);
            } else if waited(library) == HARDLY {
                let _ = library.busy_timeout(WAITED);
            }
        });
    }

    /// Everything that was asked is done, but for what can wait ([`Shelf::ask_last`]), however long that takes.
    pub fn settle_first(&mut self) {
        let _ = self.ask_each(|_| ()).within(Duration::MAX);
    }

    /// `does` done with the library after all that was asked before it, and what comes of it told. The same `what` asked again
    /// before it was begun takes the place of the first, which is then never done: of two saves the last holds all of both.
    pub fn ask<T: Send + 'static>(
        &mut self,
        what: &'static str,
        does: impl FnOnce(&Database) -> T + Send + 'static,
    ) -> Asked<T> {
        self.asks(Some(what), Turn::Next, does)
    }

    /// The same for what is asked each time anew: none takes the place of another.
    pub fn ask_each<T: Send + 'static>(&mut self, does: impl FnOnce(&Database) -> T + Send + 'static) -> Asked<T> {
        self.asks(None, Turn::Next, does)
    }

    /// The same for what can wait: it is done after all else, what is asked later too.
    pub fn ask_last<T: Send + 'static>(&mut self, does: impl FnOnce(&Database) -> T + Send + 'static) -> Asked<T> {
        self.asks(None, Turn::Last, does)
    }

    fn asks<T: Send + 'static>(
        &mut self,
        what: Option<&'static str>,
        turn: Turn,
        does: impl FnOnce(&Database) -> T + Send + 'static,
    ) -> Asked<T> {
        let (tell, told) = channel();
        let Some(wakes) = self.wakes.clone() else {
            let _ = tell.send(does(self));
            return Asked(told);
        };
        let job: Job = Box::new(move |library| {
            let _ = tell.send(does(library));
        });
        if let Some(away) = &self.away {
            let mut waiting = held(&away.waiting);
            if !waiting.over {
                waiting.jobs.retain(|(other, _)| other.is_none() || *other != what);
                match turn {
                    Turn::First => waiting.jobs.insert(0, (what, job)),
                    Turn::Next => waiting.jobs.push((what, job)),
                    Turn::Last => waiting.after.push(job),
                }
                return Asked(told);
            }
        }
        // It took its leave, and the connection is here or on its way.
        self.settle();
        self.away = None;
        let Some(library) = self.here.take() else { return Asked(told) };
        let (hands, takes) = channel::<Database>();
        let (gives, back) = channel();
        let waiting = Arc::new(Mutex::new(Waiting::default()));
        let theirs = Arc::clone(&waiting);
        let began = thread::Builder::new().name(THREAD.to_string()).spawn(move || {
            if let Ok(library) = takes.recv() {
                works(library, &theirs, &gives, &*wakes);
            }
        });
        if began.is_ok() {
            held(&waiting).jobs.push((what, job));
            let _ = hands.send(library);
            self.away = Some(Away { waiting, back });
        } else {
            // No thread to be had: here then, as it always was.
            job(&library);
            let _ = self.here.set(library);
        }
        Asked(told)
    }
}

/// The thread: one thing after another, and the connection given back once nothing waits.
fn works(library: Database, waiting: &Mutex<Waiting>, gives: &Sender<Database>, wakes: &(dyn Fn() + Send + Sync)) {
    loop {
        let next = {
            let mut waiting = held(waiting);
            if !waiting.jobs.is_empty() {
                waiting.jobs.remove(0).1
            } else if !waiting.after.is_empty() {
                waiting.after.remove(0)
            } else {
                waiting.over = true;
                // Within the lock: whoever finds it over finds the connection on its way.
                let _ = gives.send(library);
                break;
            }
        };
        // One that breaks down is told by its silence ([`Answer::Never`]), and the rest are still done.
        let _ = catch_unwind(AssertUnwindSafe(|| next(&library)));
        // One it left half done is taken back, or it would hold the file for good.
        if !library.is_autocommit() {
            let _ = library.execute_batch("ROLLBACK");
        }
        wakes();
    }
    wakes();
}

/// The library to read, once everything asked before is done.
impl Deref for Shelf {
    type Target = Database;

    fn deref(&self) -> &Database {
        self.here.get_or_init(|| {
            let back = self.away.as_ref().and_then(|away| away.back.recv().ok());
            // The thread gives it back whatever happens on it, so there is always one: without it nothing could be kept.
            back.unwrap_or_else(|| std::process::abort())
        })
    }
}

impl DerefMut for Shelf {
    fn deref_mut(&mut self) -> &mut Database {
        self.settle();
        self.here.get_mut().unwrap_or_else(|| std::process::abort())
    }
}

/// The library is given back before the app is gone, so nothing that was asked is lost with it.
impl Drop for Shelf {
    fn drop(&mut self) {
        let end = Instant::now() + LEAVES;
        while !self.settled_within(end.saturating_duration_since(Instant::now())) {
            if Instant::now() >= end {
                return;
            }
        }
    }
}

/// How long what is still being written is waited for as the library is let go of, where nobody waited for it before.
const LEAVES: Duration = Duration::from_secs(5);
