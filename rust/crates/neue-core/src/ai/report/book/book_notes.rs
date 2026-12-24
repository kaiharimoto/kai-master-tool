//! `core/ai/report/book/BookNotes.kt`: the person's own marks in a guide, and the private review decisions kept in the
//! same file, `guides/<deck>.notes.json`.
//!
//! The file is a person's data. A mark or a decision this build cannot read is kept as it was and written back, and so
//! is everything else the file holds; a file that does not read at all is kept whole as its text.
//!
//! Parity lane: `guide-review`.

use super::guide_book::{self, Block, GuideBook};
use super::review_record::ReviewRecord;
use crate::ai::memory::ai_memory;
use crate::ai::take;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;

/// `BookNotes.NOTE_MAX`: the longest note kept.
const NOTE_MAX: usize = 2_000;

/// `BookNotes.JSON`.
const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

/// `BookNotes.markFields`.
const MARK_FIELDS: &[&str] = &["block", "highlight", "note", "at", "ticks", "got", "missed"];

kotlinx_class! {
    /// `BookNotes.Mark`, the keys this build knows of it.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Mark {
        /// The block marked.
        "block" => pub block: String,
        /// Whether it is highlighted.
        "highlight" => pub highlight: bool = false,
        /// The person's note.
        "note" => pub note: String = String::new(),
        /// When it was last changed.
        "at" => pub at: i64 = 0,
        /// The items ticked of a checklist.
        "ticks" => pub ticks: Vec<i32> = Vec::new(),
        /// The puzzle hands they had.
        "got" => pub got: Vec<i32> = Vec::new(),
        /// The puzzle hands they missed.
        "missed" => pub missed: Vec<i32> = Vec::new(),
    }
}

impl Mark {
    fn new(block: &str) -> Self {
        Self {
            block: block.to_string(),
            highlight: false,
            note: String::new(),
            at: 0,
            ticks: Vec::new(),
            got: Vec::new(),
            missed: Vec::new(),
        }
    }

    /// `empty`: nothing marked.
    #[must_use]
    pub(crate) fn empty(&self) -> bool {
        !self.highlight
            && kotlin::is_blank(&self.note)
            && self.ticks.is_empty()
            && self.got.is_empty()
            && self.missed.is_empty()
    }

    /// `graded(hand)`: whether the person had it, missed it, or did not say.
    #[must_use]
    pub fn graded(&self, hand: i32) -> Option<bool> {
        if self.got.contains(&hand) {
            Some(true)
        } else if self.missed.contains(&hand) {
            Some(false)
        } else {
            None
        }
    }
}

/// A mark with the keys a newer build put on it, written back before its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    /// The mark.
    pub mark: Mark,
    /// `extra`.
    pub(crate) extra: Object,
}

/// `BookNotes`.
#[derive(Debug, Clone, PartialEq)]
pub struct BookNotes {
    /// The file's version.
    pub version: i32,
    /// The marks.
    pub marks: Vec<Kept>,
    /// What would not read as a mark, or the whole text of a file that would not read.
    pub unread: Vec<Element>,
    /// The decisions, by a passage's key.
    pub reviews: Vec<(String, ReviewRecord)>,
    /// What the review covers.
    pub review_scope: String,
    /// A newer or damaged decision, never counted and never written over.
    pub unread_reviews: Vec<(String, Element)>,
    preserved: Object,
}

impl Default for BookNotes {
    fn default() -> Self {
        Self {
            version: 1,
            marks: Vec::new(),
            unread: Vec::new(),
            reviews: Vec::new(),
            review_scope: String::new(),
            unread_reviews: Vec::new(),
            preserved: Object::default(),
        }
    }
}

/// `list - item`: without the first of it.
fn without(list: &[i32], item: i32) -> Vec<i32> {
    let mut out = list.to_vec();
    if let Some(at) = out.iter().position(|x| *x == item) {
        out.remove(at);
    }
    out
}

