//! `CrewReviews.kt`'s reading and deciding: each write an agent made to what it claimed, kept for the person's Keep or Undo
//! (`crews/<conversation>/wrote.json`, this device's). Recording them, and what a task read from outside, come with the crews'
//! runs (R6.7d).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::crew::crew_review::{self as core, BOOK, CrewWrite, KEPT, MEMORY, PLAYBOOK, UNDONE};
use neue_core::ai::playbook::playbook::{self, Playbook};

use super::outside::Outside;
use crate::remote::Files;

const DECIDED: &str = "That write is decided already.";

/// What an undone write leaves the app to do beside its file.
pub trait Follows: Send + Sync {
    /// `AiLearn.save(book)`: a playbook written, its words beside it.
    ///
    /// # Errors
    ///
    /// It was not.
    fn playbook(&self, book: &Playbook) -> Result<(), String>;

    /// A write was taken back: the reader's book is another, or a package's numbers are stale.
    fn undone(&self, write: &CrewWrite);
}

/// The reviews, for every thread that asks.
pub struct Reviews {
    files: Arc<dyn Files>,
    turn: Mutex<()>,
    outside: Outside,
}

impl std::fmt::Debug for Reviews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reviews")
    }
}

impl Reviews {
    /// Those kept in `files`.
    #[must_use]
    pub fn new(files: Arc<dyn Files>) -> Self {
        Self { outside: Outside::new(files.clone()), files, turn: Mutex::new(()) }
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What each task read from outside the app.
    #[must_use]
    pub fn outside(&self) -> &Outside {
        &self.outside
    }

    /// `settle(conversation)`: its next crew begins: what still waits is kept as it stands, and said so.
    pub fn settle(&self, conversation: &str) {
        let _turn = self.turn();
        let all = self.of(conversation);
        if all.iter().any(CrewWrite::pending)
            && let Ok(text) = core::write(&core::settle(&all))
        {
            let _ = self.files.write(&core::path(conversation), Some(&text));
        }
    }

    /// `of(conversation)`.
    #[must_use]
    pub fn of(&self, conversation: &str) -> Vec<CrewWrite> {
        core::read(self.files.read(&core::path(conversation)).as_deref())
    }

    /// `keep(conversation, n, why)`: `why` is who kept it and on what, when it was not the person's own hand.
    ///
    /// # Errors
    ///
    /// It is decided already, or was not written down.
    pub fn keep(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        let _turn = self.turn();
        let all = self.of(conversation);
        if !all.iter().any(|w| w.n == n && w.pending()) {
            return Err(DECIDED.to_string());
        }
        self.decide(conversation, &all, n, (KEPT, why))
    }

    fn decide(&self, of: &str, all: &[CrewWrite], n: i32, (to, why): (&str, &str)) -> Result<(), String> {
        let text = core::write(&core::decide(all, n, to, why)).map_err(|why| why.what)?;
        self.files.write(&core::path(of), Some(&text))
    }

    /// `undo(conversation, n)`: a write's own change taken back.
    ///
    /// # Errors
    ///
    /// Why not: it is decided already, a later write to the same place waits, or what it wrote changed since, which is never
    /// written over.
    pub fn undo(&self, conversation: &str, n: i32, follows: &dyn Follows, now: i64) -> Result<(), String> {
        let _turn = self.turn();
        let all = self.of(conversation);
        let found = all.iter().find(|w| w.n == n && w.pending());
        let w = found.ok_or(DECIDED)?;
        // Later writes to the same file go first: an undo takes back one write, as it was made.
        if all.iter().any(|other| core::after(w, other)) {
            return Err("A later write to the same place waits: decide it first.".to_string());
        }
        let stands = self.files.read(&w.path);
        match w.kind.as_str() {
            MEMORY => self.files.write(&w.path, core::undo_memory(w, stands.as_deref()).as_deref())?,
            PLAYBOOK => {
                let deck = w.resource.split_once(':').map_or(w.resource.as_str(), |(_, deck)| deck);
                let book = playbook::read(stands.as_deref(), deck);
                let book = book.ok_or("The playbook could not be read; nothing was undone.")?;
                follows.playbook(&core::undo_playbook(w, &book)?)?;
            }
            BOOK => self.files.write(&w.path, core::undo_book(w, stands.as_deref(), now)?.as_deref())?,
            _ => self.files.write(&w.path, core::undo_file(w, stands.as_deref())?.as_deref())?,
        }
        follows.undone(w);
        self.decide(conversation, &all, n, (UNDONE, ""))
    }
}
