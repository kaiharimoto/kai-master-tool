//! The duel in play, and each room's of the Lounge, written away from the window (`Duels.save`, B203): from a copy, on a thread of
//! its own that writes one at a time. While one is being written only the newest of those that come is waited for, so an older one never lands over it and the
//! last is always written.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::duel::log::{DuelCodec, DuelEntry, DuelGame, DuelHeader, DuelRecord};
use neue_core::kotlinx;

use super::store::{CURRENT, Store};
use crate::shell::Waker;

/// How long the app waits for the last of it as it closes (`NeueEffects.flushNow`).
pub const LONGEST: Duration = Duration::from_secs(5);

/// How long what may be told only of a duel that is kept waits for it.
pub const A_MOMENT: Duration = Duration::from_secs(1);

/// What a duel is written from, copied from the table. A fork's header holds the table it began on, which is the window's own to
/// read, so the header crosses as its text.
pub(crate) struct Copied {
    header: Result<String, String>,
    entries: Vec<DuelEntry>,
    cursor: usize,
    parent: Option<(String, i32)>,
}

pub(crate) const UNWRITTEN: &str = "its log does not write";

impl Copied {
    /// `game` as it is now; `parent` is the replay it was played on from, and from where.
    pub(crate) fn of(game: &DuelGame, parent: Option<&(String, i32)>) -> Self {
        Copied {
            header: kotlinx::encode(&game.header, &DuelCodec::JSON).map_err(|_| UNWRITTEN.to_string()),
            entries: game.entries.clone(),
            cursor: game.cursor,
            parent: parent.cloned(),
        }
    }

    /// The duel as a replay has it.
    pub(crate) fn record(self) -> Result<DuelRecord, String> {
        let header: DuelHeader = kotlinx::decode(&self.header?, &DuelCodec::JSON).map_err(|_| UNWRITTEN)?;
        let (parent, parent_at) = self.parent.unzip();
        let cursor = i32::try_from(self.cursor).map_err(|_| UNWRITTEN)?;
        Ok(DuelRecord { header, entries: self.entries, cursor, parent, parent_at, ..DuelRecord::default() })
    }
}

/// A file's text made and written: why it was not.
pub(crate) type Writes = Box<dyn FnOnce() -> Result<(), String> + Send>;

/// What is said of a duel that is not kept, before why.
pub(super) const NOT_KEPT: &str = "The duel could not be kept: ";

/// What the window and the thread share.
#[derive(Default)]
struct Desk {
    /// The newest one not begun.
    next: Option<Writes>,
    /// Whether a thread is at it: it takes what is next until there is nothing.
    busy: bool,
    /// Why the last one written was not kept.
    failed: Option<String>,
    /// That was said. The ones refused after it are not, until one is kept.
    told: bool,
}

/// The duel's saves.
#[derive(Default)]
pub struct Saves {
    shared: Arc<(Mutex<Desk>, Condvar)>,
    /// Woken where one is refused; none where the window writes it itself, as in a scene.
    away: Option<Waker>,
}

fn held(desk: &Mutex<Desk>) -> MutexGuard<'_, Desk> {
    desk.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wrote(desk: &mut Desk, done: Result<(), String>) {
    desk.failed = done.err();
    desk.told &= desk.failed.is_some();
}

/// A thread that ends in the middle of one is at it no more, or the next would wait for it. One that found nothing more to write is
/// `over`, and whoever is at it by the time it is gone is another.
struct AtIt<'a> {
    shared: &'a (Mutex<Desk>, Condvar),
    waker: &'a Waker,
    over: bool,
}

impl Drop for AtIt<'_> {
    fn drop(&mut self) {
        if !self.over {
            let mut desk = held(&self.shared.0);
            desk.busy = false;
            desk.failed = Some("the writing of it stopped".into());
            self.waker.wake();
        }
        self.shared.1.notify_all();
    }
}

