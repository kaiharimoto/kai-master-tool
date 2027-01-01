//! The Duel Companion's match kept on this device (`CompanionFile` and `CompanionStore` in Kotlin's
//! `CompanionSession.kt`), in the preview's own folder as `companion/match.json`, the name and the shape the Kotlin app
//! keeps it in; and what the companion asks of the preview's library.
//!
//! - **One writer.** Every change hands the whole match to a thread of its own, which writes the newest and sleeps
//!   between, however fast a finger or a keyboard is and whatever page is on show. A write that fails is said over the
//!   board, and the next change tries again.
//! - **A match a newer app wrote is left as it is.** One that does not read is kept, and the match is tracked in memory
//!   alone and says so.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use neue_core::companion::session::{CompanionSession, RoundInstant};
use neue_core::model::deck::DeckEntry;
use neue_pages::companion::Decks;
use neue_profile::{DataRoot, Refusal};

/// The folder the match is in, and its file (`companion/match.json`).
pub const FOLDER: &str = "companion";
/// The match.
pub const FILE: &str = "companion/match.json";

/// Said over a match that could not be read, which stays as it is.
pub const UNREAD: &str = "The saved match could not be opened. Changes will only last while the app is open.";
/// Said over a match that could not be written.
pub const UNSAVED: &str = "Could not save this match. Check device storage. The next change will retry.";

/// `CompanionFile.read`: the match kept in `root`, a match just begun where there is none, or why it does not read.
///
/// # Errors
///
/// The file is there and is not a match this build reads.
pub fn read(root: &DataRoot) -> Result<CompanionSession, String> {
    match root.read(FILE) {
        Ok(bytes) => {
            let text = String::from_utf8(bytes).map_err(|why| why.to_string())?;
            CompanionSession::read(&text).map_err(|why| why.to_string())
        }
        // No file is a match not begun; anything else that stops it being read is not.
        Err(_) if !present(root) => Ok(CompanionSession::default()),
        Err(why) => Err(why.to_string()),
    }
}

fn present(root: &DataRoot) -> bool {
    root.files(FOLDER).is_ok_and(|files| files.iter().any(|name| FILE.ends_with(name.as_str())))
}

/// `CompanionFile.write`: the match put whole in its place.
///
/// # Errors
///
/// The folder or the file could not be written.
pub fn write(root: &DataRoot, session: &CompanionSession) -> Result<(), String> {
    let text = session.write().map_err(|why| why.to_string())?;
    let keep = || -> Result<(), Refusal> {
        root.create_dir(FOLDER)?;
        root.write(FILE, text.as_bytes())
    };
    keep().map_err(|why| why.to_string())
}

/// What the writer is to write next, how its last write went, and whether it is to end.
#[derive(Default)]
struct Desk {
    pending: Option<CompanionSession>,
    writing: bool,
    said: Option<bool>,
    ended: bool,
}

struct Shared {
    desk: Mutex<Desk>,
    ready: Condvar,
}

fn lock(shared: &Shared) -> MutexGuard<'_, Desk> {
    shared.desk.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `CompanionStore`: the match, read once a process and written as it changes.
pub struct Matches {
    /// The match as it stands: what the companion opens on.
    pub session: CompanionSession,
    /// The match put away for it, for as long as the app runs: what Undo brings back.
    pub before: Option<CompanionSession>,
    /// The round was logged on Prep while its clock still had time left.
    pub logged: bool,
    /// What is said over it.
    pub problem: Option<String>,
    shared: Option<Arc<Shared>>,
    writer: Option<JoinHandle<()>>,
}

impl Matches {
    /// The match kept in `root`, and its writer, which calls `wake` from its thread once each write is done. A match that
    /// does not read is never written over.
    pub fn open(root: &Arc<DataRoot>, wake: impl Fn() + Send + 'static) -> Self {
        let Ok(session) = read(root) else { return Matches::in_memory(UNREAD) };
        let shared = Arc::new(Shared { desk: Mutex::new(Desk::default()), ready: Condvar::new() });
        let (writer, root) = (Arc::clone(&shared), Arc::clone(root));
        let spawned = thread::Builder::new().name("companion".to_string()).spawn(move || work(&writer, &root, &wake));
        match spawned {
            Ok(writer) => Matches {
                session,
                before: None,
                logged: false,
                problem: None,
                shared: Some(shared),
                writer: Some(writer),
            },
            Err(_) => Matches {
                session,
                before: None,
                logged: false,
                problem: Some(UNSAVED.to_string()),
                shared: None,
                writer: None,
            },
        }
    }

