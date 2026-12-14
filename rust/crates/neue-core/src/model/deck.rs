//! `core/model/Deck.kt`: a decklist.

use super::card::CardId;

/// `Deck`: three ordered multisets of passcodes. A card three times is there three times, and the order is the
/// person's, kept through every read and write.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deck {
    /// The Main Deck.
    pub main: Vec<CardId>,
    /// The Extra Deck.
    pub extra: Vec<CardId>,
    /// The Side Deck.
    pub side: Vec<CardId>,
}

/// `DeckSection`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckSection {
    /// The Main Deck.
    Main,
    /// The Extra Deck.
    Extra,
    /// The Side Deck.
    Side,
}

impl Deck {
    /// `deck[section]`.
    #[must_use]
    pub fn section(&self, section: DeckSection) -> &[CardId] {
        match section {
            DeckSection::Main => &self.main,
            DeckSection::Extra => &self.extra,
            DeckSection::Side => &self.side,
        }
    }
}

impl DeckSection {
    /// Every section, in Kotlin's order.
    pub const ENTRIES: [Self; 3] = [Self::Main, Self::Extra, Self::Side];

    /// `displayName`.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::Extra => "Extra",
            Self::Side => "Side",
        }
    }

    /// `minSize`: forty for the Main Deck, none for the others.
    #[must_use]
    pub fn min_size(self) -> usize {
        if self == Self::Main { 40 } else { 0 }
    }

    /// `maxSize`: sixty for the Main Deck, fifteen for the others.
    #[must_use]
    pub fn max_size(self) -> usize {
        if self == Self::Main { 60 } else { 15 }
    }

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Main => "MAIN",
            Self::Extra => "EXTRA",
            Self::Side => "SIDE",
        }
    }
}
