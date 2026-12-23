//! `core/ai/lab/LabStart.kt`: where a trial's runs start, and what a run wrote over the book it was handed: what it is
//! measured, judged and picked on.
//!
//! Parity lanes: `harness-lab`, `lab-book`.

use crate::ai::report::book::guide_book::{Chapter, GuideBook};
use crate::kotlin;

/// `LabStart.BOOK`: a read-only copy of the deck's own book.
pub const BOOK: &str = "book";
/// `LabStart.EMPTY`: an empty book.
pub const EMPTY: &str = "empty";
/// `LabStart.ALL`.
pub const ALL: &[&str] = &[BOOK, EMPTY];

/// `LabStart.own(start, end)`: `end` cut to what a run wrote over `start`: its front, and the chapters it added or changed.
#[must_use]
pub fn own(start: Option<&GuideBook>, end: &GuideBook) -> GuideBook {
    let mut own = end.clone();
    if let Some(start) = start {
        own.chapters.retain(|c| before(start, c) != Some(c));
    }
    own
}

/// `LabStart.added(start, end)`: the chapters a run wrote that `start` did not have written as they are.
#[must_use]
pub fn added(start: Option<&GuideBook>, end: &GuideBook) -> Vec<Chapter> {
    own(start, end).chapters.into_iter().filter(Chapter::written).collect()
}

/// `LabStart.before(start, c)`: a chapter's own in `start`, by id, else by title.
#[must_use]
pub fn before<'a>(start: &'a GuideBook, c: &Chapter) -> Option<&'a Chapter> {
    let by_id = start.chapters.iter().find(|s| !kotlin::is_blank(&s.id) && s.id == c.id);
    by_id.or_else(|| start.chapters.iter().find(|s| s.titled(&c.title)))
}