    /// A match that lasts while the app does, saying why.
    pub fn in_memory(problem: &str) -> Self {
        Matches {
            session: CompanionSession::default(),
            before: None,
            logged: false,
            problem: Some(problem.to_string()),
            shared: None,
            writer: None,
        }
    }

    /// The round was logged at `now`. A match whose time is up was of that round, and is put away. Any other may be the next round's already,
    /// whether its clock runs, was stopped or was never begun, since a round is written down late as well: it stays, and the next match is
    /// offered on it.
    pub fn round_logged(&mut self, now: RoundInstant) {
        let begun = !self.session.timer.fresh() || !self.session.history.is_empty();
        if self.session.timer.seconds_at(now) < 0 {
            self.before = Some(self.session.clone());
            self.keep(&self.session.new_match());
        } else {
            self.logged = begun;
        }
    }

    /// The match is now `session`: kept, and handed to the writer in place of one it has not written.
    pub fn keep(&mut self, session: &CompanionSession) {
        self.session = session.clone();
        if let Some(shared) = &self.shared {
            lock(shared).pending = Some(session.clone());
            shared.ready.notify_all();
        }
    }

    /// How the last write went, when one ended since this was last asked: whether what is said over the match changed.
    pub fn written(&mut self) -> bool {
        let Some(saved) = self.shared.as_ref().and_then(|shared| lock(shared).said.take()) else { return false };
        let problem = (!saved).then(|| UNSAVED.to_string());
        let changed = problem != self.problem;
        self.problem = problem;
        changed
    }

