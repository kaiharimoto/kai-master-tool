//! `core/library/DeckTags.kt`: a deck's tags, read off its cards, and whether a deck answers a search in the library.
//!
//! Parity lane: `deck-library`.

use crate::kotlin;
use crate::model::card::{Card, CardCategory, CardId};
use crate::model::card_identity;
use crate::model::deck::Deck;

/// `ARCHETYPE_FLOOR`: an archetype names a deck when it holds this many of its Main Deck's cards.
pub const ARCHETYPE_FLOOR: usize = 6;

/// Each way of summoning, by its name and what its cards' frames hold.
const MECHANICS: [(&str, &str); 6] = [
    ("Fusion", "fusion"),
    ("Synchro", "synchro"),
    ("Xyz", "xyz"),
    ("Link", "link"),
    ("Ritual", "ritual"),
    ("Pendulum", "pendulum"),
];

/// `DeckTags.of(deck, card)`: the archetypes it is built on, two at most, the ways it summons, and what it leans on.
pub fn of<'a>(deck: &Deck, card: impl Fn(CardId) -> Option<&'a Card>) -> Vec<String> {
    let main: Vec<&Card> = deck.main.iter().filter_map(|id| card(*id)).collect();
    let mut archetypes: Vec<(&str, usize)> = Vec::new();
    for name in main.iter().filter_map(|c| c.archetype.as_deref()).filter(|a| !kotlin::is_blank(a)) {
        match archetypes.iter_mut().find(|(seen, _)| *seen == name) {
            Some((_, n)) => *n += 1,
            None => archetypes.push((name, 1)),
        }
    }
    archetypes.retain(|(_, n)| *n >= ARCHETYPE_FLOOR);
    archetypes.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| kotlin::compare(a.0, b.0)));
    let mut out: Vec<String> = archetypes.iter().take(2).map(|(name, _)| (*name).to_string()).collect();

    let extra = deck.extra.iter().filter_map(|id| card(*id));
    let frames: Vec<String> = main.iter().copied().chain(extra).map(|c| kotlin::lowercase(&c.frame_type)).collect();
    let summons = |frame: &str| frames.iter().filter(|f| f.contains(frame)).count() >= 2;
    out.extend(MECHANICS.iter().filter(|(_, frame)| summons(frame)).map(|(name, _)| (*name).to_string()));

    // A share of the known cards, asked as Kotlin asks it: a quotient of doubles against a decimal.
    let count = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    let known = count(main.len().max(1));
    let kinds: Vec<CardCategory> = main.iter().map(|c| c.category()).collect();
    let share = |kind: CardCategory| count(kinds.iter().filter(|k| **k == kind).count()) / known;
    let leans = [
        (CardCategory::Monster, 0.6, "Monster-heavy"),
        (CardCategory::Spell, 0.4, "Spell-heavy"),
        (CardCategory::Trap, 0.3, "Trap-heavy"),
    ];
    out.extend(
        leans.into_iter().filter(|(kind, floor, _)| share(*kind) >= *floor).map(|(_, _, word)| word.to_string()),
    );
    out
}

/// `DeckSearch.Match`: why a deck is in the list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Match {
    /// Its own name holds the words.
    pub by_name: bool,
    /// The names of the cards in it that do.
    pub cards: Vec<String>,
    /// And of its tags.
    pub tags: Vec<String>,
}

/// `DeckSearch.match(name, deck, tags, query, card)`: by its name, any card in it or a tag; none when nothing holds the
/// words, and every deck when there are none.
pub fn search<'a>(
    name: &str,
    deck: &Deck,
    tags: &[String],
    query: &str,
    card: impl Fn(CardId) -> Option<&'a Card>,
) -> Option<Match> {
    let q = kotlin::trim(query);
    if q.is_empty() {
        return Some(Match { by_name: true, ..Match::default() });
    }
    let holds = |text: &str| kotlin::contains_ignore_case(text, q);
    let all: Vec<CardId> = deck.main.iter().chain(&deck.extra).chain(&deck.side).copied().collect();
    let found = Match {
        by_name: holds(name),
        cards: card_identity::distinct(&all, &card)
            .into_iter()
            .filter_map(|id| card(id).map(|c| c.name.clone()))
            .filter(|n| holds(n))
            .collect(),
        tags: tags.iter().filter(|t| holds(t)).cloned().collect(),
    };
    (found.by_name || !found.cards.is_empty() || !found.tags.is_empty()).then_some(found)
}
