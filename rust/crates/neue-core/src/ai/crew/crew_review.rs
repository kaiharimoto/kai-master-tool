//! `core/ai/crew/CrewReview.kt`: each write a crew's agents made to what they claimed, with its undo, kept as it was made
//! (`crews/<conversation>/wrote.json`) until the person keeps or undoes it. A write whose task read outside the app waits
//! for the person's own Keep, however many runs begin.
//!
//! Parity lane: `crew-review`.

use super::crew_log;
use crate::ai::memory::ai_memory::safe_id;
use crate::ai::memory::memory_review::{self, MemoryChange};
use crate::ai::playbook::playbook::{Confidence, Play, Playbook};
use crate::ai::report::book::guide_book::{self, Chapter, GuideBook};
use crate::ai::web::one_line;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;

/// `CrewWrite.MEMORY`.
pub const MEMORY: &str = "memory";
/// `CrewWrite.PLAYBOOK`.
pub const PLAYBOOK: &str = "playbook";
/// `CrewWrite.FILE`.
pub const FILE: &str = "file";
/// `CrewWrite.BOOK`: a deck's guide book, chapter by chapter.
pub const BOOK: &str = "book";
/// `CrewWrite.PENDING`.
pub const PENDING: &str = "pending";
/// `CrewWrite.KEPT`.
pub const KEPT: &str = "kept";
/// `CrewWrite.UNDONE`.
pub const UNDONE: &str = "undone";

kotlinx_class! {
    /// `CrewWrite.EntryChange`: a playbook's entry, or a book's chapter, before and after, as JSON; none where it was not there.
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
        /// [`MEMORY`], [`PLAYBOOK`], [`FILE`] or [`BOOK`].
        "kind" => pub kind: String,
        /// A memory file's entries added.
        "added" => pub added: Vec<String> = Vec::new(),
        /// And removed.
        "removed" => pub removed: Vec<String> = Vec::new(),
        /// A playbook's entries changed, or a book's chapters and parts of its front.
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
    /// Whether Claude decided it, for the person: its `why` begins with Claude's name. A No of the person's own says nothing there, and neither
    /// does an undo of Claude's from before B1800.
    #[must_use]
    pub fn by_claude(&self) -> bool {
        !self.pending() && self.why.starts_with("Claude")
    }

    /// Why Claude decided it so, in its own words: what its `why` ends with in quotation marks, and in those, on one line, with its commas and
    /// apostrophes. Empty where it gave no reason.
    #[must_use]
    pub fn claudes_reason(&self) -> String {
        let own = self.by_claude().then_some(self.why.as_str());
        let said = own
            .and_then(|why| why.rsplit_once(" \u{2014} \u{201c}"))
            .and_then(|(_, said)| said.strip_suffix('\u{201d}'));
        let said = said.map(|said| one_line::flat(said, one_line::MAX).replace(['"', '\u{201c}', '\u{201d}'], ""));
        said.filter(|said| !said.is_empty()).map(|said| format!("\u{201c}{said}\u{201d}")).unwrap_or_default()
    }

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
    readable(text).unwrap_or_default()
}

/// `CrewReview.readable(text)`: [`read`], telling one that does not read (none) from an empty one.
#[must_use]
pub fn readable(text: Option<&str>) -> Option<Vec<CrewWrite>> {
    text.filter(|t| !kotlin::is_blank(t)).map_or_else(|| Some(Vec::new()), |t| kotlinx::decode(t, &JSON).ok())
}

/// `CrewReview.left(text)`: what stays of the record once its conversation is deleted: the writes that read outside and wait for
/// the person's Keep, which stand in Ai's knowledge still; none when there is none. One that does not read stays as it is.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn left(text: Option<&str>) -> Result<Option<String>, Failure> {
    let Some(all) = readable(text) else { return Ok(text.map(str::to_string)) };
    let waiting: Vec<CrewWrite> = all.into_iter().filter(|w| w.pending() && w.tainted()).collect();
    if waiting.is_empty() { Ok(None) } else { write(&waiting).map(Some) }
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

/// What an entry of a [`BOOK`] that is no chapter begins with: a part of the front, the chapters' order, or the book itself.
pub(crate) const FRONT: &str = "@";
pub(crate) const ORDER: &str = "@chapters";
pub(crate) const WHOLE: &str = "@book";

/// Stamps of every write, which say nothing of what it wrote.
const STAMPS: [&str; 3] = ["chapters", "updatedAt", "notesHash"];

type Said = Vec<(String, String)>;

fn at<'a>(of: &'a Said, id: &str) -> Option<&'a String> {
    of.iter().find(|(i, _)| i == id).map(|(_, words)| words)
}

