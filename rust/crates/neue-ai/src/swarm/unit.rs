//! One unit of a campaign at work (`SwarmUnit.kt`), found by its crew's conversation: the host answers its writing tools by
//! adding to its draft, never the stores, and **it sees kept knowledge and its own drafts, nothing else** ([`Unit::overlay`]). Its
//! checks run on the draft's entries and are kept beside the draft, never as a check on a stored entry. Every change is saved at
//! once, so a stopped unit loses nothing it drafted.

use std::sync::{Mutex, MutexGuard};

use neue_core::ai::evidence::evidence::Source;
use neue_core::ai::playbook::playbook::{Check, Play, Playbook, line_print};
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::ai::swarm::keep::chapter::{self, Rests};
use neue_core::ai::swarm::keep::draft::{self, ADD, Draft, DraftRun, DraftSource};
use neue_core::kotlin;

use super::held;
use crate::crews::take;

/// `SOURCE_CHARS`: of each tool's answer a number may rest on.
pub const SOURCE_CHARS: usize = 4_000;
/// `MOST_SOURCES`.
pub const MOST_SOURCES: usize = 40;
/// `OUTSIDE_CHARS`.
pub const OUTSIDE_CHARS: usize = 300;
const EXCERPT: usize = 600;

/// Said of a write after its unit ended.
const NOT_A_CHAPTER: &str = "This Heavy Swarm unit writes the playbook alone: the guide stays as it is.";
const ENDED: &str = "This Heavy Swarm unit has ended: nothing more is written into its draft.";

/// `distinct()`.
pub(super) fn distinct<T: PartialEq>(all: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for one in all {
        if !out.contains(&one) {
            out.push(one);
        }
    }
    out
}

/// `takeLast(n)`.
fn last<T>(mut all: Vec<T>, n: usize) -> Vec<T> {
    all.split_off(all.len().saturating_sub(n))
}

/// What a draft's numbers rest on, added to it: the last so many answers, each cut to a length.
fn with_evidence(d: &mut Draft, evidence: &[Source]) {
    let more = evidence.iter().map(|e| DraftSource {
        tool: e.tool.clone(),
        input: e.input.clone(),
        content: take(&e.content, SOURCE_CHARS),
    });
    d.evidence = last(distinct(std::mem::take(&mut d.evidence).into_iter().chain(more)), MOST_SOURCES);
}

/// Keeps a draft, and says how it stands kept: never what was refused, so that a settled one is never replaced in memory
/// either; none when it cannot be read back, and why when it was not written.
pub type Keeps = Box<dyn Fn(&Draft) -> Result<Option<Draft>, String> + Send + Sync>;

/// A unit at work.
pub struct Unit {
    /// Its campaign.
    pub campaign: String,
    /// Its id.
    pub unit: String,
    /// The deck it studies.
    pub deck: String,
    /// Its crew's conversation (`swarm-…`).
    pub conversation: String,
    /// The chapter it writes.
    chapter: Option<String>,
    keeps: Keeps,
    now: Mutex<Now>,
}

struct Now {
    draft: Draft,
    /// Set when the unit ends, or its wait timed out: a call still in flight writes nothing into its draft after.
    frozen: bool,
}

impl std::fmt::Debug for Unit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Unit").field("campaign", &self.campaign).field("unit", &self.unit).finish_non_exhaustive()
    }
}

/// A check that ran on an entry of a unit's.
#[derive(Debug, Clone, PartialEq)]
pub struct RanCheck<'a> {
    /// Whether it passed.
    pub ok: bool,
    /// What it found.
    pub verdict: &'a str,
    /// What it printed.
    pub words: &'a str,
    /// What it would put on the entry.
    pub check: Option<Check>,
    /// When.
    pub at: i64,
}

impl Unit {
    pub(super) fn new(
        (campaign, unit, deck): (&str, &str, &str),
        conversation: &str,
        start: Draft,
        chapter: Option<String>,
        keeps: Keeps,
    ) -> Self {
        Self {
            campaign: campaign.to_string(),
            unit: unit.to_string(),
            deck: deck.to_string(),
            conversation: conversation.to_string(),
            chapter,
            keeps,
            now: Mutex::new(Now { draft: start, frozen: false }),
        }
    }

