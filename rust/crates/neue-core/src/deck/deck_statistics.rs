//! `core/deck/DeckStatistics.kt`: a section counted: monsters, spells and traps, by attribute, level, type and
//! archetype, and the chance of opening a card.
//!
//! Each count is in Kotlin's order: attributes by their declared order, levels from the lowest, types and archetypes
//! from the commonest, ties in the order they were first met (Kotlin's sorts are stable).

use std::cmp::Reverse;

use crate::model::card::{Attribute, Card, CardCategory, CardId};
use crate::model::deck::{Deck, DeckSection};

/// `DeckStatistics`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckStatistics {
    /// Monsters.
    pub monsters: usize,
    /// Spells.
    pub spells: usize,
    /// Traps.
    pub traps: usize,
    /// Monsters by attribute.
    pub by_attribute: Vec<(Attribute, usize)>,
    /// Monsters by level, the lowest first.
    pub by_level: Vec<(i32, usize)>,
    /// Monsters by type, the commonest first.
    pub by_race: Vec<(String, usize)>,
    /// Cards by archetype, the commonest first.
    pub by_archetype: Vec<(String, usize)>,
    /// Passcodes the pool does not know, and cards that are no monster, spell or trap.
    pub unknown_cards: usize,
    /// Every card in the section, the unknown ones too.
    pub section_size: usize,
}

/// `Attribute.ordinal`: its place among Kotlin's declared values.
fn ordinal(attribute: Attribute) -> u8 {
    match attribute {
        Attribute::Dark => 0,
        Attribute::Light => 1,
        Attribute::Earth => 2,
        Attribute::Water => 3,
        Attribute::Fire => 4,
        Attribute::Wind => 5,
        Attribute::Divine => 6,
        Attribute::Unknown => 7,
    }
}

/// One more of `key`, a new key last: a `LinkedHashMap`'s `map[key] = (map[key] ?: 0) + 1`.
fn bump<K: PartialEq>(counts: &mut Vec<(K, usize)>, key: K) {
    match counts.iter_mut().find(|(k, _)| *k == key) {
        Some((_, n)) => *n += 1,
        None => counts.push((key, 1)),
    }
}

impl DeckStatistics {
    /// `total`: monsters, spells and traps.
    #[must_use]
    pub fn total(&self) -> usize {
        self.monsters + self.spells + self.traps
    }

    /// `openingHandOdds`: the chance a hand of `hand_size` holds at least one of `copies`, out of every card in the
    /// section (an unknown passcode is still shuffled), as one less the chance of none.
    #[must_use]
    pub fn opening_hand_odds(&self, copies: i32, hand_size: i32) -> f64 {
        let size = i32::try_from(self.section_size).unwrap_or(i32::MAX);
        if copies <= 0 || size <= 0 || hand_size <= 0 {
            return 0.0;
        }
        if copies >= size || hand_size >= size {
            return 1.0;
        }
        let mut none = 1.0_f64;
        for i in 0..hand_size {
            none *= f64::from(size - copies - i) / f64::from(size - i);
            if none <= 0.0 {
                return 1.0;
            }
        }
        1.0 - none
    }

    /// `of`: `section` of `deck` counted, each passcode looked up in `cards`. Kotlin's default section is the Main
    /// Deck.
    pub fn of<'a>(deck: &Deck, cards: impl Fn(CardId) -> Option<&'a Card>, section: DeckSection) -> Self {
        let (mut monsters, mut spells, mut traps, mut unknown) = (0, 0, 0, 0);
        let mut attributes: Vec<(Attribute, usize)> = Vec::new();
        let mut levels: Vec<(i32, usize)> = Vec::new();
        let mut races: Vec<(String, usize)> = Vec::new();
        let mut archetypes: Vec<(String, usize)> = Vec::new();
        for id in deck.section(section) {
            let Some(card) = cards(*id) else {
                unknown += 1;
                continue;
            };
            match card.category() {
                CardCategory::Monster => {
                    monsters += 1;
                    bump(&mut attributes, card.attribute);
                    if let Some(level) = card.level {
                        bump(&mut levels, level);
                    }
                    if let Some(race) = &card.race {
                        bump(&mut races, race.clone());
                    }
                }
                CardCategory::Spell => spells += 1,
                CardCategory::Trap => traps += 1,
                CardCategory::Other => unknown += 1,
            }
            // Counted whatever the card is: a spell, and a token too, has its archetype.
            if let Some(archetype) = &card.archetype {
                bump(&mut archetypes, archetype.clone());
            }
        }
        attributes.sort_by_key(|(attribute, _)| ordinal(*attribute));
        levels.sort_by_key(|(level, _)| *level);
        races.sort_by_key(|(_, n)| Reverse(*n));
        archetypes.sort_by_key(|(_, n)| Reverse(*n));
        Self {
            monsters,
            spells,
            traps,
            by_attribute: attributes,
            by_level: levels,
            by_race: races,
            by_archetype: archetypes,
            unknown_cards: unknown,
            section_size: deck.section(section).len(),
        }
    }
}
