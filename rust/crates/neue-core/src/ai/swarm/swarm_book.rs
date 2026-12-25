//! `core/ai/swarm/SwarmBook.kt`: Heavy Swarm's two chapters put into the deck's guide book by code. A book this build cannot
//! read is never written over, and one that already says it is not written.
//!
//! Parity lane: `swarm-journal`.

use super::{progress_chapter, regional_view};
use crate::ai::report::book::guide_book::{self, GuideBook};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};

/// `SwarmBook.Step`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// `Write`: this in the book's place.
    Write(String),
    /// `Same`: the book already says it.
    Same,
    /// `Unreadable`: nothing is written, and why.
    Unreadable(&'static str),
}

/// `SwarmBook.UNREADABLE`.
pub const UNREADABLE: &str = "the deck's guide book could not be read by this version, so it was left as it is";
/// `SwarmBook.NEWER`.
pub const NEWER: &str = "the deck's guide book holds things a newer version wrote, so this version leaves it as it is";
/// `SwarmBook.VIEW_PREFIX`: the prefix both chapters' ids keep; never renamed.
pub const VIEW_PREFIX: &str = "swarm-";
/// `SwarmBook.VIEWS`: Heavy Swarm's chapter ids, exactly.
pub const VIEWS: &[&str] = &[regional_view::ID, progress_chapter::ID];

/// The book's own format, refusing any key it does not know.
const STRICT: Config = Config { ignore_unknown_keys: false, ..guide_book::JSON };

/// `SwarmBook.place(text, title, exists, put)`: what to do with the book's text as stored, `put` placing the chapter.
/// `exists`: whether the file is there, since one that is there and gave no text could not be read.
///
/// Blocks are read one at a time and one that will not read is kept whole: read strictly, one holding a key this build does
/// not know is such a block, and the two readings differ (B99).
///
/// # Errors
///
/// A block kept as it was that holds a number that is not finite.
pub fn place(
    text: Option<&str>,
    title: &str,
    exists: bool,
    put: impl FnOnce(GuideBook) -> GuideBook,
) -> Result<Step, Failure> {
    if exists && text.is_none() {
        return Ok(Step::Unreadable(UNREADABLE));
    }
    let Some(stored) = text.filter(|t| !kotlin::is_blank(t)) else {
        return guide_book::write(&put(GuideBook::new(title))).map(Step::Write);
    };
    let Some(book) = guide_book::read(text) else { return Ok(Step::Unreadable(UNREADABLE)) };
    if kotlinx::decode::<GuideBook>(stored, &STRICT).ok().as_ref() != Some(&book) {
        return Ok(Step::Unreadable(NEWER));
    }
    let next = put(book.clone());
    if next == book { Ok(Step::Same) } else { guide_book::write(&next).map(Step::Write) }
}

/// `SwarmBook.shared(book)`: the book as an export carries it: Heavy Swarm's two views stay home, by their exact ids, since a
/// person's own chapter may begin with the same words.
#[must_use]
pub fn shared(book: &GuideBook) -> GuideBook {
    guide_book::for_export(book, |c| !VIEWS.contains(&c.id.as_str()))
}
