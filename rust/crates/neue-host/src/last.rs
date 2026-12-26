//! The app's last moments (B1181, B576): what it still has to write as it closes, how far it has come with that, and what it says of
//! it in the log's last line. A folder that is dead, a share that went or a drive that fell asleep for good, answers neither yes nor
//! no: whoever writes there waits for ever, and the window with them. So another thread looks on, and ends the process where one
//! step stands for longer than it may.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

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
/// The settings, and what Prep and a web were typed.
pub const SETTINGS: &str = "the settings";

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

    /// Whether the deck is still nowhere but in memory, as far as the close has come.
    pub fn owes_a_deck(&self) -> bool {
        let told = self.told();
        // A window's thread that was stuck before the close never came to say what it owes.
        told.turn < 2 || told.owed.iter().any(|what| [DECK, COPY].contains(what))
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
        last.at("the deck");
        assert!(!last.owes_a_deck());
        last.owes("the deck");
        assert!(last.owes_a_deck());
        last.owes("the deck");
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