impl BookNotes {
    /// `reviewStorageReadable`: whether the decisions could be read at all.
    #[must_use]
    pub fn review_storage_readable(&self) -> bool {
        self.preserved.get("reviews").is_none() && self.preserved.get("reviewScope").is_none()
    }

    /// `reviews[key]`.
    #[must_use]
    pub fn review(&self, key: &str) -> Option<&ReviewRecord> {
        self.reviews.iter().find(|(k, _)| k == key).map(|(_, r)| r)
    }

    /// `of(block)`.
    #[must_use]
    pub fn of(&self, block: &str) -> Option<&Mark> {
        self.marks.iter().map(|k| &k.mark).find(|m| m.block == block)
    }

    /// The mark on `block`, or a new one, changed by `change` and put last; one left with nothing is dropped.
    fn changed(&self, block: &str, at: i64, change: impl FnOnce(&mut Mark)) -> Self {
        let held = self.marks.iter().find(|k| k.mark.block == block).cloned();
        let mut kept = held.unwrap_or_else(|| Kept { mark: Mark::new(block), extra: Object::default() });
        change(&mut kept.mark);
        kept.mark.at = at;
        let mut next = self.clone();
        next.marks.retain(|k| k.mark.block != block);
        next.marks.push(kept);
        next.marks.retain(|k| !k.mark.empty());
        next
    }

    /// `highlight(block, on, at)`.
    #[must_use]
    pub fn highlight(&self, block: &str, on: bool, at: i64) -> Self {
        self.changed(block, at, |m| m.highlight = on)
    }

    /// `note(block, text, at)`: blank removes it.
    #[must_use]
    pub fn note(&self, block: &str, text: &str, at: i64) -> Self {
        self.changed(block, at, |m| m.note = take(kotlin::trim(text), NOTE_MAX))
    }

    /// `tick(block, item, on, at)`.
    #[must_use]
    pub fn tick(&self, block: &str, item: i32, on: bool, at: i64) -> Self {
        self.changed(block, at, |m| {
            if on {
                m.ticks.push(item);
            } else {
                m.ticks = without(&m.ticks, item);
            }
            m.ticks.sort_unstable();
            m.ticks.dedup();
        })
    }

    /// `grade(block, hand, got, at)`: had it, missed it, or not graded.
    #[must_use]
    pub fn grade(&self, block: &str, hand: i32, got: Option<bool>, at: i64) -> Self {
        self.changed(block, at, |m| {
            m.got = without(&m.got, hand);
            m.missed = without(&m.missed, hand);
            match got {
                Some(true) => m.got.push(hand),
                Some(false) => m.missed.push(hand),
                None => {}
            }
            m.got.sort_unstable();
            m.missed.sort_unstable();
        })
    }

    /// `remove(block)`.
    #[must_use]
    pub fn remove(&self, block: &str) -> Self {
        let mut next = self.clone();
        next.marks.retain(|k| k.mark.block != block);
        next
    }

    /// `onExport(book)`: whether a file made of `book`, as it leaves the app, has a highlight or a note to leave out. A mark
    /// on a part a rewrite took out is on no file, and a stepper's frame goes with its stepper.
    #[must_use]
    pub fn on_export(&self, book: &GuideBook) -> bool {
        let ids = guide_book::block_ids(book);
        let part = |m: &Mark| m.block.split_once("/frame/").map_or(m.block.as_str(), |(part, _)| part).to_string();
        let said = |m: &Mark| m.highlight || !kotlin::is_blank(&m.note);
        self.marks.iter().any(|k| said(&k.mark) && ids.contains(&part(&k.mark)))
    }

    /// `forExport(asked)`: what a guide saved as a file carries of the person's: their highlights and notes where they asked for
    /// them, and nothing else. What they ticked, and how they graded themselves, is not what the switch asks about.
    #[must_use]
    pub fn for_export(mut self, asked: bool) -> Self {
        if !asked {
            return Self::default();
        }
        for Kept { mark, .. } in &mut self.marks {
            (mark.ticks, mark.got, mark.missed) = (Vec::new(), Vec::new(), Vec::new());
        }
        self.marks.retain(|k| !k.mark.empty());
        self
    }

