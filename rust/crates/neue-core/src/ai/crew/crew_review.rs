//! `core/ai/crew/CrewReview.kt`: each write a crew's agents made to what they claimed, with its undo, kept as it was made
//! (`crews/<conversation>/wrote.json`) until the person keeps or undoes it. A write whose task read outside the app waits
//! for the person's own Keep, however many runs begin.
//!
//! Parity lane: `crew-review`.

use super::crew_log;
use crate::ai::memory::ai_memory::safe_id;
use crate::ai::memory::memory_review::{self, MemoryChange};
use crate::ai::playbook::playbook::{Play, Playbook};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// `CrewWrite.MEMORY`.
pub const MEMORY: &str = "memory";
/// `CrewWrite.PLAYBOOK`.
pub const PLAYBOOK: &str = "playbook";
/// `CrewWrite.FILE`.
pub const FILE: &str = "file";
/// `CrewWrite.PENDING`.
pub const PENDING: &str = "pending";
/// `CrewWrite.KEPT`.
pub const KEPT: &str = "kept";
/// `CrewWrite.UNDONE`.
pub const UNDONE: &str = "undone";

kotlinx_class! {
    /// `CrewWrite.EntryChange`: a playbook's entry before and after, as JSON; none where it was not there.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EntryChange {
        /// The entry's id.
        "id" => pub id: String,
        /// Before.
        "before" => pub before: Option<String> = None,
        /// After.
        "after" => pub after: Option<String> = None,
    }
}

kotlinx_class! {
    /// `CrewWrite`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CrewWrite {
        /// Its number in the conversation.
        "n" => pub n: i32,
        /// The task that wrote.
        "task" => pub task: String,
        /// Its role.
        "role" => pub role: String,
        /// The tool.
        "tool" => pub tool: String,
        /// The claimed resource it wrote.
        "resource" => pub resource: String,
        /// In words, for the review.
        "words" => pub words: String,
        /// When.
        "at" => pub at: i64,
        /// The file it changed.
        "path" => pub path: String,
        /// [`MEMORY`], [`PLAYBOOK`] or [`FILE`].
        "kind" => pub kind: String,
        /// A memory file's entries added.
        "added" => pub added: Vec<String> = Vec::new(),
        /// And removed.
        "removed" => pub removed: Vec<String> = Vec::new(),
        /// A playbook's entries changed.
        "entries" => pub entries: Vec<EntryChange> = Vec::new(),
        /// The whole file before.
        "before" => pub before: Option<String> = None,
        /// And after.
        "after" => pub after: Option<String> = None,
        /// [`PENDING`], [`KEPT`] or [`UNDONE`].
        "state" => pub state: String = PENDING.to_string(),
        /// Why it was decided so.
        "why" => pub why: String = String::new(),
        /// What its task read from outside before it wrote.
        "outside" => pub outside: Vec<String> = Vec::new(),
    }
}

impl CrewWrite {
    /// `pending`.
    #[must_use]
    pub fn pending(&self) -> bool {
        self.state == PENDING
    }

