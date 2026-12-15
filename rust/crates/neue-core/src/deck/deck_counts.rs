//! `core/deck/DeckCounts.kt`: the deck's three counts on one line, over the Main Deck: live counts, no range or
//! target. Whether the deck is legal is said in the bar, in words.

use crate::model::deck::Deck;

/// `DOT`: the words between two counts.
pub const DOT: &str = " \u{b7} ";

/// `forms`: the line in every form it takes, longest first, for a row to draw the first that fits: the sections'
/// names whole, then the row's short words for the Extra and Side Decks, then the numbers alone.
#[must_use]
pub fn forms(main: usize, extra: usize, side: usize) -> Vec<String> {
    vec![
        format!("Main {main}{DOT}Extra {extra}{DOT}Side {side}"),
        format!("Main {main}{DOT}Ex {extra}{DOT}Si {side}"),
        format!("{main}{DOT}{extra}{DOT}{side}"),
    ]
}

/// `forms(deck)`.
#[must_use]
pub fn forms_of(deck: &Deck) -> Vec<String> {
    forms(deck.main.len(), deck.extra.len(), deck.side.len())
}

/// `spoken`: what a screen reader says, whichever form is drawn: words, commas for the dots.
#[must_use]
pub fn spoken(main: usize, extra: usize, side: usize) -> String {
    format!("Main {main}, Extra {extra}, Side {side}")
}

/// `spoken(deck)`.
#[must_use]
pub fn spoken_of(deck: &Deck) -> String {
    spoken(deck.main.len(), deck.extra.len(), deck.side.len())
}
