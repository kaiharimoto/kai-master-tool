//! A deck's groups where something is counted by them: the one road there is from what a deck was saved with to a number.
//!
//! A card is put in a group by one passcode, and a deck may hold it by another picture's. The builder spreads its own groups over every printing as a
//! deck comes to it; a deck that is only read from the library has them as they were saved, and whoever counts by those counts some copies and not
//! others (B1795, B1796). So nobody reads them but through here: `neue-lanes/tests/groups_law.rs` holds it.

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::deck::deck_groups_codec::{self, StoredGroups};
use neue_core::hand::goal_count::{Over, Searchers};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::search::card_index::CardIndex;

/// What `deck` was saved with beside its cards: its groups, over every printing it holds, and its questions.
pub fn stored(cards: &CardIndex, deck: &Deck, extended: Option<&Object>) -> StoredGroups {
    let mut read = deck_groups_codec::read(extended);
    read.groups = spread(cards, &read.groups, deck);
    read
}

/// The groups `deck` was saved with, over every printing it holds.
pub fn of(cards: &CardIndex, deck: &Deck, extended: Option<&Object>) -> DeckGroups {
    stored(cards, deck, extended).groups
}

/// `groups` over every printing that `deck` holds.
pub fn spread(cards: &CardIndex, groups: &DeckGroups, deck: &Deck) -> DeckGroups {
    let held: Vec<CardId> = deck.main.iter().chain(&deck.extra).chain(&deck.side).copied().collect();
    over(cards, groups, &held)
}

fn over(cards: &CardIndex, groups: &DeckGroups, held: &[CardId]) -> DeckGroups {
    if groups.assignments.is_empty() {
        return groups.clone();
    }
    groups.projected_onto(held, |id| card_identity::canonical(id, |id| cards.by_id(id)))
}

/// The group a card is in, by whichever of its printings it was put there (B1797).
pub fn group_of<'g>(cards: &CardIndex, groups: &'g DeckGroups, card: CardId) -> Option<&'g DeckGroup> {
    let same = |id: CardId| card_identity::canonical(id, |id| cards.by_id(id));
    let by_another = || groups.assignments.iter().map(|(id, _)| *id).find(|id| same(*id) == same(card));
    let id = groups.group_of(card).or_else(|| groups.group_of(by_another()?))?;
    groups.groups.iter().find(|group| group.id == id)
}

/// What `ask` counts of `main`, a question's words read as they are everywhere: a group by its name over every printing in it, and a card of the
/// pool by its name also where the last copy has gone, which is nought and no word that says nothing (B601, B1795, B1796).
pub fn asked<T>(
    cards: &CardIndex,
    main: &[CardId],
    groups: &DeckGroups,
    searchers: Option<Searchers<'_>>,
    ask: impl FnOnce(Over<'_>) -> T,
) -> T {
    let name = |id: CardId| cards.by_id(id).map(|card| card.name.clone());
    // A Main Deck card of the pool: one the deck has lost is counted as nought copies, and named.
    let known = |said: &str| {
        let card = cards.by_name(said).filter(|card| kotlin::equals_ignore_case(&card.name, said));
        card.is_some_and(|card| card.required_section() == DeckSection::Main)
    };
    let groups = over(cards, groups, main);
    ask(Over { main, groups: &groups, name: &name, searchers, known: Some(&known) })
}

#[cfg(test)]
mod tests {
    use neue_core::model::card::Card;

    use super::*;

    /// The Mapper's Starters name a card by its own passcode, and it may have been put in its group by another artwork's (B1797).
    #[test]
    fn a_card_is_in_its_group_by_any_of_its_artworks() {
        let card = |id: i32, others: &[i32]| Card {
            id: CardId(id),
            name: format!("Made-up {id}"),
            alternate_ids: others.iter().map(|id| CardId(*id)).collect(),
            ..Card::default()
        };
        let cards = CardIndex::build(vec![card(900_000_001, &[900_000_001, 900_500_001]), card(900_000_002, &[])]);
        let group = DeckGroup { id: "g".into(), name: "Starters".into(), color: 0, order: 0 };
        let groups = DeckGroups {
            groups: vec![group],
            assignments: vec![(CardId(900_500_001), "g".into())],
            ..DeckGroups::default()
        };
        let named = |id: i32| group_of(&cards, &groups, CardId(id)).map(|group| group.name.as_str());
        assert_eq!([900_000_001, 900_500_001, 900_000_002].map(named), [Some("Starters"), Some("Starters"), None]);
    }
}