    fn held(&self) -> MutexGuard<'_, Now> {
        held(&self.now)
    }

    /// `draft`, as it stands.
    #[must_use]
    pub fn draft(&self) -> Draft {
        self.held().draft.clone()
    }

    /// `frozen`.
    #[must_use]
    pub fn frozen(&self) -> bool {
        self.held().frozen
    }

    pub(super) fn freeze(&self) {
        self.held().frozen = true;
    }

    /// The draft as it is now: one that could not be written stands as it was.
    fn update(&self, now: &mut Now, d: Draft) -> Result<(), String> {
        now.draft = (self.keeps)(&d)?.unwrap_or(d);
        Ok(())
    }

    /// What was read is on the draft here whatever the disk says, and in the next of it that is written.
    fn noted(&self, now: &mut Now, d: Draft) {
        now.draft = (self.keeps)(&d).ok().flatten().unwrap_or(d);
    }

    fn open(&self) -> Result<MutexGuard<'_, Now>, String> {
        let now = self.held();
        if now.frozen { Err(ENDED.to_string()) } else { Ok(now) }
    }

    /// `overlay(stored)`: the kept playbook with this unit's own changes on top: what its tools read and write from.
    #[must_use]
    pub fn overlay(&self, stored: &Playbook) -> Playbook {
        let now = self.held();
        let mut book = stored.clone();
        for op in &now.draft.ops {
            let Some(p) = draft::play(Some(&op.after)) else { continue };
            if op.op == ADD {
                let n = p.id.rsplit('-').next().and_then(kotlin::to_int_or_null).unwrap_or(book.next);
                book.entries.retain(|e| e.id != p.id);
                book.entries.push(p);
                book.next = book.next.max(n.wrapping_add(1));
            } else {
                book = book.with(&p);
            }
        }
        book
    }

    /// `drafted(stored, after, changed, evidence)`: its write, `after` its overlay with the write in it: each of `changed` an add
    /// when the store does not hold it, else an edit of the kept entry as it is now. `evidence` is what its numbers rest on.
    ///
    /// # Errors
    ///
    /// It has ended, or its draft could not be written: it stands as it was.
    pub fn drafted(
        &self,
        stored: &Playbook,
        after: &Playbook,
        changed: &[String],
        evidence: &[Source],
    ) -> Result<(), String> {
        let mut now = self.open()?;
        let mut d = now.draft.clone();
        for id in changed {
            let Some(entry) = after.entry(id) else { continue };
            let adds = d.ops.iter().any(|op| op.id == *id && op.op == ADD);
            let op = match stored.entry(id).filter(|_| !adds) {
                Some(kept) => draft::edit(kept, entry),
                None => draft::add(entry),
            };
            let op = op.map_err(|why| why.what)?;
            d.ops.retain(|o| o.id != *id);
            d.ops.push(op);
        }
        // The kind of its first entry, where they are of several.
        let first = d.ops.iter().find_map(|op| draft::play(Some(&op.after)));
        d.kind = first.map_or_else(String::new, |p| p.kind.word().to_string());
        with_evidence(&mut d, evidence);
        self.update(&mut now, d)
    }

    /// The chapter of the guide it writes, by its id; none for a unit of the playbook's.
    #[must_use]
    pub fn chapter(&self) -> Option<&str> {
        self.chapter.as_deref()
    }

    /// The entries of the playbook its chapter teaches, by their ids.
    #[must_use]
    pub fn teaches(&self) -> Vec<String> {
        self.held().draft.proofs.iter().filter_map(|p| Rests::of(p)).map(|r| r.id).collect()
    }

    /// The kept book with its own chapter on top: what it reads and writes from.
    #[must_use]
    pub fn guide(&self, stored: &GuideBook) -> GuideBook {
        let now = self.held();
        let own = now.draft.ops.first().and_then(|op| chapter::chapter(Some(&op.after)));
        own.map_or_else(|| stored.clone(), |own| chapter::into(stored, &own))
    }

    /// Its chapter written, `after` its book with the write in it. Whatever else of the book that write changed is nobody's: it is
    /// refused.
    ///
    /// # Errors
    ///
    /// It writes another chapter or the book's front, it has ended, or its draft could not be written: it stands as it was.
    pub fn chaptered(&self, stored: &GuideBook, after: &GuideBook, evidence: &[Source]) -> Result<(), String> {
        let id = self.chapter().ok_or(NOT_A_CHAPTER)?;
        let Some(own) = after.chapters.iter().find(|c| c.id == id).filter(|c| c.written()) else {
            return Err(format!("This unit writes the chapter {id} alone, and that is not in what was written."));
        };
        let was = self.guide(stored);
        let others = |b: &GuideBook| GuideBook {
            chapters: b.chapters.iter().filter(|c| c.id != id).cloned().collect(),
            updated_at: 0,
            notes_hash: String::new(),
            deck_print: String::new(),
            ..b.clone()
        };
        if others(&was) != others(after) {
            return Err(format!("This unit writes the chapter {id} alone: the rest of the guide stays as it is."));
        }
        let mut now = self.open()?;
        let mut d = now.draft.clone();
        // What it stands over is what it first read, however often it writes: a change made meanwhile is seen at its Keep.
        let mut op =
            chapter::op(stored.chapters.iter().find(|c| c.id == id && c.written()), own).map_err(|why| why.what)?;
        if let Some(first) = d.ops.first() {
            (op.op, op.before, op.rev) = (first.op.clone(), first.before.clone(), first.rev.clone());
        }
        d.ops = vec![op];
        with_evidence(&mut d, evidence);
        self.update(&mut now, d)
    }

    /// `ran(p, …)`: a check that ran on its entry `p`, kept beside the draft by the entry's print.
    ///
    /// # Errors
    ///
    /// As [`Self::drafted`]'s.
    pub fn ran(&self, p: &Play, ran: RanCheck<'_>) -> Result<(), String> {
        let mut now = self.open()?;
        let mut d = now.draft.clone();
        d.runs.push(DraftRun {
            n: d.runs.iter().map(|r| r.n).max().unwrap_or(0).wrapping_add(1),
            kind: "playbook_check".to_string(),
            key: p.id.clone(),
            entry: line_print(p),
            ok: ran.ok,
            verdict: ran.verdict.to_string(),
            excerpt: take(ran.words, EXCERPT),
            seed: ran.check.as_ref().and_then(|c| c.seed),
            at: ran.at,
            check: ran.check,
        });
        self.update(&mut now, d)
    }

    /// `saw(ids, stored)`: the kept items its task was shown, recorded by the host and never as the model said; its own adds are
    /// not kept items.
    pub fn saw(&self, ids: &[String], stored: &Playbook) {
        let Ok(mut now) = self.open() else { return };
        let kept: Vec<String> =
            ids.iter().filter(|id| stored.entry(id).is_some()).map(|id| format!("p:{id}")).collect();
        if kept.is_empty() {
            return;
        }
        let mut d = now.draft.clone();
        d.read = distinct(std::mem::take(&mut d.read).into_iter().chain(kept));
        self.noted(&mut now, d);
    }

    /// `outside(sources)`: what its task read from outside. Capped as the evidence is; one is enough to taint the draft, so a
    /// cap never lifts its taint, and an end never keeps it out.
    pub fn outside(&self, sources: &[String]) {
        let mut now = self.held();
        let capped: Vec<String> = sources.iter().map(|s| take(s, OUTSIDE_CHARS)).collect();
        if capped.iter().all(|s| now.draft.outside.contains(s)) {
            return;
        }
        let mut d = now.draft.clone();
        d.outside = distinct(std::mem::take(&mut d.outside).into_iter().chain(capped));
        d.outside.truncate(MOST_SOURCES);
        self.noted(&mut now, d);
    }
}
