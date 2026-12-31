//! What a chapter of the guide was before Ai wrote over it or took it out (`docs/IMPROVEMENTS.md` 17): the way back from a bad rewrite, which
//! ended with the review of the run that made it. A few versions of each chapter, `chapters/<deck>.json`, beside the book and never in
//! it: the older app reads the book whole. Not Kotlin's.
//!
//! What the person writes by hand is not kept here: the reader has their own undo. What they wrote before Ai wrote over it is.

use std::collections::BTreeMap;

use super::guide_book::{self, Chapter, GuideBook};
use super::guide_pages;
use crate::ai::memory::ai_memory;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// The shape's version. One written by a later app is read by nobody here, and never written over.
const VERSION: i32 = 1;
/// The folder under `<data>/ai/`.
pub(crate) const FOLDER: &str = "chapters";
/// So many versions of a chapter are kept.
pub(crate) const MOST: usize = 5;
/// Small mends within so long of the last version kept are one with it: ten of them would push out what is worth keeping.
const TOGETHER: i64 = 60 * 60 * 1_000;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// A chapter as it was.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Was {
        /// The chapter's id.
        "chapter" => pub chapter: String,
        /// When it was written over.
        "at" => pub at: i64,
        /// The action that wrote over it.
        "by" => pub by: String = String::new(),
        /// The chapter.
        "text" => pub text: Chapter,
    }
}

kotlinx_class! {
    /// A deck's chapters as they were, each by a name of its own, so that two devices' lists join.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChapterPast {
        /// [`VERSION`].
        "version" => pub version: i32 = VERSION,
        /// By `<chapter>@<when>`.
        "kept" => pub kept: BTreeMap<String, Was> = BTreeMap::new(),
    }
}

impl Default for ChapterPast {
    fn default() -> Self {
        Self { version: VERSION, kept: BTreeMap::new() }
    }
}

/// `ai/chapters/<deck>.json`, under `<data>/ai/`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("{FOLDER}/{}.json", ai_memory::safe_id(deck_id))
}

/// What is kept; none where it does not read or a later app wrote it, and then nothing is written over it.
#[must_use]
pub fn read(text: Option<&str>) -> Option<ChapterPast> {
    let Some(text) = text.filter(|t| !crate::kotlin::is_blank(t)) else { return Some(ChapterPast::default()) };
    kotlinx::decode::<ChapterPast>(text, &JSON).ok().filter(|p| p.version <= VERSION)
}

/// The text to keep.
///
/// # Errors
///
/// A block kept as it was that cannot be written.
pub fn write(past: &ChapterPast) -> Result<String, Failure> {
    kotlinx::encode(past, &JSON)
}

/// The versions of the chapter `id`, the newest first.
#[must_use]
pub fn versions<'a>(past: &'a ChapterPast, id: &str) -> Vec<&'a Was> {
    let mut out: Vec<&Was> = past.kept.values().filter(|w| w.chapter == id).collect();
    out.sort_by_key(|w| std::cmp::Reverse(w.at));
    out
}

/// `past` with every written chapter of `before` that `after` has otherwise or not at all. A rewrite, a removal and a chapter put back are
/// each a version; smaller edits are one with the last version of the same hour.
#[must_use]
pub fn remember(past: &ChapterPast, (before, after): (&GuideBook, &GuideBook), by: &str, now: i64) -> ChapterPast {
    let mut next = past.clone();
    let whole = ["write_chapter", "remove_chapter", "restore_chapter"].contains(&by);
    let print = |c: &Chapter| guide_pages::stamp(c).ok();
    for was in before.chapters.iter().filter(|c| c.written() && !c.id.is_empty()) {
        let now_is = after.chapters.iter().find(|c| c.id == was.id);
        if now_is.is_some_and(|c| print(c) == print(was)) {
            continue;
        }
        let last = versions(&next, &was.id).first().map(|w| w.at);
        if !whole && last.is_some_and(|at| now.saturating_sub(at) < TOGETHER) {
            continue;
        }
        // Later than the last, though the computer's clock was set back.
        let at = last.map_or(now, |last| now.max(last.saturating_add(1)));
        let one = Was { chapter: was.id.clone(), at, by: by.to_string(), text: was.clone() };
        next.kept.insert(format!("{}@{at}", was.id), one);
        let old: Vec<i64> = versions(&next, &was.id).iter().skip(MOST).map(|w| w.at).collect();
        next.kept.retain(|_, w| w.chapter != was.id || !old.contains(&w.at));
    }
    next
}

/// `book` with the chapter `was` in the place of the one there now, or, where it was taken out, behind the others.
#[must_use]
pub(crate) fn put_back(book: &GuideBook, was: &Was, now: i64) -> GuideBook {
    let mut next = book.clone();
    if let Some(place) = next.chapters.iter_mut().find(|c| c.id == was.chapter) {
        *place = was.text.clone();
    } else {
        let last = next.chapters.iter().rposition(|c| !guide_book::VIEWS.contains(&c.id.as_str()));
        next.chapters.insert(last.map_or(next.chapters.len(), |at| at + 1), was.text.clone());
    }
    next.updated_at = now;
    next.with_ids()
}
