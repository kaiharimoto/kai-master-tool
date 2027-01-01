//! `CrewReviews.kt`: each write an agent made to what it claimed, recorded with its undo as it was made
//! (`crews/<conversation>/wrote.json`, this device's), offered for the person's Keep or Undo by task, and kept as it stands when
//! the conversation's next crew begins, unless it rests on something from outside. What a task read there is [`Outside`]'s.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::crew::crew_log::FOLDER;
use neue_core::ai::crew::crew_review::{self as core, BOOK, CrewWrite, KEPT, MEMORY, PENDING, PLAYBOOK, UNDONE};
use neue_core::ai::crew::crew_undo;
use neue_core::ai::crew::knowledge_reach::{self, KnowledgeReach};
use neue_core::ai::crew::proven_alone;
use neue_core::ai::crew::review_targets;
use neue_core::ai::crew::waits_elsewhere::{self, Told};
use neue_core::ai::memory::ai_memory::safe_id;
use neue_core::ai::playbook::playbook::{self, Playbook};
use neue_core::ai::questions::tray;
use neue_core::ai::report::book::chapter_past;

use super::outside::Outside;
use crate::remote::{Files, kept, unknown};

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

/// Where a conversation's crew is kept.
fn folder(conversation: &str) -> String {
    format!("{FOLDER}/{}", safe_id(conversation))
}

mod noes;
mod under_way;

/// `CrewReview.deleted(conversation)`: what says that the conversation was deleted, beside the writes of it that wait.
fn mark(conversation: &str) -> String {
    format!("{}/deleted.json", folder(conversation))
}

/// The reviews, for every thread that asks.
pub struct Reviews {
    files: Arc<dyn Files>,
    turn: Mutex<()>,
    outside: Outside,
    revision: AtomicU64,
    /// Each conversation's tainted writes that wait, as its record last said, and how long that was.
    held: Mutex<BTreeMap<String, (u64, Vec<CrewWrite>)>>,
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
        Self {
            outside: Outside::new(files.clone()),
            files,
            turn: Mutex::new(()),
            revision: AtomicU64::new(0),
            held: Mutex::default(),
        }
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
        self.held.lock().unwrap_or_else(PoisonError::into_inner).remove(&safe_id(of));
        let mark = mark(of);
        // A deleted conversation's stays for as long as one write of it waits ([`Reviews::gone`]), and goes with the last.
        if self.outside.is_ended(of) || (!self.files.is_none(&mark) && !self.outside.is_kept(of)) {
            match core::left(Some(text)).map_err(|why| why.what)? {
                None => self.files.remove_folder(&folder(of)),
                Some(left) => {
                    self.files.write(&mark, Some("{}"))?;
                    self.files.write(&core::path(of), Some(&left))?;
                }
            }
        } else {
            self.files.write(&core::path(of), Some(text))?;
        }
        self.revision.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    /// Whether `conversation` is kept nowhere any more, by the person's Delete here or on another device.
    fn deleted(&self, conversation: &str) -> bool {
        !self.outside.is_here(conversation) && !self.outside.is_kept(conversation)
    }

    /// `forget(crews)`: everything is forgotten, `crews` being those open in the app: every conversation there was is ended, so
    /// that an agent still in the middle of a step, or one begun a moment ago, puts no record of itself back. What each had
    /// read is remembered while the app runs, as [`Self::gone`]'s is. The caller empties the folder after.
    pub fn forget(&self, crews: Vec<String>) {
        let _turn = self.turn();
        self.outside.all_end(crews.into_iter().chain(self.files.list(FOLDER)));
        self.held.lock().unwrap_or_else(PoisonError::into_inner).clear();
        self.revision.fetch_add(1, Ordering::AcqRel);
    }

