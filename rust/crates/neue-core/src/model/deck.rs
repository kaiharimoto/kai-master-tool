//! `core/model/Deck.kt`: a decklist.

use super::card::CardId;
use crate::ai::web::one_line;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeckSection {
    /// The Main Deck.
    Main,
    /// The Extra Deck.
    Extra,
    /// The Side Deck.
    Side,
}

impl Deck {
    /// `Deck.MAX_COPIES`: the most copies of one card the base game allows.
    pub const MAX_COPIES: usize = 3;

    /// `deck[section]`.
    #[must_use]
    pub fn section(&self, section: DeckSection) -> &[CardId] {
        match section {
            DeckSection::Main => &self.main,
            DeckSection::Extra => &self.extra,
            DeckSection::Side => &self.side,
        }
    }

    /// `with`: this deck with `section` replaced by `cards`.
    #[must_use]
    pub fn with(&self, section: DeckSection, cards: Vec<CardId>) -> Self {
        let mut out = self.clone();
        match section {
            DeckSection::Main => out.main = cards,
            DeckSection::Extra => out.extra = cards,
            DeckSection::Side => out.side = cards,
        }
        out
    }

    /// `copiesOf`: the copies of `id` in every section, which is what a banlist counts. By passcode: an alternate
    /// artwork is another passcode here (`CardIdentity` counts by card).
    #[must_use]
    pub fn copies_of(&self, id: CardId) -> usize {
        DeckSection::ENTRIES.iter().map(|s| self.section(*s).iter().filter(|c| **c == id).count()).sum()
    }

    /// `totalCards`.
    #[must_use]
    pub fn total_cards(&self) -> usize {
        self.main.len() + self.extra.len() + self.side.len()
    }

    /// `Deck.MOST`: the most cards of anything opened as a deck, many times the most a deck may have.
    pub const MOST: usize = 1_000;

    /// `tooMany()`: why this is not opened as a deck, when it holds more than [`Self::MOST`]; none for one that is.
    #[must_use]
    pub fn too_many(&self) -> Option<String> {
        let held = self.total_cards();
        (held > Self::MOST).then(|| format!("That holds {held} cards, far more than a deck can. It was not opened."))
    }

    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.total_cards() == 0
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

/// `DeckEntry`: a saved deck, its name and notes, and when it was made and last changed (epoch milliseconds).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckEntry {
    /// Its id: a UUID on a device.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The cards.
    pub deck: Deck,
    /// When it was first saved.
    pub created_at: i64,
    /// When it was last saved or renamed.
    pub updated_at: i64,
    /// The person's notes.
    pub notes: String,
}

impl DeckEntry {
    /// Its name as it goes into anybody's words: one line, whatever a file or another device brought.
    #[must_use]
    pub fn named(&self) -> String {
        one_line::joined(&self.name)
    }
}
