//! Which drafts are asked of the person: those the advisor held over for them, and which they have not answered. One whose Keep they have given already
//! and that waits for a busy engine is asked no more, though its decision still reads "held" until it lands.
//!
//! Held by `tests/held_over.rs`: no Kotlin came before it.

use super::draft::{Draft, HELD};
use super::keep_journal::{self, JournalEntry, JournalOutcome};

/// The decision that holds `d` over for the person, out of its campaign's `journal`, where it is asked still.
#[must_use]
pub fn of<'a>(journal: &'a [JournalEntry], d: &Draft) -> Option<&'a JournalEntry> {
    let standing = || keep_journal::standing(journal).into_iter().find(|e| e.draft == d.id);
    (d.state == HELD).then(standing)?.filter(|e| e.outcome == JournalOutcome::Held)
}
