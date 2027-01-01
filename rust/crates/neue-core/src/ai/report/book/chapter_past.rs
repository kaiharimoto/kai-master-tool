//! What a chapter of the guide was before Ai wrote over it or took it out (`docs/IMPROVEMENTS.md` 17): the way back from a bad rewrite, which
//! ended with the review of the run that made it. A few versions of each chapter, `brain/<deck>/chapters.json`, never in
//! the book: the older app reads that whole. Not Kotlin's. They stay on the device where the chapter was written over: no sync takes them, and by the
//! same rule no backup. They stand in the deck's brain because every app since 1.3 keeps what it does not know there at home, and an older one put back
//! on this computer would send a folder of their own to every device.
//!
//! What the person writes by hand is not kept here: the reader has their own undo. What they wrote before Ai wrote over it is. And
//! what a review took back is kept no longer ([`taken_back`], [`undone`]): it would come back unasked, by a run that knows nothing of it.

use std::collections::BTreeMap;

use super::guide_book::{self, Chapter, GuideBook};
use super::guide_pages;
use super::own_words;
use crate::ai::brain::sleep::sleep;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// The shape's version. One written by a later app is read by nobody here, and never written over.
const VERSION: i32 = 1;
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
    /// A deck's chapters as they were, on this device alone: another's list would bring back what a review took back here.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ChapterPast {
        /// [`VERSION`].
        "version" => pub version: i32 = VERSION,
        /// By `<chapter>@<when>`.
        "kept" => pub kept: BTreeMap<String, Was> = BTreeMap::new(),
        /// The stamp of each chapter as Ai last left it: what reads otherwise since was written by somebody else.
        "left" => pub left: BTreeMap<String, String> = BTreeMap::new(),
    }
}

impl Default for ChapterPast {
    fn default() -> Self {
        Self { version: VERSION, kept: BTreeMap::new(), left: BTreeMap::new() }
    }
}

/// `ai/brain/<deck>/chapters.json`, under `<data>/ai/`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("{}/chapters.json", sleep::dir(deck_id))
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
/// each a version; smaller edits are one with the last version of the same hour, unless somebody else wrote in between.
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
        let own = past.left.get(&was.id).is_some_and(|left| print(was).as_ref() == Some(left));
        if !whole && own && last.is_some_and(|at| now.saturating_sub(at) < TOGETHER) {
            continue;
        }
        // Later than the last and than the book it was in, though the computer's clock was set back.
        let at = now.max(before.updated_at.saturating_add(1)).max(last.map_or(i64::MIN, |last| last.saturating_add(1)));
        let one = Was { chapter: was.id.clone(), at, by: by.to_string(), text: was.clone() };
        next.kept.insert(format!("{}@{at}", was.id), one);
        let old: Vec<i64> = versions(&next, &was.id).iter().skip(MOST).map(|w| w.at).collect();
        next.kept.retain(|_, w| w.chapter != was.id || !old.contains(&w.at));
    }
    for is in &after.chapters {
        let was = before.chapters.iter().find(|c| c.id == is.id).and_then(print);
        if let Some(stamp) = print(is).filter(|stamp| Some(stamp) != was.as_ref()) {
            next.left.insert(is.id.clone(), stamp);
        }
    }
    // Asked only beside a version: without one the next change keeps what was there whoever wrote it.
    let ChapterPast { kept, left, .. } = &mut next;
    left.retain(|id, _| kept.values().any(|w| w.chapter == *id));
    next
}

/// `past` once a review put chapters of `now` back to what `back` has: without what they were in between, since the book was as it
/// `was` before the run under review. What stood before that run stays.
#[must_use]
pub fn taken_back(past: &ChapterPast, was: Option<&GuideBook>, (now, back): (&GuideBook, &GuideBook)) -> ChapterPast {
    let print =
        |book: &GuideBook, id: &str| book.chapters.iter().find(|c| c.id == id).and_then(|c| guide_pages::stamp(c).ok());
    let since = was.map_or(i64::MIN, |was| was.updated_at);
    let mut next = past.clone();
    next.kept.retain(|_, w| {
        let id = w.chapter.as_str();
        let stood =
            || was.and_then(|was| print(was, id)).is_some_and(|stood| guide_pages::stamp(&w.text).ok() == Some(stood));
        print(now, id) == print(back, id) || w.at <= since || stood()
    });
    next
}

/// `past` once one write of a swarm's was taken back: without what it had written, by the chapter's id and its whole text.
#[must_use]
pub fn undone(past: &ChapterPast, wrote: &[(&str, &str)]) -> ChapterPast {
    let mut next = past.clone();
    next.kept.retain(|_, w| {
        let mut of = wrote.iter().filter(|(id, _)| *id == w.chapter);
        !of.any(|(_, text)| guide_book::text_of(&w.text).is_ok_and(|own| own == *text))
    });
    next
}

/// What differs between a version and the chapter as it stands, none where it was taken out: the texts that would come back with it, and those that
/// would go.
#[must_use]
pub fn differs(was: &Chapter, now: Option<&Chapter>) -> (Vec<String>, Vec<String>) {
    let of = |c: &Chapter| {
        let mut all = guide_book::tree(c).map(|tree| own_words::texts(&tree)).unwrap_or_default();
        all.retain(|text| !crate::kotlin::is_blank(text));
        all
    };
    let (was, now) = (of(was), now.map(of).unwrap_or_default());
    let only = |these: &[String], those: &[String]| these.iter().filter(|t| !those.contains(t)).cloned().collect();
    (only(&was, &now), only(&now, &was))
}

/// `book` with the chapter `was` in the place of the one there now, or, where it was taken out, behind the others.
#[must_use]
pub fn put_back(book: &GuideBook, was: &Was, now: i64) -> GuideBook {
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