/// The chapters by id, each as JSON.
fn chapters_of(book: Option<&GuideBook>) -> Result<Said, Failure> {
    let words = |c: &Chapter| Ok((c.id.clone(), kotlinx::encode(c, &guide_book::JSON)?));
    book.iter().flat_map(|b| &b.chapters).map(words).collect()
}

/// The front, part by part: everything but the chapters and the stamps.
fn front(book: Option<&GuideBook>) -> Result<Said, Failure> {
    let Some(Element::Object(all)) = book.map(|b| b.write(&guide_book::JSON)).transpose()? else {
        return Ok(Vec::new());
    };
    let parts = all.entries().filter(|(k, _)| !STAMPS.contains(k));
    Ok(parts.map(|(k, v)| (format!("{FRONT}{k}"), json::to_text(v))).collect())
}

fn ids(of: &Said) -> String {
    json::to_text(&Element::Array(of.iter().map(|(id, _)| Element::string(id)).collect()))
}

pub(crate) fn listed(text: Option<&str>) -> Option<Vec<String>> {
    let Some(text) = text else { return Some(Vec::new()) };
    let Ok(Element::Array(ids)) = json::parse_strict(text) else { return None };
    ids.iter().map(|id| id.content().map(str::to_string)).collect()
}

/// `CrewReview.book(base, before, after)`: each chapter whose words changed, each part of the front that did, and the
/// chapters' order where the list is another; none when nothing did. A book that cannot be read is kept whole.
///
/// # Errors
///
/// A block kept as it was that holds a number kotlinx cannot write.
pub fn book(base: &CrewWrite, before: Option<&str>, after: Option<&str>) -> Result<Option<CrewWrite>, Failure> {
    if before == after {
        return Ok(None);
    }
    let read = |text| guide_book::read(text).map(|b| b.with_ids());
    let was = read(before);
    let Some(now) = read(after).filter(|_| was.is_some() || before.is_none_or(kotlin::is_blank)) else {
        return Ok(file(base, before, after));
    };
    let (b, a) = (chapters_of(was.as_ref())?, chapters_of(Some(&now))?);
    if b.iter().chain(&a).any(|(id, _)| id.starts_with(FRONT)) {
        return Ok(file(base, before, after));
    }
    let change = |id: &str, before: Option<&String>, after: Option<&String>| EntryChange {
        id: id.to_string(),
        before: before.cloned(),
        after: after.cloned(),
    };
    let changed = |was: &Said, now: &Said| -> Vec<EntryChange> {
        let all = was.iter().chain(now.iter().filter(|(id, _)| at(was, id).is_none()));
        all.map(|(id, _)| change(id, at(was, id), at(now, id))).filter(|c| c.after != c.before).collect()
    };
    let mut entries = Vec::new();
    if was.is_none() {
        entries.push(change(WHOLE, None, Some(&"new".to_string())));
    }
    entries.extend(changed(&front(was.as_ref())?, &front(Some(&now))?));
    if !b.iter().map(|(id, _)| id).eq(a.iter().map(|(id, _)| id)) {
        entries.push(change(ORDER, Some(&ids(&b)), Some(&ids(&a))));
    }
    entries.extend(changed(&b, &a));
    Ok((!entries.is_empty()).then(|| CrewWrite { kind: BOOK.to_string(), entries, ..base.clone() }))
}

/// `CrewReview.after(w, other)`: whether a later write to the same file must be decided before `w`: a book's only where
/// they changed one chapter or part, and (B1448) a playbook's only where they changed one entry. A check of what `w` wrote is taken back
/// with it, and stands in no way.
#[must_use]
pub fn after(w: &CrewWrite, other: &CrewWrite) -> bool {
    if !other.pending() || other.path != w.path || other.n <= w.n {
        return false;
    }
    if w.kind == PLAYBOOK && other.kind == PLAYBOOK {
        let its = |c: &EntryChange| w.entries.iter().find(|own| own.id == c.id);
        return other.entries.iter().any(|c| its(c).is_some_and(|own| !proves(c) || proves(own)));
    }
    if w.kind != BOOK || other.kind != BOOK {
        return true;
    }
    other.entries.iter().any(|o| o.id != ORDER && w.entries.iter().any(|c| c.id == o.id))
}

/// Why a write is not taken back yet ([`is_under`]).
pub const LATER: &str = "A later write to the same place waits: decide it first.";

/// Whether `w` can be taken back only once a later one of `all` was decided ([`after`]). Entries that were only added after reading outside are taken
/// out by themselves, whatever was added after them: a no to one waits for no other, but for one that put something in their place ([`rewritten`]).
#[must_use]
pub fn is_under(w: &CrewWrite, all: &[CrewWrite]) -> bool {
    let alone = w.tainted()
        && match w.kind.as_str() {
            MEMORY => w.removed.is_empty(),
            PLAYBOOK => w.entries.iter().all(|e| e.before.is_none()),
            _ => false,
        };
    all.iter().any(|other| !alone && after(w, other) || rewritten(w, other))
}

