//! `core/library/DeckLibrary.kt`: the deck the builder opens with, and the cards a deck is known by.
//!
//! Parity lane: `deck-library`.

use crate::model::card::CardId;
use crate::model::deck::{Deck, DeckEntry};

/// `StartingDeck.pick(decks, defaultId)`: the default when it is still in the library, else the deck saved last, else
/// none. Of decks saved and made at the same moments, the first.
#[must_use]
pub fn starting_deck<'a>(decks: &'a [DeckEntry], default_id: Option<&str>) -> Option<&'a str> {
    if let Some(own) = default_id.and_then(|id| decks.iter().find(|d| d.id == id)) {
        return Some(&own.id);
    }
    let when = |d: &DeckEntry| (d.updated_at, d.created_at);
    decks.iter().reduce(|best, d| if when(best) < when(d) { d } else { best }).map(|d| d.id.as_str())
}

/// `DeckCovers`: the pictures a deck is known by in the library.
pub mod deck_covers {
    use super::{CardId, Deck};

    /// `MAX`: how many a deck may have.
    pub const MAX: usize = 3;

    /// `toggle(current, card)`: the card made a cover, or taken off when it is one. A fourth lets go of the first.
    #[must_use]
    pub fn toggle(current: &[i32], card: i32) -> Vec<i32> {
        let mut out = current.to_vec();
        if let Some(at) = out.iter().position(|c| *c == card) {
            out.remove(at);
        } else {
            out.push(card);
            out.drain(..out.len().saturating_sub(MAX));
        }
        out
    }

    /// `shown(chosen, deck)`: the covers still in the deck, in the order chosen; with none, its most-played Main Deck
    /// card, the first of a tie.
    #[must_use]
    pub fn shown(chosen: &[i32], deck: &Deck) -> Vec<CardId> {
        let mut kept: Vec<CardId> = Vec::new();
        for id in chosen.iter().map(|c| CardId(*c)) {
            if deck.copies_of(id) > 0 && !kept.contains(&id) {
                kept.push(id);
            }
        }
        kept.truncate(MAX);
        if !kept.is_empty() {
            return kept;
        }
        let copies = |id: &CardId| deck.main.iter().filter(|c| *c == id).count();
        deck.main
            .iter()
            .reduce(|best, id| if copies(id) > copies(best) { id } else { best })
            .copied()
            .into_iter()
            .collect()
    }
}