    /// `orphans(book)`: the marks on a block a rewrite took out. They wait, never dropped.
    #[must_use]
    pub fn orphans(&self, book: &GuideBook) -> Vec<&Mark> {
        let ids = guide_book::block_ids(book);
        self.marks.iter().map(|k| &k.mark).filter(|m| !ids.contains(&m.block)).collect()
    }
}

/// `BookNotes.path(deckId)`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("guides/{}.notes.json", ai_memory::safe_id(deck_id))
}

/// `BookNotes.write(n)`: the private file, whole.
///
/// # Errors
///
/// Where Kotlin throws: a decision under a key held by one this build could not read, a decision made over a ledger that
/// could not be read, and a kept number that is not finite.
pub fn write(n: &BookNotes) -> Result<String, Failure> {
    let mut marks: Vec<Element> = Vec::new();
    for k in &n.marks {
        let mut all = k.extra.clone();
        if let Element::Object(known) = k.mark.write(&JSON)? {
            known.entries().for_each(|(key, value)| all.put(key, value.clone()));
        }
        marks.push(Element::Object(all));
    }
    marks.extend(n.unread.iter().cloned());
    let mut root = n.preserved.clone();
    root.put("version", Element::literal(n.version.to_string()));
    root.put("marks", Element::Array(marks));
    if n.review_storage_readable() {
        if n.reviews.iter().any(|(k, _)| n.unread_reviews.iter().any(|(u, _)| u == k)) {
            return Err(Failure::new("A saved review needs a newer app or recovery."));
        }
        let mut entries = Object::default();
        for (key, record) in &n.reviews {
            entries.put(key.clone(), record.write(&JSON)?);
        }
        for (key, value) in &n.unread_reviews {
            entries.put(key.clone(), value.clone());
        }
        root.put("reviews", Element::Object(entries));
        root.put("reviewScope", Element::string(n.review_scope.clone()));
    } else if !n.reviews.is_empty() || !n.review_scope.is_empty() {
        return Err(Failure::new("The saved review ledger cannot be read."));
    }
    json::write_pretty(&Element::Object(root)).map_err(|e| Failure::new(e.to_string()))
}

/// `(root[key] as? JsonArray)`, one value alone as a list of it, and nothing for none or a null.
pub(crate) fn as_list(value: Option<&Element>) -> Vec<Element> {
    match value {
        None | Some(Element::Null) => Vec::new(),
        Some(Element::Array(items)) => items.clone(),
        Some(other) => vec![other.clone()],
    }
}

/// `BookNotes.read(text)`: read forgivingly, a mark and a decision at a time.
#[must_use]
pub fn read(text: Option<&str>) -> BookNotes {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return BookNotes::default() };
    let Ok(Element::Object(root)) = json::parse_strict(text) else {
        return BookNotes { unread: vec![Element::string(text)], ..BookNotes::default() };
    };
    let mut out =
        BookNotes { version: root.get("version").and_then(Element::int_or_null).unwrap_or(1), ..BookNotes::default() };
    for e in as_list(root.get("marks")) {
        match (kotlinx::from_tree::<Mark>(&e, &JSON), &e) {
            (Ok(mark), Element::Object(o)) => {
                let mut extra = Object::default();
                o.entries().filter(|(k, _)| !MARK_FIELDS.contains(k)).for_each(|(k, v)| extra.put(k, v.clone()));
                out.marks.push(Kept { mark, extra });
            }
            _ => out.unread.push(e),
        }
    }
    let (entries, scope) = (root.get("reviews"), root.get("reviewScope"));
    let readable = matches!(entries, None | Some(Element::Object(_)))
        && matches!(scope, None | Some(Element::Primitive { is_string: true, .. }));
    let taken: &[&str] = if readable { &["version", "marks", "reviews", "reviewScope"] } else { &["version", "marks"] };
    root.entries().filter(|(k, _)| !taken.contains(k)).for_each(|(k, v)| out.preserved.put(k, v.clone()));
    if !readable {
        return out;
    }
    if let Some(Element::Object(entries)) = entries {
        for (key, value) in entries.entries() {
            // Strict: a newer field could change what a decision means, so the whole entry is kept instead.
            match kotlinx::from_tree::<ReviewRecord>(value, &Config::DEFAULT) {
                Ok(r) if !kotlin::is_blank(key) && !kotlin::is_blank(&r.revision) && r.at >= 0 => {
                    out.reviews.push((key.to_string(), r));
                }
                _ => out.unread_reviews.push((key.to_string(), value.clone())),
            }
        }
    }
    out.review_scope = scope.and_then(Element::content).unwrap_or_default().to_string();
    out
}