/// Whether `other`, of whatever run, waits and took out an entry that `w` had put in: taken back first, `w` would find nothing to take out, and what
/// was refused would come back with `other`.
#[must_use]
pub fn rewritten(w: &CrewWrite, other: &CrewWrite) -> bool {
    let replaced = || w.added.iter().any(|entry| other.removed.contains(entry));
    other.pending() && (&other.kind, &other.path) == (&w.kind, &w.path) && w.kind == MEMORY && replaced()
}

/// Whether `a` and `b` are one entry and say the same, but for what a check of the app's own set or let go: that, the confidence that comes
/// with it, and the time.
fn same_but_for_a_check(a: &Play, b: &Play) -> bool {
    let checked = |p: &Play| p.check.is_some() && p.confidence == Confidence::Verified;
    let words = |p: &Play| Play { check: None, updated_at: 0, confidence: a.confidence, ..p.clone() };
    words(a) == words(b) && (a.confidence == b.confidence || checked(a) || checked(b))
}

pub(super) fn play(words: Option<&str>) -> Option<Play> {
    kotlinx::decode::<Play>(words?, &JSON).ok()
}

/// Whether a change of a playbook's entry only proves it, or lets its proof go.
pub(super) fn proves(c: &EntryChange) -> bool {
    let sides = play(c.before.as_deref()).zip(play(c.after.as_deref()));
    sides.is_some_and(|(was, is)| was.check != is.check && same_but_for_a_check(&was, &is))
}

/// `CrewReview.chapters(w)`: what a write changed of a book, its chapters by title.
#[must_use]
pub fn chapters(w: &CrewWrite) -> Vec<String> {
    let said = |c: &EntryChange| {
        let words = c.after.as_deref().or(c.before.as_deref());
        let read = words.and_then(|t| kotlinx::decode::<Chapter>(t, &guide_book::JSON).ok());
        // The title is a model's word: quoted as one field, so it is never read as the app's.
        let title = one_line::quoted(&read.map_or_else(|| c.id.clone(), |c| c.title), one_line::MAX);
        match (&c.before, &c.after) {
            (None, _) => format!("{title} added"),
            (_, None) => format!("{title} removed"),
            _ => title,
        }
    };
    w.entries.iter().filter(|c| !c.id.starts_with(FRONT)).map(said).collect()
}

const UNREADABLE: &str = "The guide book could not be read; nothing was undone.";

