//! `core/ai/report/book/WriteBrief.kt`: the writing session's first message: the intensity's chapters, and what is
//! written already.
//!
//! Parity lane: `guide-writer`.

use super::guide_book::GuideBook;
use crate::ai::tune_intensity::TuneIntensity;

/// `WriteBrief.of(deck, intensity, book)`.
#[must_use]
pub fn of(deck: &str, intensity: TuneIntensity, book: Option<&GuideBook>) -> String {
    let scope = match intensity {
        TuneIntensity::Quick => "chapters 1 to 4 and 7, the main lines only",
        TuneIntensity::Standard => "every chapter but 9 to 11, every line you know",
        TuneIntensity::Deep => "all eleven chapters, every line, every matchup in the field, every card",
    };
    let sofar = match book {
        Some(book) if !book.chapters.is_empty() => format!(
            "Written so far: {} of {} chapters; continue from the outline.",
            book.chapters.iter().filter(|c| c.written()).count(),
            book.chapters.len()
        ),
        _ => "Nothing is written yet.".to_string(),
    };
    format!(
        "Write the player's guide for \u{201c}{deck}\u{201d}. Intensity: {} \u{2014} {scope}. {sofar}",
        intensity.label()
    )
}
