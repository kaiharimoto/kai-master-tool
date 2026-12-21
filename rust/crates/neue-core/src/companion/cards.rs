//! What the companion's Cards page shows, `CompanionCards.kt`, `CompanionDeck.kt` and `CompanionCardsFace.kt`: a deck's
//! cards once each, a search of the whole pool, the deck chosen, and a card's words.

use std::collections::HashSet;

use crate::kotlin;
use crate::model::card::{Attribute, Card, CardCategory, CardId};
use crate::model::deck::{Deck, DeckEntry};

use crate::search::card_filter::CardFilter;
use crate::search::card_index::CardIndex;
use crate::search::search_query::SearchScope;

/// `CompanionGallery`: the cards of a deck, each once in the deck's first-seen order, and how many passcodes the pool does
/// not know.
#[derive(Debug, Clone, PartialEq)]
pub struct Gallery<'a> {
    /// The cards.
    pub cards: Vec<&'a Card>,
    /// Passcodes the pool does not know.
    pub missing: usize,
}

/// `companionGallery`: the pool itself with no deck; else a deck's cards, an alternate artwork resolved to its card before
/// copies are dropped.
#[must_use]
pub fn gallery<'a>(index: &'a CardIndex, deck: Option<&Deck>) -> Gallery<'a> {
    let Some(deck) = deck else { return Gallery { cards: index.cards().iter().collect(), missing: 0 } };
    let mut seen = HashSet::new();
    let unique: Vec<CardId> =
        deck.main.iter().chain(&deck.extra).chain(&deck.side).copied().filter(|id| seen.insert(*id)).collect();
    let known: Vec<&Card> = unique.iter().filter_map(|id| index.by_id(*id)).collect();
    let missing = unique.len() - known.len();
    let mut kept = HashSet::new();
    Gallery { cards: known.into_iter().filter(|card| kept.insert(card.id)).collect(), missing }
}

/// `companionSearch`: every card of the pool the words find, whatever the builder filters by and holds; a passcode's own
/// card first, an alternate artwork's among them.
pub fn search<'a>(index: &'a CardIndex, query: &str, cancelled: impl FnMut() -> bool) -> Vec<&'a Card> {
    let code = CardId::parse_or_null(query).and_then(|id| index.by_id(id));
    let hits = index.search(query, &CardFilter::default(), SearchScope::Names, index.size(), cancelled).cards;
    match code {
        None => hits,
        Some(code) => std::iter::once(code).chain(hits.into_iter().filter(|card| card.id != code.id)).collect(),
    }
}

/// `companionDeck`: the builder's deck, unsaved changes included, or the saved one by its id: never another of the same
/// name for one that is gone.
#[must_use]
pub fn deck<'a>(builder: &'a Deck, entries: &'a [DeckEntry], saved: Option<&str>) -> Option<&'a Deck> {
    match saved {
        None => Some(builder),
        Some(id) => entries.iter().find(|entry| entry.id == id).map(|entry| &entry.deck),
    }
}

/// `companionCardStats`: a monster's level, rank, rating or scale and its points; nothing for a Spell or a Trap.
#[must_use]
pub fn stats(card: &Card) -> String {
    if card.category() != CardCategory::Monster {
        return String::new();
    }
    let points = |value: Option<i32>| value.filter(|v| *v >= 0).map_or("?".to_string(), |v| v.to_string());
    let mut out = Vec::new();
    if let Some(level) = card.level {
        let word = if kotlin::contains_ignore_case(&card.frame_type, "xyz") { "Rank" } else { "Level" };
        out.push(format!("{word} {level}"));
    }
    if let Some(rating) = card.link_value {
        out.push(format!("Link {rating}"));
    }
    if let Some(scale) = card.pendulum_scale {
        out.push(format!("Scale {scale}"));
    }
    out.push(format!("ATK {}", points(card.atk)));
    if card.link_value.is_none() {
        out.push(format!("DEF {}", points(card.def)));
    }
    out.join(" \u{b7} ")
}

/// A card's kind, type and attribute as its English text begins (`EnglishText`): the API's words, what is known of them.
#[must_use]
pub fn kind(card: &Card) -> String {
    let attribute = (card.attribute != Attribute::Unknown).then(|| card.attribute.name().to_string());
    let words: Vec<String> =
        [Some(card.type_name.clone()), card.race.clone(), attribute].into_iter().flatten().collect();
    words.join(" \u{b7} ")
}

/// A card's passcode as it is printed, eight digits at least.
#[must_use]
pub fn passcode(card: &Card) -> String {
    format!("{:0>8}", card.id.0)
}
