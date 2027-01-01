//! A guide written over the one that stands, with what a newer app put in it still there. Not Kotlin's.
//!
//! The person's own edits change the words where they are and leave the rest of the file alone. Ai's tool and an undo write the whole book as
//! this app reads it, and that reading passes over what it does not know: a field a newer app on another of the person's devices wrote would be
//! gone from every one of them. Here each such field goes back to the book, chapter, section or block it was of. Not one inside the custom home,
//! a role or a part of a block: those are written as they are read. (A swarm leaves such a book alone.)

use super::book_review::key;
use super::guide_book::{self, Chapter, GuideBook};
use crate::json::{self, Element, Object};
use crate::kotlinx::{Failure, Typed};

/// `book` as its file's text, over `was`. Where `was` holds nothing unknown, as [`guide_book::write`] has it.
///
/// A block written anew keeps none of what the old one had: what was unknown may have been of its words.
///
/// # Errors
///
/// As [`guide_book::write`].
pub fn write_over(was: Option<&str>, book: &GuideBook) -> Result<String, Failure> {
    written(book, &[(was, None)])
}

/// As [`write_over`], with the chapter named `chapter` as `before` had it: what an undo puts back is whole, and what was unknown in it is gone
/// from `was` where Ai took it out or wrote it anew.
///
/// # Errors
///
/// As [`guide_book::write`].
pub(super) fn put_back(
    was: Option<&str>,
    (before, chapter): (Option<&str>, &str),
    book: &GuideBook,
) -> Result<String, Failure> {
    written(book, &[(before, Some(chapter)), (was, None)])
}

/// `book` as its file's text, with what each of `from` had and this app does not know: of the whole of it, or of its one chapter alone.
fn written(book: &GuideBook, from: &[(Option<&str>, Option<&str>)]) -> Result<String, Failure> {
    let plain = guide_book::write(book)?;
    let Element::Object(mut now) = guide_book::tree(book)? else { return Ok(plain) };
    // What stands is told apart by the ids it would be given: an old file's chapters may have none of their own.
    let (book, mut kept) = (book.with_ids(), false);
    for (was, only) in from {
        kept |= over(*was, *only, &book, &mut now)?;
    }
    if !kept {
        return Ok(plain);
    }
    json::write_pretty(&Element::Object(now)).map_err(|why| Failure::new(why.to_string()))
}

fn over(was: Option<&str>, only: Option<&str>, book: &GuideBook, now: &mut Object) -> Result<bool, Failure> {
    let old = was.and_then(|text| Some((json::parse(text).ok()?, guide_book::read(Some(text))?)));
    let Some((Element::Object(stood), known)) = old else { return Ok(false) };
    let Element::Object(read) = guide_book::tree(&known)? else { return Ok(false) };
    let mut kept = only.is_none() && carry(&stood, &read, now);
    let named = known.with_ids();
    let mut chapters = items(now, "chapters");
    for (i, (stood, read)) in items(&stood, "chapters").iter().zip(items(&read, "chapters")).enumerate() {
        let (Some(own), Some(was)) = (known.chapters.get(i), named.chapters.get(i)) else { break };
        if only.is_some_and(|only| only != key(own)) {
            continue;
        }
        let to = book.chapters.iter().position(|c| c.id == was.id);
        if let Some((to, Element::Object(chapter))) = to.and_then(|to| Some((to, chapters.get_mut(to)?))) {
            kept |= chapter_over((stood, &read, was), (&book.chapters[to], chapter));
        }
    }
    if !chapters.is_empty() {
        now.put("chapters", Element::Array(chapters));
    }
    Ok(kept)
}

/// What a chapter had that this app does not know, and its sections and the blocks that stand as they were.
fn chapter_over(was: (&Element, &Element, &Chapter), (chapter, now): (&Chapter, &mut Object)) -> bool {
    let (Element::Object(stood), Element::Object(read), known) = was else { return false };
    let mut kept = carry(stood, read, now);
    let mut sections = items(now, "sections");
    for (i, (stood, read)) in items(stood, "sections").iter().zip(items(read, "sections")).enumerate() {
        let Some(was) = known.sections.get(i) else { break };
        let Some(to) = chapter.sections.iter().position(|s| s.id == was.id) else { continue };
        let (Element::Object(stood), Element::Object(read)) = (stood, &read) else { continue };
        let Some(Element::Object(section)) = sections.get_mut(to) else { continue };
        kept |= carry(stood, read, section);
        let mut blocks = items(section, "blocks");
        for (k, (stood, read)) in items(stood, "blocks").iter().zip(items(read, "blocks")).enumerate() {
            let same = |b: &guide_book::Block| was.blocks.0.get(k).is_some_and(|was| was.same(b));
            let Some(to) = chapter.sections[to].blocks.0.iter().position(same) else { continue };
            let (Element::Object(stood), Element::Object(read)) = (stood, &read) else { continue };
            if let Some(Element::Object(block)) = blocks.get_mut(to) {
                kept |= carry(stood, read, block);
            }
        }
        section.put("blocks", Element::Array(blocks));
    }
    now.put("sections", Element::Array(sections));
    kept
}

/// Each field of `stood` that this app's own reading of it has not put on `now`, where there is none by its name. Whether there was one.
/// An empty one is passed by: a field that is known and says nothing is left out of a reading too.
fn carry(stood: &Object, read: &Object, now: &mut Object) -> bool {
    let mut kept = false;
    for (key, value) in stood.entries() {
        let empty = match value {
            Element::Array(all) => all.is_empty(),
            Element::Object(own) => own.is_empty(),
            one => matches!(one.content(), None | Some("" | "false" | "0")),
        };
        if !empty && read.get(key).is_none() && now.get(key).is_none() {
            now.put(key, value.clone());
            kept = true;
        }
    }
    kept
}

fn items(of: &Object, key: &str) -> Vec<Element> {
    if let Some(Element::Array(all)) = of.get(key) { all.clone() } else { Vec::new() }
}
