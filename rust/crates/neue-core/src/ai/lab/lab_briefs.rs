//! `core/ai/lab/LabBriefs.kt`: what a trial's writer is asked for: the shipped write brief, the textbook, or one chapter.
//!
//! The guide's book is R6.2's: a brief reads only its chapters' titles and which are written, handed in as [`Planned`].
//! `WriteBrief.of` is borrowed here as `write_brief`.
//!
//! Parity lane: `harness-lab`.

use super::joined;
use crate::ai::tune_intensity::TuneIntensity;
use crate::kotlin;

/// `LabBriefs.BASELINE`: the shipped write brief.
pub const BASELINE: &str = "baseline-brief";
/// `LabBriefs.TEXTBOOK`.
pub const TEXTBOOK: &str = "textbook";
/// `LabBriefs.ALL`.
pub const ALL: &[&str] = &[BASELINE, TEXTBOOK];

/// A chapter of the guide's book as a brief reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// Its title.
    pub title: String,
    /// It has sections (`GuideBook.Chapter.written`).
    pub written: bool,
}

/// `LabBriefs.of(brief, deck, intensity, book, focusCard)`; no book and one with no chapters read the same.
#[must_use]
pub fn of(brief: &str, deck: &str, intensity: TuneIntensity, book: &[Planned], focus_card: &str) -> String {
    if brief == TEXTBOOK { textbook(deck, intensity, book, focus_card) } else { write_brief(deck, intensity, book) }
}

/// `WriteBrief.of(deck, intensity, book)`.
fn write_brief(deck: &str, intensity: TuneIntensity, book: &[Planned]) -> String {
    let scope = match intensity {
        TuneIntensity::Quick => "chapters 1 to 4 and 7, the main lines only",
        TuneIntensity::Standard => "every chapter but 9 to 11, every line you know",
        TuneIntensity::Deep => "all eleven chapters, every line, every matchup in the field, every card",
    };
    let so_far = if book.is_empty() {
        "Nothing is written yet.".to_string()
    } else {
        let written = book.iter().filter(|c| c.written).count();
        format!("Written so far: {written} of {} chapters; continue from the outline.", book.len())
    };
    format!(
        "Write the player's guide for \u{201c}{deck}\u{201d}. Intensity: {} \u{2014} {scope}. {so_far}",
        intensity.label()
    )
}

/// `LabBriefs.CHAPTERS`: the chapters kai's guide needs, and what each teaches.
pub const CHAPTERS: &[(&str, &str)] = &[
    (
        "Start here",
        "the deck on one page: its thesis in a sentence, what the book teaches and in what order, the odds of opening with a starter, and the list",
    ),
    (
        "Strengths and weaknesses",
        "why the deck is good and where it is weak: each strength and each weakness a claim, with the mechanism that makes it so (the cards and the rules), the evidence (a computed number, a line, a ruling) and what the player does about it",
    ),
    (
        "The theory of the card choices",
        "every Main Deck card: why it is here, why that many, what was considered instead, the flex slots, and what one copy more or fewer changes",
    ),
    (
        "The math",
        "the mathematics from zero: drawing without replacement, at least one, two things at once, exactly k, going second and each draw, bricks, and what a copy more or fewer changes, every number worked from the deck's facts so a reader can redo it for their own list",
    ),
    (
        "Simultaneous Equation Cannons",
        "the card taught from zero: its text in plain words, the equations behind it, every total this Extra Deck makes, one real board worked a step at a time, how to solve for the pair, the common mistakes, and what a reader can now do",
    ),
];

/// `LabBriefs.chapter(title, deck, book)`: one chapter of the guide, added or written again whole.
#[must_use]
pub fn chapter(title: &str, deck: &str, book: &[Planned]) -> String {
    let what = CHAPTERS.iter().find(|(t, _)| *t == title).map_or_else(
        || format!("the chapter \u{201c}{title}\u{201d} as the guide's outline plans it"),
        |(_, what)| (*what).to_string(),
    );
    let had = book.iter().find(|c| kotlin::equals_ignore_case(&c.title, title) && c.written);
    let how = had.map_or_else(
        || {
            "Add it to the outline with set_outline (the written chapters stay) and write it.".to_string()
        },
        |c| {
            format!(
                "The book has \u{201c}{}\u{201d} written: read it to its end with reader_guide read_chapter (each page gives next_from; the last gives base), then write it again whole and better with that base \u{2014} keep what is right, fix what is not, add what it lacks.",
                c.title
            )
        },
    );
    format!(
        "Write one chapter of the player's guide for \u{201c}{deck}\u{201d}: \u{201c}{title}\u{201d} \u{2014} {what}. {how} Write this chapter alone and leave every other chapter as it is. Long prose is welcome wherever it teaches; padding is not. Every number from reader_guide facts, hand_odds or calculate."
    )
}

/// `LabBriefs.textbook(deck, intensity, book, focusCard)`.
#[must_use]
pub fn textbook(deck: &str, intensity: TuneIntensity, book: &[Planned], focus_card: &str) -> String {
    let written: Vec<String> =
        book.iter().filter(|c| c.written).map(|c| format!("\u{201c}{}\u{201d}", c.title)).collect();
    let so_far = if book.is_empty() {
        "Nothing is written yet.".to_string()
    } else if written.is_empty() {
        "The outline is set and nothing is written yet; continue from it.".to_string()
    } else {
        format!(
            "The book already has these chapters, written: {}. Add the parts above as chapters it does not have yet (set_outline keeps the written ones), and leave the written chapters as they are.",
            joined(&written)
        )
    };
    let focus = Some(kotlin::trim(focus_card))
        .filter(|f| !f.is_empty())
        .unwrap_or("the card in this deck that is hardest to use well (choose it, and say why)");
    format!(
        "Write the player's guide for \u{201c}{deck}\u{201d}. Intensity: {}. It teaches, with the deck's own numbers:\n\
         1. The thesis: why the deck is good, in a paragraph, and what it gives up for it.\n\
         2. Its strengths and its weaknesses, each as a claim, the mechanism that makes it so (the cards and rules), the evidence (a computed number, a line, a ruling) and the consequence (what the player does about it).\n\
         3. The theory of the build: every Main Deck card and its count, why that card and why that many, and what one copy more or fewer changes.\n\
         4. The mathematics: the opening odds the deck lives by, worked step by step from the deck's facts so a reader can redo them for their own list.\n\
         5. A lesson from zero on {focus}: what it does in plain words, how it works, one worked example on a real board, the common mistakes, and a practice question with its answer.\n\
         Long prose is welcome wherever it teaches; padding is not. Every number from reader_guide facts, hand_odds or calculate. {so_far}",
        intensity.label()
    )
}
