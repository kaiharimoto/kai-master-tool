//! `core/ai/report/book/BookFreshness.kt`: whether a reader's guide is still about the deck as it is, chapter by
//! chapter. A book that recorded no deck is of a deck unknown: neither current nor stale.
//!
//! Parity lane: `guide-writer`.

use super::guide_book::{self, Block, Chapter, GuideBook};
use crate::ai::evidence::numbers;
use crate::ai::report::reader_guide;
use crate::json::Element;
use crate::kotlin;
use crate::kotlinx::Failure;

/// `BookFreshness.DeckState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckState {
    /// Every recorded deck is the deck as it is.
    Current,
    /// A chapter, or the front, was written on another deck.
    Changed,
    /// Nothing recorded which deck it was written on, or the deck is gone.
    Unknown,
}

/// `BookFreshness.Status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// What the deck is to the book.
    pub deck: DeckState,
    /// Written chapters written on another deck, by id.
    pub older_deck: Vec<String>,
    /// Whether the front's roles were set on another deck.
    pub front_on_older_deck: bool,
    /// Written chapters written from other notes than Ai's now, by id.
    pub older_notes: Vec<String>,
}

impl Status {
    /// `stale`.
    #[must_use]
    pub fn stale(&self) -> bool {
        self.deck == DeckState::Changed || !self.older_notes.is_empty()
    }
}

/// `BookFreshness.of(book, deckPrint, notesHash, also)`; `also` are the deck's earlier prints, which stand for it.
#[must_use]
pub fn of(book: &GuideBook, deck_print: Option<&str>, notes_hash: Option<&str>, also: &[String]) -> Status {
    let written: Vec<&Chapter> = book.chapters.iter().filter(|c| c.written()).collect();
    let ids =
        |old: &dyn Fn(&Chapter) -> bool| written.iter().filter(|c| old(c)).map(|c| c.id.clone()).collect::<Vec<_>>();
    let older_notes = match notes_hash.filter(|n| !kotlin::is_blank(n)) {
        None => Vec::new(),
        Some(notes) => ids(&|c| {
            let h = if kotlin::is_blank(&c.notes_hash) { &book.notes_hash } else { &c.notes_hash };
            !kotlin::is_blank(h) && h != notes
        }),
    };
    let Some(now) = deck_print.filter(|p| !kotlin::is_blank(p)) else {
        return Status { deck: DeckState::Unknown, older_deck: Vec::new(), front_on_older_deck: false, older_notes };
    };
    let other = |print: &str| !kotlin::is_blank(print) && print != now && !also.iter().any(|a| a == print);
    let older_deck = ids(&|c| other(&c.deck_print));
    let front_on_older_deck = other(&book.deck_print);
    let known = !kotlin::is_blank(&book.deck_print) || written.iter().any(|c| !kotlin::is_blank(&c.deck_print));
    let deck = if !older_deck.is_empty() || front_on_older_deck {
        DeckState::Changed
    } else if known {
        DeckState::Current
    } else {
        DeckState::Unknown
    };
    Status { deck, older_deck, front_on_older_deck, older_notes }
}

/// `BookFreshness.words(book, status, name)`: what the reader says of it, a sentence a reason.
#[must_use]
pub fn words(book: &GuideBook, status: &Status, name: &str) -> Vec<String> {
    let written = book.chapters.iter().filter(|c| c.written()).count();
    let was = |n: usize| if n == 1 { "was" } else { "were" };
    let mut out = Vec::new();
    if !status.older_deck.is_empty() {
        let n = status.older_deck.len();
        let which = if n == written {
            "the guide was".to_string()
        } else {
            format!("{} {}", chapters(book, &status.older_deck), was(n))
        };
        out.push(format!(
            "The deck has changed since {which} written: the numbers {name} typed there are from the older deck. The odds, the cells and the hands are worked out from the deck as it is."
        ));
    } else if status.front_on_older_deck {
        out.push(
            "The deck has changed since the guide's roles were set: a card no role names is counted as Other."
                .to_string(),
        );
    }
    if !status.older_notes.is_empty() {
        let n = status.older_notes.len();
        out.push(if n == written {
            format!("{name}'s notes on this deck have changed since this was written.")
        } else {
            let which = chapters(book, &status.older_notes);
            format!("{name}'s notes on this deck have changed since {which} {} written.", was(n))
        });
    }
    out
}

/// `BookFreshness.chapters(book, ids)`: "chapters 01, 02 and 05", by their place in the book.
#[must_use]
pub fn chapters(book: &GuideBook, ids: &[String]) -> String {
    let numbers: Vec<String> = book
        .chapters
        .iter()
        .enumerate()
        .filter(|(_, c)| ids.contains(&c.id))
        .map(|(i, _)| format!("{:02}", i + 1))
        .collect();
    match numbers.split_last() {
        None => "no chapter".to_string(),
        Some((only, [])) => format!("chapter {only}"),
        Some((last, others)) => format!("chapters {} and {last}", others.join(", ")),
    }
}

/// `BookFreshness.typedNumbers(block)`: the numbers Ai typed into a block that depend on the deck, and a lesson's.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn typed_numbers(block: &Block) -> Result<Vec<String>, Failure> {
    let mut texts: Vec<String> = Vec::new();
    strings(&guide_book::tree(block)?, &mut texts);
    let mut out: Vec<String> = texts.iter().flat_map(|t| numbers::claimed(t)).map(|c| c.written).collect();
    if let Block::Lesson(l) = block {
        let n = kotlin::trim(&l.number);
        if n.encode_utf16().any(kotlin::is_digit) {
            out.push(n.to_string());
        }
    }
    Ok(reader_guide::distinct(out))
}

/// Every string in a block's JSON but its id and its kind.
fn strings(e: &Element, out: &mut Vec<String>) {
    match e {
        Element::Object(o) => {
            o.entries().filter(|(k, _)| *k != "id" && *k != "type").for_each(|(_, v)| strings(v, out));
        }
        Element::Array(items) => items.iter().for_each(|x| strings(x, out)),
        Element::Primitive { content, is_string: true } => out.push(content.clone()),
        _ => {}
    }
}
