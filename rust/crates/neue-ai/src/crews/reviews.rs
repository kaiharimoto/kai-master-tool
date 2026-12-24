//! `CrewReviews.kt`: each write an agent made to what it claimed, recorded with its undo as it was made
//! (`crews/<conversation>/wrote.json`, this device's), offered for the person's Keep or Undo by task, and kept as it stands when
//! the conversation's next crew begins, unless it rests on something from outside. What a task read there is [`Outside`]'s.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::crew::crew_review::{self as core, BOOK, CrewWrite, KEPT, MEMORY, PENDING, PLAYBOOK, UNDONE};
use neue_core::ai::crew::review_targets;
use neue_core::ai::playbook::playbook::{self, Playbook};

use super::outside::Outside;
use crate::remote::{Files, kept};

const DECIDED: &str = "That write is decided already.";

/// What an undone write leaves the app to do beside its file.
pub trait Follows: Send + Sync {
    /// `AiLearn.save(book)`: a playbook written, its words beside it.
    ///
    /// # Errors
    ///
    /// It was not.
    fn playbook(&self, book: &Playbook) -> Result<(), String>;

    /// `BookLocks.with(deck)`: `step` run while nothing else writes the deck's guide book.
    fn with_book(&self, deck: &str, step: &mut dyn FnMut());

    /// A write was taken back: the reader's book is another, or a package's numbers are stale.
    fn undone(&self, write: &CrewWrite);
}

/// What a write may change, as it was before: a resource and its file's text.
pub type Before = Vec<(String, Option<String>)>;

/// What a write rests on when what its call read could not be written down.
pub const UNREAD: &str = "what it read could not be written down";

/// Who wrote: an agent of a crew's, or its root ([`neue_core::ai::crew::crew_log::ROOT`], as its task and its role).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Writer<'a> {
    /// The conversation whose crew it is.
    pub crew: &'a str,
    /// The task.
    pub task: &'a str,
    /// Its role.
    pub role: &'a str,
}

/// `BookWrite`: what one call of `reader_guide` wrote: the book as it read it and as it left it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BookWrite {
    /// As it was read.
    pub before: Option<String>,
    /// As it was left; none while nothing is written.
    pub after: Option<String>,
}

