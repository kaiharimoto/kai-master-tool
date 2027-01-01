//! The Questions tray (`Crews.TrayRow`, O.2b): an agent's call that needs the person's yes, waiting for it. A list of its own,
//! never the one card the panel's own question uses, so that a row and a card never take each other's place.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_net::live::Stop;

use crate::awake::Left;

/// One question. Its words are fixed when it is made: a phone's signed yes to its id is a yes to exactly these.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// How a paired phone names it when it answers.
    pub id: String,
    /// The conversation whose crew asks.
    pub conversation: String,
    /// The task that asks.
    pub task: String,
    /// Who it is to the person.
    pub who: String,
    /// The question.
    pub title: String,
    /// What it is about.
    pub detail: String,
    /// All of it, where anything of that was cut; else empty. A paired phone is sent no more than how long it is.
    pub whole: String,
}

#[derive(Debug)]
struct Asked {
    row: Row,
    answer: Option<bool>,
}

/// The rows that wait.
#[derive(Debug, Clone, Default)]
pub struct Tray(Arc<(Mutex<Vec<Asked>>, Condvar)>);

/// How a question ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The person's.
    Said(bool),
    /// None in its time.
    Late,
    /// Whoever asked was stopped.
    Stopped,
}

impl Tray {
    fn held(&self) -> MutexGuard<'_, Vec<Asked>> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The questions, the oldest first.
    #[must_use]
    pub fn rows(&self) -> Vec<Row> {
        self.held().iter().map(|one| one.row.clone()).collect()
    }

    /// `reply(yes)` to the row `id`: whether it still waited. The first answer stands.
    pub fn reply(&self, id: &str, yes: bool) -> bool {
        let mut rows = self.held();
        let Some(one) = rows.iter_mut().find(|one| one.row.id == id && one.answer.is_none()) else { return false };
        one.answer = Some(yes);
        self.0.1.notify_all();
        true
    }

    /// Put there; [`Self::wait`] waits for its answer.
    pub(super) fn put(&self, row: Row) {
        self.held().push(Asked { row, answer: None });
    }

    /// Until `id` is answered, its time is over, or whoever asks is stopped; it is gone from the tray then.
    pub(super) fn wait(&self, id: &str, time: Option<Duration>, stop: &Stop) -> Answer {
        // Of the time this computer is awake: a night asleep is nobody's no (B1224).
        let (tray, mut time) = (self.clone(), time.map(Left::of));
        let _also = stop.also(move || {
            let _rows = tray.held();
            tray.0.1.notify_all();
        });
        let mut rows = self.held();
        let end = loop {
            let answer = rows.iter().find(|one| one.row.id == id).and_then(|one| one.answer);
            if let Some(yes) = answer {
                break Answer::Said(yes);
            }
            if stop.stopped() {
                break Answer::Stopped;
            }
            rows = match time.as_mut().map(|left| (left.next(), left)) {
                Some((None, _)) => break Answer::Late,
                Some((Some(beat), left)) => {
                    let since = Instant::now();
                    let rows = self.0.1.wait_timeout(rows, beat).unwrap_or_else(PoisonError::into_inner).0;
                    left.waited(since);
                    rows
                }
                None => self.0.1.wait(rows).unwrap_or_else(PoisonError::into_inner),
            };
        };
        rows.retain(|one| one.row.id != id);
        end
    }
}

#[cfg(test)]
mod tests {
    use super::{Answer, Row, Tray};
    use neue_net::live::Stop;
    use std::thread;
    use std::time::Duration;

    fn row(id: &str) -> Row {
        let some = |words: &str| words.to_string();
        Row {
            id: some(id),
            conversation: some("s"),
            task: some("t1"),
            who: some("t1, a scout"),
            title: some("A made-up question"),
            detail: String::new(),
            whole: String::new(),
        }
    }

    /// Unanswered past its time it is no, and is gone; answered, the first answer stands; stopped, it is nobody's.
    #[test]
    fn a_question_is_answered_late_or_let_go_of() {
        let tray = Tray::default();
        tray.put(row("a"));
        assert_eq!(tray.wait("a", Some(Duration::from_millis(30)), &Stop::new()), Answer::Late);
        assert!(tray.rows().is_empty() && !tray.reply("a", true));
        tray.put(row("b"));
        tray.put(row("c"));
        assert!(tray.reply("c", true) && !tray.reply("c", false));
        let stop = Stop::new();
        let (waits, by) = (tray.clone(), stop.clone());
        let waiting = thread::spawn(move || waits.wait("b", None, &by));
        assert_eq!(tray.wait("c", None, &Stop::new()), Answer::Said(true));
        stop.stop();
        assert_eq!(waiting.join().expect("over"), Answer::Stopped);
        assert!(tray.rows().is_empty());
    }
}
