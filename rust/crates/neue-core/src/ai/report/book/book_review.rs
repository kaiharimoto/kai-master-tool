//! `BookReview`, in `core/ai/report/book/BookWriter.kt`: what a run changed in the reader's guide, told and undone a
//! chapter at a time. Undoing puts one entry back from the text the run found, over what the file holds now, so a
//! chapter another hand wrote meanwhile stays.
//!
//! Parity lane: `guide-writer`.

use super::book_prose;
use super::guide_book::{self, Chapter, GuideBook};
use super::guide_over;
use crate::ai::report::reader_guide;
use crate::kotlin;
use crate::kotlinx::{Failure, Map, Typed};

/// `BookReview.FRONT`.
const FRONT: &str = "Guide cover";
/// `BookReview.HOME`.
const HOME: &str = "Guide home design";
/// `BookReview.NAMES`.
const NAMES: &str = "Card aliases and archetypes";
/// `BookReview.STYLE`.
const STYLE: &str = "Guide writing style";

/// `BookReview.Change`: one entry's words, the chapter it is, none for the front, and whether it is listed as added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Its words.
    pub entry: String,
    /// The chapter's key.
    pub chapter: Option<String>,
    /// Whether it is listed as added.
    pub added: bool,
}

fn change(entry: impl Into<String>, chapter: Option<&str>, added: bool) -> Change {
    Change { entry: entry.into(), chapter: chapter.map(ToString::to_string), added }
}

/// A chapter's id, or its title in a book written before ids.
pub(super) fn key(c: &Chapter) -> &str {
    if kotlin::is_blank(&c.id) { &c.title } else { &c.id }
}

/// `chapters.associateBy(::key)`: each key at its first place, with its last chapter.
fn by_key(book: Option<&GuideBook>) -> Vec<(&str, &Chapter)> {
    let mut out: Vec<(&str, &Chapter)> = Vec::new();
    for c in book.map_or(&[][..], |b| b.chapters.as_slice()) {
        match out.iter_mut().find(|(k, _)| *k == key(c)) {
            Some((_, held)) => *held = c,
            None => out.push((key(c), c)),
        }
    }
    out
}

fn same_front(a: &GuideBook, b: &GuideBook) -> bool {
    a.title == b.title
        && a.subtitle == b.subtitle
        && a.big_idea == b.big_idea
        && a.roles.same(&b.roles)
        && a.key_tagline == b.key_tagline
}

/// `BookReview.changes(before, after)`.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn changes(before: Option<&str>, after: Option<&str>) -> Result<Vec<Change>, Failure> {
    let (was, now) = (guide_book::read(before), guide_book::read(after));
    let mut out = Vec::new();
    if let (Some(was), Some(now)) = (&was, &now) {
        if !same_front(was, now) {
            out.push(change(FRONT, None, true));
        }
        if !was.home.same(&now.home) {
            out.push(change(HOME, None, true));
        }
    }
    if let Some(now) = &now {
        let none = Map::default();
        let (aliases, archetypes) = was.as_ref().map_or((&none, &none), |w| (&w.card_aliases, &w.archetypes));
        if *aliases != now.card_aliases || *archetypes != now.archetypes {
            out.push(change(NAMES, None, true));
        }
        if was.as_ref().map_or("", |w| &w.writing_style) != now.writing_style {
            out.push(change(STYLE, None, true));
        }
    }
    let (a, b) = (by_key(was.as_ref()), by_key(now.as_ref()));
    for (k, c) in &b {
        match a.iter().find(|(x, _)| x == k) {
            None => {
                let state = if c.written() { "New" } else { "Planned" };
                out.push(change(format!("{state}: {}", c.title), Some(k), true));
            }
            Some((_, old)) if old.same(c) => {}
            Some((_, old)) => out.push(change(changed(old, c)?, Some(k), true)),
        }
    }
    for (k, c) in a.iter().filter(|(k, _)| !b.iter().any(|(x, _)| x == k)) {
        let entry = if c.written() { c.title.clone() } else { format!("{} (planned)", c.title) };
        out.push(change(entry, Some(k), false));
    }
    Ok(out)
}

/// `BookReview.diff(before, after)`: the entries added, then the ones removed.
///
/// # Errors
///
/// As [`changes`].
pub fn diff(before: Option<&str>, after: Option<&str>) -> Result<(Vec<String>, Vec<String>), Failure> {
    let (added, removed): (Vec<Change>, Vec<Change>) = changes(before, after)?.into_iter().partition(|c| c.added);
    let entries = |all: Vec<Change>| all.into_iter().map(|c| c.entry).collect();
    Ok((entries(added), entries(removed)))
}

