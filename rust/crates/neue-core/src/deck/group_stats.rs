//! `core/deck/GroupStats.kt`: the deck's groups in numbers, what the slides beside them say. The opening rates are
//! `LensOdds` over the Roles keying of the Main Deck, and the expected count is the hypergeometric mean.

use std::collections::BTreeMap;

use super::deck_groups::DeckGroups;
use crate::hand::{self, HandConstraint, HandQuery};
use crate::model::card::{Card, CardCategory, CardId};
use crate::model::card_identity;
use crate::model::deck::Deck;

/// `LensOdds.DEFAULT_HAND`: a hand going first; going second is one more.
pub const DEFAULT_HAND: i32 = 5;

/// `GroupStat`: one group in numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupStat {
    /// The group's id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its colour's index.
    pub color: i32,
    /// Its cards in the Main Deck.
    pub main: i32,
    /// In the Extra Deck.
    pub extra: i32,
    /// In the Side Deck.
    pub side: i32,
    /// Its Monsters in the Main Deck.
    pub monsters: i32,
    /// Its Spells.
    pub spells: i32,
    /// Its Traps.
    pub traps: i32,
    /// The chance of at least one of it in a hand.
    pub opening: f64,
    /// How many of it a hand holds, on average.
    pub expected: f64,
    /// The chance of at least one in a hand going second.
    pub opening_second: f64,
    /// The chance of two or more in a hand.
    pub flood: f64,
}

/// `GroupReport`: every group, what of the Main Deck is in none, and its size.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GroupReport {
    /// The groups, in their order.
    pub groups: Vec<GroupStat>,
    /// The Main Deck's cards in no group.
    pub ungrouped_main: i32,
    /// The Main Deck's size.
    pub main_size: i32,
}

/// `GroupStats.of`: `deck`'s `groups` in numbers over a `hand_size`-card hand, read over every printing the deck holds.
#[must_use]
pub fn of<'c>(
    deck: &Deck,
    groups: &DeckGroups,
    card: impl Fn(CardId) -> Option<&'c Card>,
    hand_size: i32,
) -> GroupReport {
    let every: Vec<CardId> = [&deck.main, &deck.extra, &deck.side].into_iter().flatten().copied().collect();
    let groups = groups.projected_onto(&every, |id| card_identity::canonical(id, &card));
    let tally = |ids: &mut dyn Iterator<Item = &CardId>| i32::try_from(ids.count()).unwrap_or(i32::MAX);
    let count = |ids: &[CardId], group: &str| tally(&mut ids.iter().filter(|id| groups.group_of(**id) == Some(group)));
    let size = tally(&mut deck.main.iter());
    let sizes: BTreeMap<String, i32> =
        groups.groups.iter().map(|g| (g.id.clone(), count(&deck.main, &g.id))).collect();
    let odds = |group: &str, min: i32, hand: i32| {
        let query = HandQuery { constraints: vec![HandConstraint { group_key: group.to_string(), min, max: hand }] };
        hand::probability(&sizes, size, hand, &query)
    };
    let stats = groups.ordered().into_iter().map(|group| {
        let mine: Vec<CardId> =
            deck.main.iter().copied().filter(|id| groups.group_of(*id) == Some(group.id.as_str())).collect();
        let kind = |wanted: CardCategory| {
            tally(&mut mine.iter().filter(|id| card(**id).is_some_and(|card| card.category() == wanted)))
        };
        let main = tally(&mut mine.iter());
        GroupStat {
            id: group.id.clone(),
            name: group.name.clone(),
            color: group.color,
            main,
            extra: count(&deck.extra, &group.id),
            side: count(&deck.side, &group.id),
            monsters: kind(CardCategory::Monster),
            spells: kind(CardCategory::Spell),
            traps: kind(CardCategory::Trap),
            opening: odds(&group.id, 1, hand_size),
            expected: if size == 0 { 0.0 } else { f64::from(main) * f64::from(hand_size) / f64::from(size) },
            opening_second: odds(&group.id, 1, hand_size + 1),
            flood: odds(&group.id, 2, hand_size),
        }
    });
    let ungrouped = tally(&mut deck.main.iter().filter(|id| groups.group_of(**id).is_none()));
    GroupReport { groups: stats.collect(), ungrouped_main: ungrouped, main_size: size }
}