    /// `gone(conversation)`, and what `AiFiles.deleteSession` does of its crew: it was deleted here, and all of its crew's goes
    /// with it but the writes that wait for the person's Keep: what they put in Ai's knowledge stands there still. What its
    /// tasks read from outside is remembered while the app runs.
    ///
    /// # Errors
    ///
    /// What waits could not be written down: its record stays whole.
    pub fn gone(&self, conversation: &str) -> Result<(), String> {
        let _turn = self.turn();
        self.outside.ends(conversation);
        self.held.lock().unwrap_or_else(PoisonError::into_inner).remove(&safe_id(conversation));
        let (folder, path) = (folder(conversation), core::path(conversation));
        let was = kept(&*self.files, &path);
        if let Ok(was) = &was
            && let Ok(None) = core::left(was.as_deref())
        {
            self.files.remove_folder(&folder);
            self.revision.fetch_add(1, Ordering::AcqRel);
            return Ok(());
        }
        self.files.write(&mark(conversation), Some("{}"))?;
        let mark = mark(conversation);
        for of in self
            .files
            .list(&folder)
            .iter()
            .map(|name| format!("{folder}/{name}"))
            .filter(|of| *of != path && *of != mark)
        {
            if self.files.is_folder(&of) { self.files.remove_folder(&of) } else { self.files.write(&of, None)? }
        }
        if let Ok(was) = was
            && let Ok(Some(left)) = core::left(was.as_deref())
            && was.as_deref() != Some(&*left)
        {
            self.files.write(&path, Some(&left))?;
        }
        self.revision.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    /// `leftBehind()`: the deleted conversations of which a write still waits for the person, who finds them behind the panel's
    /// More, and what waits of each.
    #[must_use]
    pub fn left_behind(&self) -> Vec<(String, Vec<CrewWrite>)> {
        let all = self.waiting_writes().into_iter().filter_map(|(of, waiting)| Some((of, waiting?)));
        all.filter(|(of, waiting)| !waiting.is_empty() && self.deleted(of)).collect()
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
        let path = core::path(conversation);
        core::readable(kept(&*self.files, &path)?.as_deref()).ok_or_else(|| unknown(&path))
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
        self.put(by.crew, &text)?;
        self.ends(by);
        Ok(())
    }

    /// `launder(conversation, task, reach)`: it was given what is in `reach` of Ai's knowledge: the sources of every tainted write
    /// still waiting there are its too, whichever conversation wrote it, and so are those of every one waiting in its own. A
    /// record of another's that does not read is a source of its own. So are those of what waits on another device, as the
    /// questions tell of it. What the reader is told of it, or nothing.
    ///
    /// # Errors
    ///
    /// What waits in its own could not be read, or what it rests on not written down: what it read is not to be given to it.
    pub fn launder(&self, conversation: &str, task: &str, reach: &KnowledgeReach) -> Result<String, String> {
        kept(&*self.files, &core::path(conversation))?;
        let mine = safe_id(conversation);
        let (mut given, mut told, mut unreadable) = (Vec::new(), Vec::new(), Vec::new());
        for (of, waiting) in self.waiting_writes() {
            let own = of == mine;
            let Some(waiting) = waiting else {
                unreadable.extend((own || !reach.is_empty()).then_some(of));
                continue;
            };
            for w in waiting.into_iter().filter(|w| !own || w.task != task) {
                let held = reach.holds(&w);
                if own || held {
                    given.extend(w.outside.iter().cloned());
                }
                told.extend(held.then_some(w));
            }
        }
        for w in self.waits_elsewhere(reach) {
            given.extend(w.outside.iter().cloned());
            told.push(w);
        }
        given.extend(unreadable.iter().map(|of| knowledge_reach::unreadable_waiting(of)));
        self.outside.taint(conversation, task, &given)?;
        Ok(knowledge_reach::words(&told, &unreadable))
    }

    /// What is in `reach` and waits for the person on another of their devices, each entry of it that stands here still. A list of questions
    /// that does not read tells of nothing, as one that is not there: this only adds to what this device's own records say, which decide
    /// where they know the write.
    fn waits_elsewhere(&self, reach: &KnowledgeReach) -> Vec<CrewWrite> {
        if reach.is_empty() {
            return Vec::new();
        }
        let trays = self.files.list(tray::FOLDER).into_iter().filter_map(|name| {
            let text = self.files.read(&format!("{}/{name}", tray::FOLDER))?;
            tray::read(&text)
        });
        let told = trays.flat_map(|tray| waits_elsewhere::told(&tray)).filter(|told| reach.holds(&told.write));
        let known = |told: &Told| self.read(&told.of).unwrap_or_default().iter().any(|own| own.n == told.write.n);
        told.filter(|told| !known(told))
            .filter_map(|told| waits_elsewhere::standing(&told, &|path| self.files.read(path)))
            .collect()
    }

    /// Every conversation's tainted writes that wait, by its folder's name; none for a record that does not read. One that has
    /// not changed since it was last asked for is not read again: only [`Reviews::put`] writes them.
    fn waiting_writes(&self) -> BTreeMap<String, Option<Vec<CrewWrite>>> {
        let _turn = self.turn();
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        let names = self.files.list(FOLDER);
        held.retain(|of, _| names.contains(of));
        let mut out = BTreeMap::new();
        for of in names {
            let path = core::path(&of);
            let Some(size) = self.files.size(&path) else {
                held.remove(&of);
                continue;
            };
            let known = held.get(&of).filter(|(was, _)| *was == size).map(|(_, waiting)| waiting.clone());
            let waiting = known.or_else(|| {
                let all = core::readable(kept(&*self.files, &path).ok()?.as_deref())?;
                Some(all.into_iter().filter(|w| w.pending() && w.tainted()).collect())
            });
            match &waiting {
                Some(waiting) => _ = held.insert(of.clone(), (size, waiting.clone())),
                None => _ = held.remove(&of),
            }
            out.insert(of, waiting);
        }
        out
    }

    /// `keep(conversation, n, why)`: `why` is who kept it and on what, when it was not the person's own hand. The questions are asked first:
    /// one the person said no to there is kept by nobody else, and by no word of theirs from before it.
    ///
    /// # Errors
    ///
    /// It is decided already, the person said no to it or that is not known, or it was not written down.
    pub fn keep(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        let _turn = self.turn();
        self.no_stands(conversation, n)?;
        self.keeps(conversation, n, why)
    }

    /// The person's own press at this window, on what it shows them now: their newest word.
    ///
    /// # Errors
    ///
    /// It is decided already, or was not written down.
    pub fn keep_pressed(&self, conversation: &str, n: i32) -> Result<(), String> {
        let _turn = self.turn();
        self.keeps(conversation, n, "")
    }

    fn keeps(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        let all = self.known(conversation)?;
        if !all.iter().any(|w| w.n == n && w.pending()) {
            return Err(DECIDED.to_string());
        }
        self.decide(conversation, &all, n, (KEPT, why))
    }

    /// What the app proved of `was` kept with nobody's Keep ([`proven_alone::part`]), as long as the write waits just as it was judged and `stands` says that
    /// what it wrote stands where it was put.
    ///
    /// # Errors
    ///
    /// It is another write by now, or is decided, or its place has changed: it waits for the person as before.
    pub fn proves(
        &self,
        conversation: &str,
        was: &CrewWrite,
        (proven, why): (&[String], &str),
        stands: &dyn Fn(&str) -> bool,
    ) -> Result<(), String> {
        let _turn = self.turn();
        let all = self.known(conversation)?;
        if !all.iter().any(|w| w == was && w.pending()) {
            return Err(DECIDED.to_string());
        }
        self.no_stands(conversation, was.n)?;
        let place = kept(&*self.files, &was.path)?;
        if !stands(place.as_deref().unwrap_or_default()) {
            return Err("What it wrote is not there as it was judged.".to_string());
        }
        self.put(conversation, &core::write(&proven_alone::part(&all, was.n, proven, why)).map_err(|why| why.what)?)
    }

    /// Every conversation's writes that wait for the person because they read outside the app.
    pub fn outside_waits(&self) -> Vec<(String, Vec<CrewWrite>)> {
        self.waiting_writes()
            .into_iter()
            .filter_map(|(of, all)| Some((of, all?)))
            .filter(|(_, all)| !all.is_empty())
            .collect()
    }

    /// Every conversation's writes that the app kept by itself, for it proved them.
    pub fn proved(&self) -> Vec<(String, Vec<CrewWrite>)> {
        let of = |of: String| {
            let mut all = self.read(&of)?;
            all.retain(proven_alone::proved);
            (!all.is_empty()).then_some((of, all))
        };
        self.files.list(FOLDER).into_iter().filter_map(of).collect()
    }

    /// Its writes; none where the record is there and does not read, which is not the same as none written.
    pub fn read(&self, conversation: &str) -> Option<Vec<CrewWrite>> {
        self.known(conversation).ok()
    }

    /// What was written to `resource` after reading outside the app and taken back by the person, in any conversation whose review is still here; none
    /// where a review does not read.
    pub fn taken_back(&self, resource: &str) -> Option<Vec<String>> {
        let all: Option<Vec<Vec<CrewWrite>>> = self.files.list(FOLDER).into_iter().map(|of| self.read(&of)).collect();
        let its = |w: &CrewWrite| w.state == UNDONE && w.tainted() && w.resource == resource;
        Some(all?.into_iter().flatten().filter(its).flat_map(|w| w.added).collect())
    }

    /// Why nothing goes in by itself in `conversation`: this desk does not know all that it read.
    pub fn is_known(&self, conversation: &str) -> bool {
        self.outside.unknown_of(conversation).is_empty()
    }

    /// What `w` wrote in the guide of `deck`, no longer kept among what its chapters were: a later run would put it back, and nobody
    /// would be asked. Before the book, so that a failure undoes nothing.
    fn forgotten(&self, w: &CrewWrite, deck: &str) -> Result<(), String> {
        let path = chapter_past::path(deck);
        let Some(past) = kept(&*self.files, &path)?.and_then(|text| chapter_past::read(Some(&text))) else {
            return Ok(());
        };
        let wrote: Vec<(&str, &str)> =
            w.entries.iter().filter_map(|e| Some((e.id.as_str(), e.after.as_deref()?))).collect();
        let next = chapter_past::undone(&past, &wrote);
        if next == past {
            return Ok(());
        }
        self.files.write(&path, Some(&chapter_past::write(&next).map_err(|why| why.what)?))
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
        // What the app kept by itself nobody has decided: the person takes that back too.
        self.takes(conversation, n, (follows, now), &proven_alone::undoable)
    }

    /// What the person kept by their yes in the tray taken out again, their yes having been taken back.
    ///
    /// # Errors
    ///
    /// Why not, as [`Self::undo`]: what it wrote changed since, for one, and stands.
    pub fn takes_out(&self, conversation: &str, n: i32, follows: &dyn Follows, now: i64) -> Result<(), String> {
        self.takes(conversation, n, (follows, now), &|w| w.state == KEPT)
    }

    fn takes(
        &self,
        conversation: &str,
        n: i32,
        (follows, now): (&dyn Follows, i64),
        may: &dyn Fn(&CrewWrite) -> bool,
    ) -> Result<(), String> {
        let _turn = self.turn();
        let all = self.known(conversation)?;
        let found = all.iter().find(|w| w.n == n && may(w));
        let w = found.ok_or(DECIDED)?;
        // Later writes to the same file go first: an undo takes back one write, as it was made.
        // Entries that were only added are taken out by themselves, whatever was added after them: a no to one waits for no other.
        let alone = w.tainted()
            && match w.kind.as_str() {
                MEMORY => w.removed.is_empty(),
                PLAYBOOK => w.entries.iter().all(|e| e.before.is_none()),
                _ => false,
            };
        if !alone && all.iter().any(|other| core::after(w, other)) {
            return Err("A later write to the same place waits: decide it first.".to_string());
        }
        let stands = kept(&*self.files, &w.path)?;
        let mut with_it = Vec::new();
        match w.kind.as_str() {
            MEMORY => self.files.write(&w.path, core::undo_memory(w, stands.as_deref()).as_deref())?,
            PLAYBOOK => {
                let deck = w.resource.split_once(':').map_or(w.resource.as_str(), |(_, deck)| deck);
                let book = playbook::read(stands.as_deref(), deck);
                let book = book.ok_or("The playbook could not be read; nothing was undone.")?;
                let (left, checks) = crew_undo::playbook(&all, w, &book)?;
                follows.playbook(&left)?;
                with_it = checks;
            }
            // Read again under its own lock: a chapter anyone wrote meanwhile stays.
            BOOK => {
                let deck = w.resource.split_once(':').map_or(w.resource.as_str(), |(_, deck)| deck);
                let mut undone = Err("The guide could not be held; nothing was undone.".to_string());
                follows.with_book(deck, &mut || {
                    undone = kept(&*self.files, &w.path)
                        .and_then(|stands| core::undo_book(w, stands.as_deref(), now))
                        .and_then(|next| self.forgotten(w, deck).map(|()| next))
                        .and_then(|next| self.files.write(&w.path, next.as_deref()));
                });
                undone?;
            }
            _ => self.files.write(&w.path, core::undo_file(w, stands.as_deref())?.as_deref())?,
        }
        follows.undone(w);
        // Whoever kept them, the app too: this is the person's own no.
        let mut next = all.clone();
        for w in next.iter_mut().filter(|w| w.n == n || with_it.contains(&w.n)) {
            let why = match w.n {
                own if own != n => format!("taken back with write {n}, which it checked"),
                _ if proven_alone::proved(w) => proven_alone::TAKEN.to_string(),
                _ => String::new(),
            };
            (w.state, w.why) = (UNDONE.to_string(), why);
        }
        self.put(conversation, &core::write(&next).map_err(|why| why.what)?)
    }
}
