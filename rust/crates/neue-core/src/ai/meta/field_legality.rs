//! `core/ai/meta/FieldLegality.kt`: tournament lists the banlist no longer allows, taken out of the field. Only the check
//! against today's list is here; a past day's, and the words for what was left out, are Ai's tools' (R6).
//!
//! Parity lane: `field-strategies`.

use crate::ai::meta::field_builder::Cards;
use crate::deck::deck_validator;
use crate::model::card::{CardId, Format};
use crate::model::card_identity;
use crate::remote::tournament_decks::{DeckFormat, TournamentDeck};

/// `FieldLegality.Dropped`: a list left out, for more copies of a card than its limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dropped {
    /// The list, by its place among those checked.
    pub at: usize,
    /// `card`.
    pub card: CardId,
    /// `copies`.
    pub copies: usize,
    /// `limit`.
    pub limit: usize,
}

/// `FieldLegality.formatOf`: the banlist's region for a list's game; none for Genesys.
#[must_use]
pub fn format_of(format: DeckFormat) -> Option<Format> {
    match format {
        DeckFormat::Tcg => Some(Format::Tcg),
        DeckFormat::Ocg => Some(Format::Ocg),
        DeckFormat::Genesys => None,
    }
}

/// `FieldLegality.check`: the lists legal under `format`'s list today, and those that are not. A card the pool does not know
/// drops nothing.
pub fn check(decks: &[TournamentDeck], cards: Cards, format: Format) -> (Vec<TournamentDeck>, Vec<Dropped>) {
    let (mut kept, mut dropped) = (Vec::new(), Vec::new());
    for (at, d) in decks.iter().enumerate() {
        let all: Vec<CardId> = d.deck.main.iter().chain(&d.deck.extra).chain(&d.deck.side).copied().collect();
        let over = card_identity::counts(&all, cards).into_iter().find_map(|(id, copies)| {
            let card = cards(id)?;
            let limit = deck_validator::copy_limit(card, format, None);
            (copies > limit).then_some(Dropped { at, card: card.id, copies, limit })
        });
        match over {
            None => kept.push(d.clone()),
            Some(over) => dropped.push(over),
        }
    }
    (kept, dropped)
}
