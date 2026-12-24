//! `core/search/CardIndex.kt`: the whole pool, built once and then only read, and the ranked search over it.

use std::collections::HashMap;
use std::sync::Arc;

use super::card_filter::CardFilter;
use super::effect_matching;
use super::search_query::{SearchQuery, SearchScope};
use super::text_matching;
use crate::kotlin;
use crate::model::card::{Card, CardId};

/// `SearchOutcome`: a page of results, and how many cards matched in all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchOutcome<'a> {
    /// The page, in the order asked for.
    pub cards: Vec<&'a Card>,
    /// Every card that matched, drawn or not.
    pub match_count: usize,
    /// How many of them were found by their printed text and not their name.
    pub effect_match_count: usize,
}

impl SearchOutcome<'static> {
    /// `SearchOutcome.EMPTY`: nothing found.
    pub const EMPTY: Self = SearchOutcome { cards: Vec::new(), match_count: 0, effect_match_count: 0 };
}

impl SearchOutcome<'_> {
    /// `truncated`: more matched than the page holds.
    #[must_use]
    pub fn truncated(&self) -> bool {
        self.match_count > self.cards.len()
    }
}

/// `CardIndex`: the pool, its passcodes (alternate artworks' too) and its names as search reads them. It is built once and
/// then only read, so a clone is the same pool shared, as a reference to Kotlin's is.
#[derive(Debug, Clone, Default)]
pub struct CardIndex {
    cards: Arc<Vec<Card>>,
    by_id: Arc<HashMap<CardId, usize>>,
    by_normalized_name: Arc<HashMap<String, usize>>,
    normalized_names: Arc<Vec<String>>,
}

/// A hit and its score.
struct Scored<'a> {
    card: &'a Card,
    score: i32,
}

impl CardIndex {
    /// `CardIndex.build`: a card's own passcode wins over another card's alternate, and the first card of a name wins
    /// it.
    #[must_use]
    pub fn build(cards: Vec<Card>) -> Self {
        let mut by_id = HashMap::with_capacity(cards.len() * 2);
        let mut by_normalized_name = HashMap::with_capacity(cards.len());
        let mut normalized_names = Vec::with_capacity(cards.len());
        // Alternates first, so a canonical passcode is never lost to another card's alternate.
        for (at, card) in cards.iter().enumerate() {
            for alternate in &card.alternate_ids {
                by_id.entry(*alternate).or_insert(at);
            }
        }
        for (at, card) in cards.iter().enumerate() {
            by_id.insert(card.id, at);
            let key = text_matching::normalize(&card.name);
            by_normalized_name.entry(key.clone()).or_insert(at);
            normalized_names.push(key);
        }
        Self {
            cards: Arc::new(cards),
            by_id: Arc::new(by_id),
            by_normalized_name: Arc::new(by_normalized_name),
            normalized_names: Arc::new(normalized_names),
        }
    }

    /// `CardIndex.EMPTY`: no card.
    #[must_use]
    pub fn empty() -> Self {
        Self::build(Vec::new())
    }