    /// `tainted`.
    #[must_use]
    pub fn tainted(&self) -> bool {
        !self.outside.is_empty()
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `CrewReview.path(conversation)`.
#[must_use]
pub fn path(conversation: &str) -> String {
    format!("{}/{}/wrote.json", crew_log::FOLDER, safe_id(conversation))
}

/// `CrewReview.read(text)`: one that cannot be read is nothing.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<CrewWrite> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}

/// `CrewReview.write(all)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(all: &[CrewWrite]) -> Result<String, Failure> {
    kotlinx::encode(&all.to_vec(), &JSON)
}

/// `CrewReview.memory(base, before, after)`: a memory file's write; none when nothing changed.
#[must_use]
pub fn memory(base: &CrewWrite, before: Option<&str>, after: Option<&str>) -> Option<CrewWrite> {
    let at = |text: Option<&str>| [(base.path.clone(), text.map(str::to_string))];
    let change = memory_review::diff(&at(before), &at(after)).into_iter().next()?;
    Some(CrewWrite { kind: MEMORY.to_string(), added: change.added, removed: change.removed, ..base.clone() })
}

fn entry(p: &Play) -> Result<String, Failure> {
    kotlinx::encode(p, &JSON)
}

/// Each entry by its id, as JSON: where an id is given twice its last words, where it first stood.
fn entries(book: Option<&Playbook>) -> Result<Vec<(&str, String)>, Failure> {
    let mut out: Vec<(&str, String)> = Vec::new();
    for p in book.iter().flat_map(|b| &b.entries) {
        let words = entry(p)?;
        match out.iter_mut().find(|(id, _)| *id == p.id) {
            Some((_, was)) => *was = words,
            None => out.push((&p.id, words)),
        }
    }
    Ok(out)
}

/// `CrewReview.playbook(base, before, after)`: each entry whose words changed; none when none did.
///
/// # Errors
///
/// An entry that cannot be written, as Kotlin throws.
pub fn playbook(
    base: &CrewWrite,
    before: Option<&Playbook>,
    after: Option<&Playbook>,
) -> Result<Option<CrewWrite>, Failure> {
    let (was, now) = (entries(before)?, entries(after)?);
    let of = |all: &[(&str, String)], id: &str| all.iter().find(|(i, _)| *i == id).map(|(_, words)| words.clone());
    let new = now.iter().filter(|(id, _)| of(&was, id).is_none());
    let changed: Vec<EntryChange> = was
        .iter()
        .chain(new)
        .map(|(id, _)| EntryChange { id: (*id).to_string(), before: of(&was, id), after: of(&now, id) })
        .filter(|c| c.before != c.after)
        .collect();
    Ok((!changed.is_empty()).then(|| CrewWrite { kind: PLAYBOOK.to_string(), entries: changed, ..base.clone() }))
}

/// `CrewReview.file(base, before, after)`: a whole file's write; none when it did not change.
#[must_use]
pub fn file(base: &CrewWrite, before: Option<&str>, after: Option<&str>) -> Option<CrewWrite> {
    (before != after).then(|| CrewWrite {
        kind: FILE.to_string(),
        before: before.map(str::to_string),
        after: after.map(str::to_string),
        ..base.clone()
    })
}

/// `CrewReview.undoMemory(w, now)`: what it added gone, what it removed back, nothing else touched.
#[must_use]
pub fn undo_memory(w: &CrewWrite, now: Option<&str>) -> Option<String> {
    let change = MemoryChange { path: w.path.clone(), added: w.added.clone(), removed: w.removed.clone() };
    memory_review::revert(now, &change)
}

/// `CrewReview.undoPlaybook(w, now)`: each entry put back as it was, all or nothing.
///
/// # Errors
///
/// An entry changed since the write, which is never written over, or one that cannot be read: why, in words.
pub fn undo_playbook(w: &CrewWrite, now: &Playbook) -> Result<Playbook, String> {
    let told = |f: Failure| f.what;
    let here = entries(Some(now)).map_err(told)?;
    let as_left =
        |c: &&EntryChange| here.iter().find(|(id, _)| *id == c.id).map(|(_, words)| words) != c.after.as_ref();
    if let Some(c) = w.entries.iter().find(as_left) {
        return Err(format!("{} changed since this write: undo it by hand, or keep it.", c.id));
    }
    let mut left = now.entries.clone();
    for c in &w.entries {
        match c.before.as_deref().map(|b| kotlinx::decode::<Play>(b, &JSON).map_err(told)).transpose()? {
            None => left.retain(|p| p.id != c.id),
            Some(was) if c.after.is_none() => left.push(was),
            Some(was) => left.iter_mut().filter(|p| p.id == c.id).for_each(|p| *p = was.clone()),
        }
    }
    Ok(Playbook { entries: left, ..now.clone() })
}

/// `CrewReview.undoFile(w, now)`: the file as it was, only while it is still what the write left.
///
/// # Errors
///
/// It changed since: why, in words.
pub fn undo_file(w: &CrewWrite, now: Option<&str>) -> Result<Option<String>, String> {
    if now == w.after.as_deref() {
        Ok(w.before.clone())
    } else {
        Err(format!("{} changed since this write: keep it, or change it by hand.", w.path))
    }
}

/// `CrewReview.decide(all, n, state, why)`.
#[must_use]
pub fn decide(all: &[CrewWrite], n: i32, state: &str, why: &str) -> Vec<CrewWrite> {
    let mut all = all.to_vec();
    for w in all.iter_mut().filter(|w| w.n == n && w.pending()) {
        w.state = state.to_string();
        w.why = why.to_string();
    }
    all
}

/// `CrewReview.settle(all)`: the conversation's next run began: what still waits is kept, except a write whose task read
/// outside the app.
#[must_use]
pub fn settle(all: &[CrewWrite]) -> Vec<CrewWrite> {
    let mut all = all.to_vec();
    for w in all.iter_mut().filter(|w| w.pending() && !w.tainted()) {
        w.state = KEPT.to_string();
        w.why = "kept: the next run began".to_string();
    }
    all
}

fn grouped<'a>(
    all: impl Iterator<Item = &'a CrewWrite>,
    key: fn(&CrewWrite) -> &str,
) -> Vec<(String, Vec<&'a CrewWrite>)> {
    let mut out: Vec<(String, Vec<&CrewWrite>)> = Vec::new();
    for w in all {
        match out.iter_mut().find(|(k, _)| k == key(w)) {
            Some((_, ws)) => ws.push(w),
            None => out.push((key(w).to_string(), vec![w])),
        }
    }
    out
}

/// `CrewReview.keepRate(all)`: per role, how many were kept of those decided.
#[must_use]
pub fn keep_rate(all: &[CrewWrite]) -> Vec<(String, (usize, usize))> {
    grouped(all.iter().filter(|w| !w.pending()), |w| &w.role)
        .into_iter()
        .map(|(role, ws)| (role, (ws.iter().filter(|w| w.state == KEPT).count(), ws.len())))
        .collect()
}

/// `CrewReview.byTask(all)`: in the order the tasks wrote.
#[must_use]
pub fn by_task(all: &[CrewWrite]) -> Vec<(String, Vec<&CrewWrite>)> {
    grouped(all.iter(), |w| &w.task)
}