/// Whether what `entry` says changed from `before` to `after`, a chapter or a part of the front, reads another way in `now` than it
/// did in `after`: somebody has gone on with it since, and putting it back would take their words.
///
/// # Errors
///
/// As [`changes`].
pub fn gone_on([before, after, now]: [Option<&str>; 3], (entry, added): (&str, bool)) -> Result<bool, Failure> {
    let Some(of) = changes(before, after)?.into_iter().find(|c| c.entry == entry && c.added == added) else {
        return Ok(false);
    };
    let same = |c: &Change| if of.chapter.is_some() { c.chapter == of.chapter } else { c.entry == of.entry };
    Ok(changes(after, now)?.iter().any(same))
}

/// `BookReview.revert(before, now, entry, added)`: the file's text with one entry put back as `before` had it; none when
/// no chapter is left of a book that was not there before, so the file goes. An entry the texts no longer list leaves
/// `now` as it is.
///
/// # Errors
///
/// As [`changes`].
pub fn revert(before: Option<&str>, now: Option<&str>, entry: &str, added: bool) -> Result<Option<String>, Failure> {
    let as_is = || Ok(now.map(ToString::to_string));
    // A review filed before the front had a name of its own.
    let current = if entry == "The front: title, big idea and roles" { FRONT } else { entry };
    let Some(change) = changes(before, now)?.into_iter().find(|c| c.entry == current && c.added == added) else {
        return as_is();
    };
    let was = guide_book::read(before);
    let Some(mut put) = guide_book::read(now) else { return as_is() };
    match (&change.chapter, change.entry.as_str()) {
        (Some(chapter), _) => put_back(&mut put, was.as_ref(), chapter),
        (None, HOME) => {
            if let Some(was) = &was {
                put.home = was.home.clone();
            }
        }
        (None, NAMES) => {
            put.card_aliases = was.as_ref().map(|w| w.card_aliases.clone()).unwrap_or_default();
            put.archetypes = was.as_ref().map(|w| w.archetypes.clone()).unwrap_or_default();
        }
        (None, STYLE) => put.writing_style = was.as_ref().map(|w| w.writing_style.clone()).unwrap_or_default(),
        (None, _) => {
            if let Some(was) = &was {
                put.title.clone_from(&was.title);
                put.subtitle.clone_from(&was.subtitle);
                put.big_idea.clone_from(&was.big_idea);
                put.roles.clone_from(&was.roles);
                put.key_tagline.clone_from(&was.key_tagline);
            }
        }
    }
    if before.is_none() && put.chapters.is_empty() {
        return Ok(None);
    }
    let text = match &change.chapter {
        Some(chapter) => guide_over::put_back(now, (before, chapter), &put),
        None => guide_over::write_over(now, &put),
    };
    text.map(Some)
}

/// A new chapter taken out, a changed one returned whole, a removed one put back where it stood.
fn put_back(book: &mut GuideBook, was: Option<&GuideBook>, chapter: &str) {
    let old = was.and_then(|w| w.chapters.iter().position(|c| key(c) == chapter).map(|i| (w, i)));
    let Some((was, i)) = old else {
        book.chapters.retain(|c| key(c) != chapter);
        return;
    };
    let old = was.chapters[i].clone();
    if let Some(at) = book.chapters.iter().position(|c| key(c) == chapter) {
        book.chapters[at] = old;
        return;
    }
    // After the chapter that came before it then, if that one is still here.
    let before = i.checked_sub(1).map(|p| key(&was.chapters[p]));
    let after = before.and_then(|k| book.chapters.iter().position(|c| key(c) == k));
    let place = after.map_or_else(|| i.min(book.chapters.len()), |a| a + 1);
    book.chapters.insert(place, old);
}

fn changed(old: &Chapter, now: &Chapter) -> Result<String, Failure> {
    let mut sections: Vec<String> = now
        .sections
        .iter()
        .filter(|s| {
            let held = old.sections.iter().find(|x| x.id == s.id && !x.id.is_empty());
            held.is_none_or(|x| !x.same(s))
        })
        .map(|s| s.title.clone())
        .collect();
    let gone = old.sections.iter().filter(|s| !now.sections.iter().any(|x| x.id == s.id && !x.id.is_empty()));
    sections.extend(gone.map(|s| format!("{} (taken out)", s.title)));
    let reworded = now.written() && old.written() && book_prose::check(old, now)?.is_empty();
    let count = sections.len();
    let mut which = reader_guide::distinct(sections);
    which.truncate(4);
    let mut which = which.join(", ");
    if count > 4 {
        which.push_str(&format!(", and {} more", count - 4));
    }
    let how = if reworded { "Reworded" } else { "Rewritten" };
    let tail = if which.is_empty() { String::new() } else { format!(" \u{2014} {which}") };
    Ok(format!("{how}: {}{tail}", now.title))
}