    /// `cards`: the pool, in its own order.
    #[must_use]
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.cards.len()
    }

    /// `byId`: the card a passcode names, an alternate artwork's included.
    #[must_use]
    pub fn by_id(&self, id: CardId) -> Option<&Card> {
        self.by_id.get(&id).and_then(|at| self.cards.get(*at))
    }

    /// `byName`: the card a name names, punctuation and case aside.
    #[must_use]
    pub fn by_name(&self, name: &str) -> Option<&Card> {
        self.by_normalized_name.get(&text_matching::normalize(name)).and_then(|at| self.cards.get(*at))
    }

    /// `races`: the pool's distinct monster types and properties, in Kotlin's string order.
    #[must_use]
    pub fn races(&self) -> Vec<String> {
        distinct_sorted(self.cards.iter().filter_map(|card| card.race.as_deref()))
    }

    /// `archetypes`: the pool's distinct archetypes, in Kotlin's string order.
    #[must_use]
    pub fn archetypes(&self) -> Vec<String> {
        distinct_sorted(self.cards.iter().filter_map(|card| card.archetype.as_deref()))
    }

    /// `levels`: the pool's distinct Levels and Ranks, lowest first.
    #[must_use]
    pub fn levels(&self) -> Vec<i32> {
        let mut levels: Vec<i32> = Vec::new();
        for level in self.cards.iter().filter_map(|card| card.level) {
            if !levels.contains(&level) {
                levels.push(level);
            }
        }
        levels.sort_unstable();
        levels
    }

    /// `search`: the cards `filter` lets through that `query` finds, ranked, the first `limit` of them.
    ///
    /// With nothing to rank by (a query that normalises to nothing) every card the filter lets through is listed by
    /// name, or in [`CardFilter::ranked`]'s order. Otherwise each card's name is scored ([`text_matching::score`]) and,
    /// unless the scope is names alone, a card no name claimed is read for its text ([`effect_matching::score`]); a
    /// scope the query names wins over `scope`. Hits are ranked by score, then the shorter name in UTF-16 units, then
    /// the name. `cancelled` is asked every 256 cards from the first; true, and the search stops, empty.
    pub fn search(
        &self,
        query: &str,
        filter: &CardFilter<'_>,
        scope: SearchScope,
        limit: usize,
        mut cancelled: impl FnMut() -> bool,
    ) -> SearchOutcome<'_> {
        let parsed = SearchQuery::parse(query);
        let scope = parsed.scope.unwrap_or(scope);
        let read_names = scope != SearchScope::Text;
        let read_text = scope != SearchScope::Names;

        if parsed.normalized.is_empty() {
            // Nothing to rank by, so by name: a browse shows the same cards every time. Cards found alike keep their
            // order.
            let mut matches: Vec<&Card> = self.cards.iter().filter(|card| filter.matches(card)).collect();
            let match_count = matches.len();
            match &filter.ranked {
                Some(ranked) => {
                    // The last place of a passcode named twice is its place.
                    let at: HashMap<i32, usize> = ranked.iter().enumerate().map(|(place, id)| (*id, place)).collect();
                    matches.sort_by(|a, b| {
                        let place = |card: &Card| at.get(&card.id.0).copied().unwrap_or(usize::MAX);
                        place(a).cmp(&place(b)).then_with(|| kotlin::compare(&a.name, &b.name))
                    });
                }
                None => matches.sort_by(|a, b| kotlin::compare(&a.name, &b.name)),
            }
            let mut cards = filter.sort.apply(matches, filter.reverse);
            cards.truncate(limit);
            return SearchOutcome { cards, match_count, effect_match_count: 0 };
        }

        let mut hits: Vec<Scored<'_>> = Vec::new();
        let mut by_text = 0;
        for (at, card) in self.cards.iter().enumerate() {
            if at % 256 == 0 && cancelled() {
                return SearchOutcome { cards: Vec::new(), match_count: 0, effect_match_count: 0 };
            }
            if !filter.matches(card) {
                continue;
            }
            let name_score = if read_names {
                self.normalized_names
                    .get(at)
                    .and_then(|name| text_matching::score(name, &parsed.normalized, &parsed.tokens))
            } else {
                None
            };
            // Only a card its name did not claim is read for its text: no card is found twice.
            let text_score = if read_text && name_score.is_none() {
                effect_matching::score(&card.description, &parsed)
            } else {
                None
            };
            let Some(found) = name_score.or(text_score) else { continue };
            if name_score.is_none() {
                by_text += 1;
            }
            hits.push(Scored { card, score: found });
        }
        hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then_with(|| kotlin::length(&a.card.name).cmp(&kotlin::length(&b.card.name)))
                .then_with(|| kotlin::compare(&a.card.name, &b.card.name))
        });
        let match_count = hits.len();
        let mut cards = filter.sort.apply(hits.into_iter().map(|hit| hit.card).collect(), filter.reverse);
        cards.truncate(limit);
        SearchOutcome { cards, match_count, effect_match_count: by_text }
    }
}

/// `distinct().sorted()`: each text once, in Kotlin's string order.
fn distinct_sorted<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for text in texts {
        if !out.iter().any(|seen| seen == text) {
            out.push(text.to_string());
        }
    }
    out.sort_by(|a, b| kotlin::compare(a, b));
    out
}
