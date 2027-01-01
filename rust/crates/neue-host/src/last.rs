//! The app's last moments (B1181, B576): what it still has to write as it closes, how far it has come with that, and what it says of
//! it in the log's last line. A folder that is dead, a share that went or a drive that fell asleep for good, answers neither yes nor
//! no: whoever writes there waits for ever, and the window with them. So another thread looks on, and ends the process where one
//! step stands for longer than it may.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::crash::crash_entry::crash_journal::LastRun;

/// How long one step of the close may take. Longer than the five seconds Kotlin gives its library (`CLOSING_MS`): a drive that was
/// asleep needs up to ten to turn again, and the deck is worth them.
pub const LIMIT: Duration = Duration::from_secs(15);
/// The same of a take that is being put together, which may be an hour of sound and pictures.
pub const TAKES: Duration = Duration::from_secs(45);
/// How often it is looked at. What is counted is looks, so that a computer put to sleep meanwhile has used up nothing.
const LOOKS: Duration = Duration::from_millis(100);
/// How long the last line may take, and the deck's copy before it: they go to the same folder.
const SAYS: Duration = Duration::from_secs(3);

/// The deck, by the name the last line gives it.
pub const DECK: &str = "the deck";
/// Its copy, where Auto save is off and nobody saved it.
pub const COPY: &str = "the copy of a deck nobody saved";
/// A copy of a deck the person asked for.
pub const DUPLICATE: &str = "a duplicate deck";
/// The settings, and what Prep and a web were typed.
pub const SETTINGS: &str = "the settings";
/// The rest, by the names Kotlin's last line gives them.
pub const DUEL: &str = "the duel";
/// What a world's editor, its desktop and its apps hold.
pub const WORLD: &str = "the World's editor";
/// A presentation's last edits.
pub const SLIDES: &str = "the slides";
/// A seminar being recorded.
pub const SEMINAR: &str = "the seminar";
/// What was half written to Ai.
pub const UNSENT: &str = "the words typed to Ai";
/// What was half written in a dialog, or in a guide.
pub const DRAFTS: &str = "what was being written";

/// Said on the window while it stands and waits for the drive.
pub const SLOW: &str = "Keeping your work: the drive is slow.";
/// How long the drive is waited for before that is said.
pub const SOON: Duration = Duration::from_secs(1);
/// Said at the next start, where not all could be kept in time.
pub const UNKEPT: &str = "The last time Neue closed, its drive did not answer in time, and not everything was kept. Look at what you changed last.";

/// The file in the system's own temporary folder which says that the run begun at `session` was closed, for one whose data folder
/// takes no last line.
fn word_of(folder: &Path, session: &str) -> PathBuf {
    let digits: String = session.chars().filter(char::is_ascii_digit).collect();
    folder.join(format!("neue-closed-{digits}"))
}

/// The run begun at `session` is closing and will not be waited for: said in `folder`, which is not the data folder. Only as a new
/// file: whatever lies there under the name, a link of somebody else's too, is left alone.
pub fn leaves_word(folder: &Path, session: &str) {
    let _ = std::fs::OpenOptions::new().write(true).create_new(true).open(word_of(folder, session));
}

/// Whether the run begun at `session` said so. It is asked once.
pub fn left_word(folder: &Path, session: &str) -> bool {
    std::fs::remove_file(word_of(folder, session)).is_ok()
}

/// Whether `last` was closed with something not kept in time, as its last line has it.
pub fn was_cut_short(last: &LastRun) -> bool {
    last.closed && last.lines.last().is_some_and(|line| line.contains("not kept in time"))
}

/// How far the close has come, told by the window's thread and looked at by another.
#[derive(Clone, Default)]
pub struct Last(Arc<Mutex<Told>>);

#[derive(Default)]
struct Told {
    /// Which step it is, and how many were before it.
    at: &'static str,
    turn: usize,
    limit: Duration,
    /// Somebody looks on already.
    watched: bool,
    /// The deck lies beside the library.
    copied: bool,
    /// What is still to be written, and what the disk refused.
    owed: Vec<&'static str>,
    refused: Vec<&'static str>,
}

