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

use crate::Database;

/// Something to do with the library.
type Job = Box<dyn FnOnce(&Database) + Send>;

/// Whoever is told that something was done.
type Wakes = Arc<dyn Fn() + Send + Sync>;

/// What waits for the thread, in order, each with what it is called; and whether the thread took its leave.
#[derive(Default)]
struct Waiting {
    jobs: Vec<(Option<&'static str>, Job)>,
    over: bool,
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

    /// `does` done with the library after all that was asked before it, and what comes of it told. The same `what` asked again
    /// before it was begun takes the place of the first, which is then never done: of two saves the last holds all of both.
    pub fn ask<T: Send + 'static>(
        &mut self,
        what: &'static str,
        does: impl FnOnce(&Database) -> T + Send + 'static,
    ) -> Asked<T> {
        self.asks(Some(what), does)
    }

    /// The same for what is asked each time anew: none takes the place of another.
    pub fn ask_each<T: Send + 'static>(&mut self, does: impl FnOnce(&Database) -> T + Send + 'static) -> Asked<T> {
        self.asks(None, does)
    }

    fn asks<T: Send + 'static>(
        &mut self,
        what: Option<&'static str>,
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
                waiting.jobs.push((what, job));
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
        let began = thread::Builder::new().name("the library".to_string()).spawn(move || {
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
            if waiting.jobs.is_empty() {
                waiting.over = true;
                // Within the lock: whoever finds it over finds the connection on its way.
                let _ = gives.send(library);
                break;
            }
            waiting.jobs.remove(0).1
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn shelf() -> (Shelf, Arc<AtomicUsize>) {
        let library = Database::open_in_memory().expect("one");
        library.execute_batch("CREATE TABLE said (word TEXT)").expect("made");
        let (woken, wakes) = (Arc::new(AtomicUsize::new(0)), Shelf::new(library));
        let (mut shelf, count) = (wakes, Arc::clone(&woken));
        shelf.goes_away(move || {
            count.fetch_add(1, Ordering::SeqCst);
        });
        (shelf, woken)
    }

    fn says(shelf: &mut Shelf, what: &'static str, word: &'static str) -> Asked<usize> {
        shelf.ask(what, move |library| library.execute("INSERT INTO said VALUES (?1)", [word]).expect("written"))
    }

    /// The thread kept at something until it is let go: a disk that waits.
    fn asleep(shelf: &mut Shelf) -> Sender<()> {
        let (wake, sleeps) = channel::<()>();
        let (tell, began) = channel();
        shelf.ask("asleep", move |_| {
            let _ = tell.send(());
            let _ = sleeps.recv();
        });
        began.recv_timeout(Duration::from_secs(20)).expect("it sleeps");
        wake
    }

    fn said(shelf: &Shelf) -> Vec<String> {
        let mut all = shelf.prepare("SELECT word FROM said ORDER BY rowid").expect("asked");
        let rows = all.query_map([], |row| row.get(0)).expect("read");
        rows.collect::<Result<_, _>>().expect("words")
    }

    #[test]
    fn whoever_reads_it_finds_all_that_was_asked_before_in_order() {
        let (mut shelf, woken) = shelf();
        let wake = asleep(&mut shelf);
        let one = says(&mut shelf, "one", "one");
        says(&mut shelf, "two", "two");
        assert!(!shelf.idle() && !shelf.settled_within(Duration::from_millis(20)));
        assert_eq!(
            (one.now(), woken.load(Ordering::SeqCst)),
            (Answer::Waits, 0),
            "nothing is said to be done before it is"
        );
        wake.send(()).expect("it wakes");
        assert_eq!(said(&shelf), ["one", "two"]);
        assert_eq!(one.now(), Answer::Came(1));
        assert!(shelf.idle());
        // And again: the connection went and came back.
        says(&mut shelf, "three", "three");
        assert_eq!(said(&shelf), ["one", "two", "three"]);
        assert!(woken.load(Ordering::SeqCst) >= 4, "told of each");
    }

    #[test]
    fn the_same_asked_twice_is_done_once_and_the_last() {
        let (mut shelf, _) = shelf();
        let wake = asleep(&mut shelf);
        let first = says(&mut shelf, "deck", "first");
        says(&mut shelf, "settings", "settings");
        let last = says(&mut shelf, "deck", "last");
        assert_eq!(first.now(), Answer::Never);
        wake.send(()).expect("it wakes");
        assert_eq!(last.within(Duration::from_secs(20)), Answer::Came(1));
        assert_eq!(said(&shelf), ["settings", "last"]);
    }

    #[test]
    fn what_is_asked_each_time_anew_is_done_each_time() {
        let (mut shelf, _) = shelf();
        let wake = asleep(&mut shelf);
        for word in ["one", "two"] {
            shelf.ask_each(move |library| library.execute("INSERT INTO said VALUES (?1)", [word]).expect("written"));
        }
        wake.send(()).expect("it wakes");
        assert_eq!(said(&shelf), ["one", "two"]);
    }

    /// It is said by its silence, its transaction is taken back, and what waits behind it is done.
    #[test]
    fn one_that_breaks_down_takes_nothing_with_it() {
        let (mut shelf, _) = shelf();
        let broke: Asked<()> = shelf.ask("breaks", |library| {
            library.execute_batch("BEGIN IMMEDIATE; INSERT INTO said VALUES ('half')").expect("begun");
            panic!("made up");
        });
        says(&mut shelf, "after", "after");
        assert_eq!(said(&shelf), ["after"]);
        assert_eq!(broke.now(), Answer::Never);
    }

    #[test]
    fn until_it_is_told_to_go_away_all_is_done_at_once() {
        let library = Database::open_in_memory().expect("one");
        library.execute_batch("CREATE TABLE said (word TEXT)").expect("made");
        let mut shelf = Shelf::new(library);
        assert_eq!(says(&mut shelf, "one", "one").now(), Answer::Came(1));
        assert!(shelf.idle());
    }

    /// Asked over and over, as its thread takes its leave: none is lost between.
    #[test]
    fn none_is_lost_as_the_thread_takes_its_leave() {
        let (mut shelf, _) = shelf();
        let names: [&'static str; 4] = ["a", "b", "c", "d"];
        for turn in 0..2_000 {
            says(&mut shelf, names[turn % 4], "x");
            if turn % 7 == 0 {
                shelf.settle();
            }
            // Each is waited for before it is asked again, so none takes another's place.
            if turn % 4 == 3 {
                shelf.settle();
            }
        }
        assert_eq!(said(&shelf).len(), 2_000);
    }
}