fn runs(shared: &(Mutex<Desk>, Condvar), waker: &Waker) {
    let mut at_it = AtIt { shared, waker, over: false };
    loop {
        let next = {
            let mut desk = held(&shared.0);
            let next = desk.next.take();
            desk.busy = next.is_some();
            next
        };
        let Some(writes) = next else {
            at_it.over = true;
            break;
        };
        let done = writes();
        let refused = done.is_err();
        wrote(&mut held(&shared.0), done);
        if refused {
            waker.wake();
        }
    }
    drop(at_it);
}

impl Saves {
    /// Written on a thread that wakes the window with what it is refused, or by the window itself.
    pub fn new(away: Option<Waker>) -> Self {
        Saves { shared: Arc::default(), away }
    }

    /// `game` is the duel in play now, to be kept in `store`; `parent` is the replay it was played on from, and from where.
    pub fn keep(&self, store: &Store, game: &DuelGame, parent: Option<&(String, i32)>) {
        let (store, copied) = (store.clone(), Copied::of(game, parent));
        self.writes(Box::new(move || {
            let text = DuelCodec::encode(&copied.record()?).map_err(|_| UNWRITTEN)?;
            store.write(CURRENT, &text)
        }));
    }

    /// `writes` done, away from the window; it stands in for whatever was asked for before it and is not begun.
    pub(crate) fn writes(&self, writes: Writes) {
        let Some(waker) = &self.away else {
            let done = writes();
            return wrote(&mut held(&self.shared.0), done);
        };
        {
            let mut desk = held(&self.shared.0);
            desk.next = Some(writes);
            if desk.busy {
                return;
            }
            desk.busy = true;
        }
        let (its, theirs) = (Arc::clone(&self.shared), waker.clone());
        if thread::Builder::new().name("the duel's save".into()).spawn(move || runs(&its, &theirs)).is_err() {
            // No thread to be had: the window waits for it.
            runs(&self.shared, waker);
        }
    }

    /// Why the duel is not kept, once: not again for each move while that lasts.
    pub fn refused(&self) -> Option<String> {
        let mut desk = held(&self.shared.0);
        if desk.told {
            return None;
        }
        let why = desk.failed.clone()?;
        desk.told = true;
        Some(why)
    }

    /// Whether the last one written is not kept: it is still owed.
    pub fn owed(&self) -> bool {
        held(&self.shared.0).failed.is_some()
    }

    /// What was refused is owed no more: it is kept elsewhere.
    pub(super) fn owes_nothing(&self) {
        held(&self.shared.0).failed = None;
    }

    /// Everything asked for is written, waited for as long as `longest`. Whether it is.
    pub fn settle(&self, longest: Duration) -> bool {
        // The browser's page has no thread, and no clock to wait by.
        if self.away.is_none() {
            return true;
        }
        let desk = held(&self.shared.0);
        let waited = self.shared.1.wait_timeout_while(desk, longest, |desk| desk.busy);
        !waited.unwrap_or_else(PoisonError::into_inner).0.busy
    }

    /// What has not been begun is let go of, and what has is waited for. Whether anything was let go of.
    pub fn hold(&self) -> bool {
        let let_go = held(&self.shared.0).next.take().is_some();
        self.settle(LONGEST);
        let_go
    }
}

/// Whatever was asked for is in its file before the table it was of is gone.
impl Drop for Saves {
    fn drop(&mut self) {
        self.settle(LONGEST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_profile::DataRoot;

    /// A move made just as the one before it is written: its own thread is at it then, and the one that has ended says nothing of it.
    #[test]
    fn a_move_kept_as_the_last_one_ends_is_not_taken_for_one_that_stopped() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let (store, saves) = (Store::new(Some(root)), Saves::new(Some(Waker::default())));
        let game = DuelGame::start(&DuelHeader::default(), 0).expect("a duel");
        for n in 0..3_000 {
            saves.keep(&store, &game, None);
            while held(&saves.shared.0).busy {
                std::hint::spin_loop();
            }
            assert_eq!(saves.refused(), None, "after {n}");
        }
    }
}