    /// Waits until the writer has written everything it was handed.
    pub fn settled(&self) {
        if let Some(shared) = &self.shared {
            let mut desk = lock(shared);
            while desk.pending.is_some() || desk.writing {
                desk = shared.ready.wait(desk).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }
}

/// The match let go of once it is written: the writer ends with what it was last handed on the disk.
impl Drop for Matches {
    fn drop(&mut self) {
        if let Some(shared) = &self.shared {
            lock(shared).ended = true;
            shared.ready.notify_all();
        }
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

/// The writer's life: the newest match, written, told, for as long as the match is held; what was handed over last is
/// written before it ends.
fn work(shared: &Shared, root: &DataRoot, wake: &dyn Fn()) {
    loop {
        let session = {
            let mut desk = lock(shared);
            loop {
                if let Some(session) = desk.pending.take() {
                    desk.writing = true;
                    break session;
                }
                if desk.ended {
                    return;
                }
                desk = shared.ready.wait(desk).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let saved = write(root, &session).is_ok();
        let mut desk = lock(shared);
        desk.writing = false;
        desk.said = Some(saved);
        drop(desk);
        shared.ready.notify_all();
        wake();
    }
}

/// The saved decks the chooser offers (`CompanionDeck`'s `produceState`): every one no web holds, the last saved first; or
/// that they could not be read. A window with no library of its own has none.
pub fn decks(connection: Option<&neue_store::Database>) -> Decks {
    let Some(connection) = connection else { return Decks::Open(Vec::new()) };
    let (Ok(stored), Ok(webs)) = (neue_store::decks::all(connection), neue_store::prefs::webs(connection)) else {
        return Decks::Failed;
    };
    let hidden: Vec<&str> =
        webs.value.webs.iter().flat_map(|web| web.entries.iter().map(|entry| entry.deck_id.as_str())).collect();
    let mut entries: Vec<DeckEntry> =
        stored.into_iter().map(|deck| deck.entry).filter(|entry| !hidden.contains(&entry.id.as_str())).collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.updated_at));
    Decks::Open(entries)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use neue_core::companion::session::{LifeChange, Player, RoundInstant};
    use neue_core::model::card::CardId;
    use neue_core::model::deck::Deck;

    use super::*;

    fn root() -> (tempfile::TempDir, Arc<DataRoot>) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        (dir, Arc::new(root))
    }

    /// `localSessionRestoresATimerAndKeepsUnknownVersionsIntact`, through the preview's folder.
    #[test]
    fn a_match_is_kept_between_openings_and_a_newer_one_is_left_as_it_is() {
        let (_dir, root) = root();
        assert_eq!(read(&root).expect("nothing yet"), CompanionSession::default());
        let (told, writes) = mpsc::channel();
        let mut matches = Matches::open(&root, move || {
            let _ = told.send(());
        });
        assert_eq!((matches.session.clone(), &matches.problem), (CompanionSession::default(), &None));
        let now = RoundInstant { elapsed: 5, wall: 6 };
        let session = matches.session.change(Player::Me, LifeChange::Subtract, 1000, now);
        matches.keep(&session);
        writes.recv().expect("told when it is written");
        assert!(!matches.written(), "saved, and nothing was wrong before");
        // Many at once: the newest is what is kept, whole.
        for i in 0..50 {
            matches.keep(&CompanionSession { notes: format!("note {i}"), ..session.clone() });
        }
        matches.settled();
        drop(matches);
        let again = Matches::open(&root, || {});
        assert_eq!((again.session.notes.as_str(), again.session.totals().you), ("note 49", 7000));
        drop(again);

        let newer = "{\"version\":2}";
        root.write(FILE, newer.as_bytes()).expect("a newer app's match");
        assert!(read(&root).is_err());
        let mut matches = Matches::open(&root, || {});
        assert_eq!((matches.session.clone(), matches.problem.as_deref()), (CompanionSession::default(), Some(UNREAD)));
        matches.keep(&session);
        matches.settled();
        assert_eq!(root.read(FILE).expect("still there"), newer.as_bytes(), "never written over");
        assert_eq!(matches.session, session, "tracked in memory");
    }

    /// Another program holds the file for a moment as the app opens, or the system says nothing of it: no match is begun over it.
    #[test]
    fn a_match_that_cannot_be_read_now_is_not_taken_for_none_and_written_over() {
        let (_dir, root) = root();
        let kept = CompanionSession { notes: "the final".into(), ..CompanionSession::default() };
        write(&root, &kept).expect("kept");
        for hidden in [false, true] {
            root.refuse(FILE, 1);
            root.refuse_place(FILE, hidden);
            let mut matches = Matches::open(&root, || {});
            root.refuse_place(FILE, false);
            root.refuse(FILE, 0);
            assert_eq!(matches.problem.as_deref(), Some(UNREAD), "hidden {hidden}");
            matches.keep(&CompanionSession { notes: "another".into(), ..CompanionSession::default() });
            matches.settled();
            drop(matches);
            assert_eq!(read(&root).expect("still there"), kept, "hidden {hidden}");
        }
    }

    /// Whoever waits for it finds the last match on the disk, one being written as they ask with it.
    #[test]
    fn what_was_handed_over_is_on_the_disk_once_it_is_settled() {
        let (_dir, root) = root();
        let mut matches = Matches::open(&root, || {});
        for i in 0..100 {
            let notes = format!("note {i}");
            matches.keep(&CompanionSession { notes: notes.clone(), ..CompanionSession::default() });
            // Half the time the writer has begun by now.
            if i % 2 == 0 {
                thread::yield_now();
            }
            matches.settled();
            assert_eq!(read(&root).expect("kept").notes, notes);
        }
    }

    #[test]
    fn a_match_that_cannot_be_written_says_so_until_one_is() {
        let (_dir, root) = root();
        let (told, writes) = mpsc::channel();
        let mut matches = Matches::open(&root, move || {
            let _ = told.send(());
        });
        // A folder where the match should be: the write fails, and the next one after it is gone succeeds.
        root.create_dir(FILE).expect("a folder in the way");
        matches.keep(&CompanionSession { notes: "one".into(), ..CompanionSession::default() });
        writes.recv().expect("told");
        assert!(matches.written());
        assert_eq!(matches.problem.as_deref(), Some(UNSAVED));
        std::fs::remove_dir(root.file_path(FILE).expect("its path")).expect("out of the way");
        matches.keep(&CompanionSession { notes: "two".into(), ..CompanionSession::default() });
        writes.recv().expect("told");
        assert!(matches.written());
        assert_eq!(matches.problem, None);
        assert_eq!(read(&root).expect("kept").notes, "two");
    }

    #[test]
    fn the_chooser_is_offered_every_deck_no_web_holds_the_last_saved_first() {
        let (_dir, root) = root();
        let store = neue_store::open(&root).expect("the database");
        let deck = Deck { main: vec![CardId(1)], ..Deck::default() };
        for (id, at) in [("old", 1), ("webbed", 9), ("new", 5)] {
            neue_store::decks::save(&store, id, id, &deck, None, "", at).expect("saved");
        }
        let webs = "{\"webs\":[{\"id\":\"w\",\"name\":\"W\",\"entries\":[{\"deckId\":\"webbed\"}]}]}";
        neue_store::prefs::upsert(&store, "neue.webs", webs).expect("a web");
        let Decks::Open(entries) = decks(Some(&store)) else { panic!("they read") };
        assert_eq!(entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["new", "old"]);
        assert_eq!(decks(None), Decks::Open(Vec::new()));
    }
}
