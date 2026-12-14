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