impl Last {
    fn told(&self) -> MutexGuard<'_, Told> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The next step is `what`, which may take [`LIMIT`].
    pub fn at(&self, what: &'static str) {
        self.at_for(what, LIMIT);
    }

    /// The next step is `what`, which may take `limit`.
    pub fn at_for(&self, what: &'static str, limit: Duration) {
        let mut told = self.told();
        (told.at, told.limit) = (what, limit);
        told.turn += 1;
    }

    /// `what` is to be written before the app is gone.
    pub fn owes(&self, what: &'static str) {
        let mut told = self.told();
        if !told.owed.contains(&what) {
            told.owed.push(what);
        }
    }

    /// `what` was seen to, and `refused` by the disk or not. One that was refused and is written after all is not refused.
    pub fn done(&self, what: &'static str, refused: bool) {
        let mut told = self.told();
        told.owed.retain(|of| *of != what);
        told.refused.retain(|of| *of != what);
        if refused {
            told.refused.push(what);
        }
    }

    /// The deck lies beside the library, or no longer does.
    pub fn copied(&self, yes: bool) {
        self.told().copied = yes;
    }

    /// Whether the deck is still nowhere but in memory, as far as the close has come.
    pub fn owes_a_deck(&self) -> bool {
        let told = self.told();
        // A window's thread that was stuck before the close never came to say what it owes.
        told.turn < 2 || (!told.copied && told.owed.iter().any(|what| [DECK, COPY].contains(what)))
    }