/// `CrewReview.undoBook(w, now, at)`: the book with each chapter and part of the front put back as it was, only where it
/// still reads as the write left it, everything else in the file left as it is; none when no book was there before and
/// nothing else is in it now.
///
/// # Errors
///
/// What it wrote changed since, or the file cannot be read: why, in words.
pub fn undo_book(w: &CrewWrite, now: Option<&str>, stamp: i64) -> Result<Option<String>, String> {
    let unreadable = || UNREADABLE.to_string();
    let Some(Ok(Element::Object(root))) = now.map(json::parse_strict) else { return Err(unreadable()) };
    let book = guide_book::read(now).ok_or_else(unreadable)?.with_ids();
    let raw: &[Element] = match root.get("chapters") {
        Some(Element::Array(raw)) => raw,
        _ => &[],
    };
    if raw.len() != book.chapters.len() {
        return Err(unreadable());
    }
    let said = chapters_of(Some(&book)).map_err(|_| unreadable())?;
    let fronts = front(Some(&book)).map_err(|_| unreadable())?;
    let of_front = |c: &&EntryChange| c.id.starts_with(FRONT);
    let changes: Vec<&EntryChange> = w.entries.iter().filter(|c| c.id != WHOLE && c.id != ORDER).collect();
    let stands = |c: &EntryChange| at(if of_front(&c) { &fronts } else { &said }, &c.id) == c.after.as_ref();
    if let Some(c) = changes.iter().find(|c| !stands(c)) {
        let title = || book.chapters.iter().find(|x| x.id == c.id).map_or(&c.id, |x| &x.title);
        let what = if of_front(c) { "The guide's front".into() } else { one_line::quoted(title(), one_line::MAX) };
        return Err(format!("{what} changed since this write: undo it by hand, or keep it."));
    }
    let order = w.entries.iter().find(|c| c.id == ORDER);
    let old = listed(order.and_then(|c| c.before.as_deref())).ok_or_else(unreadable)?;
    let new = listed(order.and_then(|c| c.after.as_deref())).ok_or_else(unreadable)?;
    // The chapters both lists hold, in the order this write gave them: a move is undone only while they stand so.
    let stand: Vec<&String> = book.chapters.iter().map(|c| &c.id).collect();
    let held: Vec<&String> = stand.iter().copied().filter(|id| old.contains(id) && new.contains(id)).collect();
    let back: Vec<&String> = old.iter().filter(|id| held.contains(id)).collect();
    let given: Vec<&String> = new.iter().filter(|id| held.contains(id)).collect();
    let moved = back != given;
    if moved && held != given {
        return Err(
            "The guide's chapters were put in another order since this write: undo it by hand, or keep it.".to_string()
        );
    }

    let mut out: Vec<(&String, Element)> = Vec::new();
    let mut places = back.iter().copied();
    for id in &stand {
        let id = if moved && held.contains(id) { places.next().ok_or_else(unreadable)? } else { id };
        let place = stand.iter().position(|s| *s == id).ok_or_else(unreadable)?;
        out.push((id, raw[place].clone()));
    }
    let parsed = |text: &str| json::parse_strict(text).map_err(|_| unreadable());
    for c in changes.iter().filter(|c| !of_front(c)) {
        let here = out.iter().position(|(id, _)| **id == c.id);
        match (c.before.as_deref().map(parsed).transpose()?, here) {
            (None, Some(i)) => drop(out.remove(i)),
            (None, None) => {}
            (Some(was), Some(i)) => out[i].1 = was,
            (Some(was), None) => {
                // After the nearest chapter that stood before it and still does.
                let stood = old.iter().position(|id| *id == c.id).unwrap_or(0);
                let behind = old[..stood].iter().rev().find_map(|o| out.iter().position(|(id, _)| *id == o));
                out.insert(behind.map_or(0, |i| i + 1), (&c.id, was));
            }
        }
    }
    let begun = w.entries.iter().any(|c| c.id == WHOLE);
    let mut gone: Vec<&str> = Vec::new();
    let mut put: Vec<(&str, Element)> = Vec::new();
    for c in changes.iter().filter(|c| of_front(c)) {
        let key = c.id.strip_prefix(FRONT).unwrap_or(&c.id);
        match &c.before {
            Some(was) => put.push((key, parsed(was)?)),
            // A book others have written in since keeps the name it was begun under.
            None if begun && key == "title" => {}
            None => gone.push(key),
        }
    }
    let mut fields = Object::default();
    for (k, v) in root.entries().filter(|(k, _)| !gone.contains(k)) {
        fields.put(k, v.clone());
    }
    for (k, v) in put {
        fields.put(k, v);
    }
    if begun && out.is_empty() && fields.keys().all(|k| STAMPS.contains(&k) || k == "title") {
        return Ok(None);
    }
    fields.put("chapters", Element::Array(out.into_iter().map(|(_, c)| c).collect()));
    fields.put("updatedAt", Element::literal(stamp.max(book.updated_at.wrapping_add(1)).to_string()));
    let text = json::to_text(&Element::Object(fields));
    if guide_book::read(Some(&text)).is_none() { Err(unreadable()) } else { Ok(Some(text)) }
}

/// `CrewReview.undoMemory(w, now)`: what it added gone, what it removed back, nothing else touched.
#[must_use]
pub fn undo_memory(w: &CrewWrite, now: Option<&str>) -> Option<String> {
    let change = MemoryChange { path: w.path.clone(), added: w.added.clone(), removed: w.removed.clone() };
    memory_review::revert(now, &change)
}

/// `CrewReview.undoPlaybook(w, now)`: each entry put back as it was, all or nothing. A check that only proved since what the write left goes with
/// it (B1448).
///
/// # Errors
///
/// An entry changed since the write, which is never written over, or one that cannot be read: why, in words.
pub fn undo_playbook(w: &CrewWrite, now: &Playbook) -> Result<Playbook, String> {
    let told = |f: Failure| f.what;
    let here = entries(Some(now)).map_err(told)?;
    let changed = |c: &&EntryChange| {
        let stands = here.iter().find(|(id, _)| *id == c.id).map(|(_, words)| words);
        let proven = || {
            let both = play(stands.map(String::as_str)).zip(play(c.after.as_deref()));
            !proves(c) && both.is_some_and(|(is, left)| same_but_for_a_check(&is, &left))
        };
        stands != c.after.as_ref() && !proven()
    };
    if let Some(c) = w.entries.iter().find(changed) {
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
    // What the app kept by itself nobody has weighed.
    grouped(all.iter().filter(|w| !w.pending() && !super::proven_alone::proved(w)), |w| &w.role)
        .into_iter()
        .map(|(role, ws)| (role, (ws.iter().filter(|w| w.state == KEPT).count(), ws.len())))
        .collect()
}

/// `CrewReview.byTask(all)`: in the order the tasks wrote.
#[must_use]
pub fn by_task(all: &[CrewWrite]) -> Vec<(String, Vec<&CrewWrite>)> {
    grouped(all.iter(), |w| &w.task)
}