/// Where a block stands in the book, what it is called, and a checklist's items.
struct Place {
    id: String,
    shown: String,
    items: Option<usize>,
}

/// `BookNotes.words(notes, book, chapter)`: the person's marks as Ai reads them; empty when there are none.
#[must_use]
pub fn words(notes: &BookNotes, book: &GuideBook, chapter: Option<&str>) -> String {
    let mut places: Vec<Place> = Vec::new();
    for c in book.chapters.iter().filter(|c| chapter.is_none_or(|id| c.id == id)) {
        for s in &c.sections {
            for b in &s.blocks.0 {
                let what = match b {
                    Block::Text(t) => {
                        let first = take(&t.text, 80);
                        let more = if kotlin::length(&first) == 80 { "\u{2026}" } else { "" };
                        format!("\u{201c}{first}{more}\u{201d}")
                    }
                    other => other.class_name().to_string(),
                };
                let items = match b {
                    Block::Checklist(b) => Some(b.items.len()),
                    // A map keeps an earlier block's count under an id used again.
                    _ => places.iter().find(|p| p.id == b.id()).and_then(|p| p.items),
                };
                places.retain(|p| p.id != b.id());
                places.push(Place { id: b.id(), shown: format!("{} \u{203a} {}, {what}", c.title, s.title), items });
            }
        }
    }
    let place = |m: &Mark| places.iter().find(|p| p.id == m.block);
    let shown: Vec<(&Mark, &Place)> = notes.marks.iter().filter_map(|k| place(&k.mark).map(|p| (&k.mark, p))).collect();
    let lost = if chapter.is_none() { notes.orphans(book) } else { Vec::new() };
    if shown.is_empty() && lost.is_empty() {
        return String::new();
    }
    let mut out = "The person's own marks in the reader (theirs alone: read them, never write them):".to_string();
    for (m, p) in shown {
        out.push_str(&format!("\n- {}:", p.shown));
        if m.highlight {
            out.push_str(" highlighted.");
        }
        if !m.ticks.is_empty() {
            let of = p.items.map(|n| format!(" of {n}")).unwrap_or_default();
            out.push_str(&format!(" ticked {}{of}.", m.ticks.len()));
        }
        if !m.got.is_empty() || !m.missed.is_empty() {
            out.push_str(&format!(" puzzle hands: had {}, missed {}", m.got.len(), m.missed.len()));
            if !m.missed.is_empty() {
                let hands: Vec<String> = m.missed.iter().map(|h| h.wrapping_add(1).to_string()).collect();
                out.push_str(&format!(" (hand {} missed: worth teaching again)", hands.join(", ")));
            }
            out.push('.');
        }
        if !kotlin::is_blank(&m.note) {
            out.push_str(&format!(" Their note: {}", m.note));
        }
    }
    if !lost.is_empty() {
        let are = if lost.len() == 1 { " mark is" } else { " marks are" };
        out.push_str(&format!("\n{}{are} on parts a rewrite took out", lost.len()));
        for m in lost.iter().filter(|m| !kotlin::is_blank(&m.note)) {
            out.push_str(&format!("\n- Their note: {}", m.note));
        }
    }
    out
}