    /// What the disk refused, as far as the close has come.
    pub(crate) fn refused(&self) -> Vec<&'static str> {
        self.told().refused.clone()
    }

    /// What the log's last line says of it: nothing where all was kept.
    pub fn words(&self) -> String {
        let told = self.told();
        let mut said = String::new();
        for (how, what) in [("not kept", &told.refused), ("not kept in time", &told.owed)] {
            if !what.is_empty() {
                said.push_str(&format!(" \u{b7} {how}: {}", what.join(", ")));
            }
        }
        said
    }

    /// The same where a step stood too long, which is named.
    fn stood(&self) -> String {
        let (words, told) = (self.words(), self.told());
        format!("{words} \u{b7} ended while it waited for {}", told.at)
    }

    /// Looks on from now, on a thread of its own: where a step takes longer than it may, `says` is given the words for the last
    /// line and `ends` ends the process, whether they could be written or not. It goes on until the process is over.
    pub fn looks_on(&self, says: impl FnOnce(&str) + Send + 'static, ends: impl FnOnce() + Send + 'static) {
        // By the system's word and then by the window: once is enough.
        if std::mem::replace(&mut self.told().watched, true) {
            return;
        }
        self.at("the start of the close");
        let last = self.clone();
        // Where there is no thread to be had the close takes as long as it takes, as it did.
        let _ = thread::Builder::new().name("the close".into()).spawn(move || {
            let (mut turn, mut stood) = (0, Duration::ZERO);
            loop {
                thread::sleep(LOOKS);
                let told = last.told();
                if told.turn != turn {
                    (turn, stood) = (told.turn, Duration::ZERO);
                }
                stood += LOOKS;
                if stood > told.limit {
                    break;
                }
            }
            let words = last.stood();
            let written = thread::Builder::new().name("the last line".into()).spawn(move || says(&words));
            let mut left = SAYS;
            while written.as_ref().is_ok_and(|line| !line.is_finished()) && !left.is_zero() {
                thread::sleep(LOOKS);
                left = left.saturating_sub(LOOKS);
            }
            ends();
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{RecvTimeoutError, channel};

    use super::*;

    #[test]
    fn the_last_line_names_what_was_not_kept() {
        let last = Last::default();
        assert_eq!(last.words(), "");
        assert!(last.owes_a_deck(), "a window stuck before its close never says what it owes");
        last.at("the start of the close");
        assert!(last.owes_a_deck(), "nor does one stuck at its first step");
        last.at("the deck");
        assert!(!last.owes_a_deck());
        last.owes("the deck");
        assert!(last.owes_a_deck());
        last.copied(true);
        assert!(!last.owes_a_deck(), "it lies beside the library");
        last.copied(false);
        assert!(last.owes_a_deck(), "and no longer does");
        last.owes("the deck");
        assert_eq!(last.words(), " \u{b7} not kept in time: the deck");
        last.owes("the duel");
        last.at("the deck");
        last.done("the deck", true);
        assert_eq!(last.words(), " \u{b7} not kept: the deck \u{b7} not kept in time: the duel");
        // Written after all, with the second try.
        last.done("the deck", false);
        last.done("the duel", false);
        assert!(last.words().is_empty() && !last.owes_a_deck());
        last.at("the trainer");
        assert_eq!(last.stood(), " \u{b7} ended while it waited for the trainer");
    }

    #[test]
    fn a_run_whose_folder_was_dead_is_known_to_have_closed_once() {
        let dir = tempfile::tempdir().expect("a folder");
        let (folder, session) = (dir.path(), "2026-12-26 03:04:16");
        assert!(!left_word(folder, session));
        leaves_word(folder, session);
        leaves_word(folder, session);
        assert!(!left_word(folder, "2026-12-26 03:04:17"), "another run's");
        assert!(left_word(folder, session) && !left_word(folder, session));
    }

    #[test]
    fn what_the_last_line_said_of_time_is_told_at_the_next_start() {
        let of = |line: &str| LastRun { session: String::new(), closed: true, lines: vec![line.to_string()] };
        assert!(was_cut_short(&of("2026-12-26 03:04:16  closed \u{b7} not kept in time: the deck \u{b7} memory 1 MB")));
        assert!(!was_cut_short(&of("2026-12-26 03:04:16  closed \u{b7} not kept: the deck \u{b7} memory 1 MB")));
        let mut earlier = of("2026-12-26 03:04:10  a page \u{b7} not kept in time: nothing of the close");
        assert!(!was_cut_short(&LastRun { closed: false, ..earlier.clone() }), "it never closed");
        earlier.lines.push("2026-12-26 03:04:16  closed".to_string());
        assert!(!was_cut_short(&earlier), "its last line says");
    }

    /// The system's word and the window's both begin the watch, and the last line is on the disk before the process is ended.
    #[test]
    fn a_close_is_watched_once_and_its_last_line_is_waited_for() {
        let last = Last::default();
        let (tells, told) = channel();
        for who in ["first", "second"] {
            let (says, ends) = (tells.clone(), tells.clone());
            last.looks_on(
                move |line| {
                    thread::sleep(Duration::from_millis(400));
                    let _ = says.send(format!("{who}{line}"));
                },
                move || {
                    let _ = ends.send(format!("{who} ends"));
                },
            );
        }
        last.at_for("the library", Duration::from_millis(100));
        let next = || told.recv_timeout(Duration::from_secs(20)).expect("told");
        assert_eq!([next(), next()], ["first \u{b7} ended while it waited for the library", "first ends"]);
        assert_eq!(told.recv_timeout(Duration::from_secs(1)), Err(RecvTimeoutError::Timeout));
    }

    #[test]
    fn a_step_that_stands_ends_the_process_though_its_last_line_stands_too() {
        let last = Last::default();
        let (said, words) = channel();
        let (over, ended) = channel();
        last.owes("the deck");
        last.looks_on(
            move |line| {
                let _ = said.send(line.to_string());
                // The log lies in the same folder.
                thread::sleep(Duration::from_mins(5));
            },
            move || {
                let _ = over.send(());
            },
        );
        // Steps that go on are left alone, however many they are.
        for _ in 0..6 {
            last.at_for("a step", Duration::from_secs(2));
            assert_eq!(ended.recv_timeout(Duration::from_millis(500)), Err(RecvTimeoutError::Timeout));
        }
        last.at_for("the library", Duration::from_millis(300));
        let line = words.recv_timeout(Duration::from_secs(20)).expect("said");
        assert_eq!(line, " \u{b7} not kept in time: the deck \u{b7} ended while it waited for the library");
        ended.recv_timeout(Duration::from_secs(20)).expect("ended");
    }
}