/// The reviews, for every thread that asks.
pub struct Reviews {
    files: Arc<dyn Files>,
    turn: Mutex<()>,
    outside: Outside,
    revision: AtomicU64,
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
        Self { outside: Outside::new(files.clone()), files, turn: Mutex::new(()), revision: AtomicU64::new(0) }
    }

    fn turn(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `revision`: another whenever something was written or decided.
    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Acquire)
    }

    /// The writes of `of` written down as `text`.
    fn put(&self, of: &str, text: &str) -> Result<(), String> {
        self.files.write(&core::path(of), Some(text))?;
        self.revision.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    /// What each task read from outside the app.
    #[must_use]
    pub fn outside(&self) -> &Outside {
        &self.outside
    }

    /// `settle(conversation)`: its next crew begins: what still waits is kept as it stands, and said so.
    ///
    /// # Errors
    ///
    /// It was not written down: all of it waits as before.
    pub fn settle(&self, conversation: &str) -> Result<(), String> {
        let _turn = self.turn();
        let all = self.known(conversation)?;
        if all.iter().any(CrewWrite::pending) {
            let text = core::write(&core::settle(&all)).map_err(|why| why.what)?;
            self.put(conversation, &text)?;
        }
        Ok(())
    }

    /// Its writes, to be written again with more: one that is there and does not read is never taken for none.
    fn known(&self, conversation: &str) -> Result<Vec<CrewWrite>, String> {
        Ok(core::read(kept(&*self.files, &core::path(conversation))?.as_deref()))
    }

    /// `of(conversation)`.
    #[must_use]
    pub fn of(&self, conversation: &str) -> Vec<CrewWrite> {
        core::read(self.files.read(&core::path(conversation)).as_deref())
    }

    /// `waiting(conversation)`: how many of its writes wait for the person.
    #[must_use]
    pub fn waiting(&self, conversation: &str) -> usize {
        self.of(conversation).iter().filter(|w| w.pending()).count()
    }

    /// `snapshot(tool, resources)`: the texts of what a write by `tool` changes, taken before it, to compare after.
    ///
    /// # Errors
    ///
    /// One is there and does not read: the tool must not run, or its undo would take away what stood there.
    pub fn snapshot(&self, tool: &str, resources: &[String]) -> Result<Before, String> {
        let file = |r: &String| {
            let (path, _) = review_targets::target(tool, r)?;
            Some(kept(&*self.files, &path).map(|was| (r.clone(), was)))
        };
        resources.iter().filter_map(file).collect()
    }

    /// `wrote(agent, …)` and `wroteRoot(crew, …)`: after `tool` wrote, each of `before`'s files is compared and what changed is
    /// kept for the review, as an agent's or as the root's. `book` is what `reader_guide` itself read and wrote, under the
    /// book's lock: another's chapter written beside it is never put down to it.
    ///
    /// # Errors
    ///
    /// It was not written down.
    pub fn wrote(
        &self,
        by: Writer<'_>,
        said: (&str, &str),
        before: &Before,
        book: Option<&BookWrite>,
        now: i64,
    ) -> Result<(), String> {
        self.put_in(by, said, (before, book), &self.outside.of(by.crew, by.task), now)
    }

    /// The same, of a write whose own reading could not be written down: that is a source of its own from outside, so it waits for
    /// the person's Keep whatever else its task is known to have read.
    ///
    /// # Errors
    ///
    /// It was not written down.
    pub fn wrote_unsure(
        &self,
        by: Writer<'_>,
        said: (&str, &str),
        before: &Before,
        book: Option<&BookWrite>,
        now: i64,
    ) -> Result<(), String> {
        let mut outside = self.outside.of(by.crew, by.task);
        outside.push(UNREAD.to_string());
        self.put_in(by, said, (before, book), &outside, now)
    }

    fn put_in(
        &self,
        by: Writer<'_>,
        (tool, words): (&str, &str),
        (before, book): (&Before, Option<&BookWrite>),
        outside: &[String],
        now: i64,
    ) -> Result<(), String> {
        let _turn = self.turn();
        let mut all = self.known(by.crew)?;
        for (resource, was) in before {
            let Some((file, kind)) = review_targets::target(tool, resource) else { continue };
            let base = CrewWrite {
                n: all.iter().map(|w| w.n).max().unwrap_or(0).wrapping_add(1),
                task: by.task.to_string(),
                role: by.role.to_string(),
                tool: tool.to_string(),
                resource: resource.clone(),
                words: super::take(words, 300),
                at: now,
                path: file.clone(),
                kind: kind.to_string(),
                outside: outside.to_vec(),
                added: Vec::new(),
                removed: Vec::new(),
                entries: Vec::new(),
                before: None,
                after: None,
                state: PENDING.to_string(),
                why: String::new(),
            };
            let is = kept(&*self.files, &file)?;
            let (was, is) = (was.as_deref(), is.as_deref());
            let written = match kind {
                MEMORY => core::memory(&base, was, is),
                BOOK => {
                    let Some(after) = book.and_then(|book| book.after.as_deref()) else { continue };
                    let before = book.and_then(|book| book.before.as_deref());
                    core::book(&base, before, Some(after)).map_err(|why| why.what)?
                }
                PLAYBOOK => {
                    let deck = resource.split_once(':').map_or(resource.as_str(), |(_, deck)| deck);
                    let (was, is) = (playbook::read(was, deck), playbook::read(is, deck));
                    core::playbook(&base, was.as_ref(), is.as_ref()).map_err(|why| why.what)?
                }
                _ => core::file(&base, was, is),
            };
            all.extend(written);
        }
        let text = core::write(&all).map_err(|why| why.what)?;
        self.put(by.crew, &text)
    }

    /// `launder(conversation, task)`: it read a deck's knowledge: the sources of every tainted write still waiting there are
    /// its too.
    ///
    /// # Errors
    ///
    /// What waits could not be read, or what it rests on not written down: what it read is not to be given to it.
    pub fn launder(&self, conversation: &str, task: &str) -> Result<(), String> {
        let waiting = self.known(conversation)?.into_iter().filter(|w| w.pending() && w.tainted() && w.task != task);
        let sources: Vec<String> = waiting.flat_map(|w| w.outside).collect();
        self.outside.taint(conversation, task, &sources)
    }

    /// `keep(conversation, n, why)`: `why` is who kept it and on what, when it was not the person's own hand.
    ///
    /// # Errors
    ///
    /// It is decided already, or was not written down.
    pub fn keep(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        let _turn = self.turn();
        let all = self.known(conversation)?;
        if !all.iter().any(|w| w.n == n && w.pending()) {
            return Err(DECIDED.to_string());
        }
        self.decide(conversation, &all, n, (KEPT, why))
    }

    fn decide(&self, of: &str, all: &[CrewWrite], n: i32, (to, why): (&str, &str)) -> Result<(), String> {
        let text = core::write(&core::decide(all, n, to, why)).map_err(|why| why.what)?;
        self.put(of, &text)
    }

    /// `undo(conversation, n)`: a write's own change taken back.
    ///
    /// # Errors
    ///
    /// Why not: it is decided already, a later write to the same place waits, or what it wrote changed since, which is never
    /// written over.
    pub fn undo(&self, conversation: &str, n: i32, follows: &dyn Follows, now: i64) -> Result<(), String> {
        let _turn = self.turn();
        let all = self.known(conversation)?;
        let found = all.iter().find(|w| w.n == n && w.pending());
        let w = found.ok_or(DECIDED)?;
        // Later writes to the same file go first: an undo takes back one write, as it was made.
        if all.iter().any(|other| core::after(w, other)) {
            return Err("A later write to the same place waits: decide it first.".to_string());
        }
        let stands = kept(&*self.files, &w.path)?;
        match w.kind.as_str() {
            MEMORY => self.files.write(&w.path, core::undo_memory(w, stands.as_deref()).as_deref())?,
            PLAYBOOK => {
                let deck = w.resource.split_once(':').map_or(w.resource.as_str(), |(_, deck)| deck);
                let book = playbook::read(stands.as_deref(), deck);
                let book = book.ok_or("The playbook could not be read; nothing was undone.")?;
                follows.playbook(&core::undo_playbook(w, &book)?)?;
            }
            // Read again under its own lock: a chapter anyone wrote meanwhile stays.
            BOOK => {
                let deck = w.resource.split_once(':').map_or(w.resource.as_str(), |(_, deck)| deck);
                let mut undone = Err("The guide could not be held; nothing was undone.".to_string());
                follows.with_book(deck, &mut || {
                    undone = kept(&*self.files, &w.path)
                        .and_then(|stands| core::undo_book(w, stands.as_deref(), now))
                        .and_then(|next| self.files.write(&w.path, next.as_deref()));
                });
                undone?;
            }
            _ => self.files.write(&w.path, core::undo_file(w, stands.as_deref())?.as_deref())?,
        }
        follows.undone(w);
        self.decide(conversation, &all, n, (UNDONE, ""))
    }
}
