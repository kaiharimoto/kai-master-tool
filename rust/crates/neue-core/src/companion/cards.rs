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

/// The months as `DateTimeFormatter`'s `MMM` writes them in English.
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// When a deck was saved, as the chooser says it (`d MMM yyyy · HH:mm`): `at` in milliseconds since 1970, in a zone
/// `ahead` milliseconds ahead of UTC then.
#[must_use]
pub fn saved_at(at: i64, ahead: i64) -> String {
    let local = at.saturating_add(ahead);
    let (days, minutes) = (local.div_euclid(86_400_000), local.rem_euclid(86_400_000) / 60_000);
    // The calendar day `days` after 1 January 1970, counted in 400-year spans from 1 March of the year 0.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let name = usize::try_from(month - 1).ok().and_then(|m| MONTHS.get(m)).copied().unwrap_or_default();
    format!("{day} {name} {year:04} \u{b7} {:02}:{:02}", minutes / 60, minutes % 60)
}

/// A saved deck's second line in the chooser (`CompanionDeck`): its Main Deck, when it was saved, and the end of its id
/// where another deck has its name.
#[must_use]
pub fn detail(entry: &DeckEntry, entries: &[DeckEntry], ahead: i64) -> String {
    let twice = entries.iter().filter(|other| other.name == entry.name).count() > 1;
    let suffix = if twice {
        let at = entry.id.char_indices().rev().nth(5).map_or(0, |(i, _)| i);
        format!(" \u{b7} {}", &entry.id[at..])
    } else {
        String::new()
    };
    format!("Main {} \u{b7} {}{suffix}", entry.deck.main.len(), saved_at(entry.updated_at, ahead))
}

/// The saved decks whose names hold what the chooser is searched for.
#[must_use]
pub fn matching<'a>(entries: &'a [DeckEntry], find: &str) -> Vec<&'a DeckEntry> {
    let find = kotlin::trim(find);
    entries.iter().filter(|entry| kotlin::contains_ignore_case(&entry.name, find)).collect()
}
