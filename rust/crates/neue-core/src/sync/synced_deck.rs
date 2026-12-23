//! `core/sync/SyncedDeck.kt`: a saved deck as a synced item, `decks/<id>.json`: everything the library keeps but when it was
//! last saved, so saving an unchanged deck is no change to send.
//!
//! Parity lane: `sync-items`.

use super::sync::JSON;
use crate::json::Object;
use crate::kotlin;
use crate::kotlinx::{self, Failure};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;

/// `SyncedDeck.FOLDER`.
pub const FOLDER: &str = "decks/";

kotlinx_class! {
    /// `SyncedDeck`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SyncedDeck {
        /// Its name.
        "name" => pub name: String,
        /// The Main Deck, in order.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// The Extra Deck.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// The Side Deck.
        "side" => pub side: Vec<i32> = Vec::new(),
        /// The person's notes.
        "notes" => pub notes: String = String::new(),
        /// The `.ydkx` payload.
        "extended" => pub extended: Option<Object> = None,
    }
}

impl SyncedDeck {
    /// `SyncedDeck.of(d)`: a deck of the library's, with its name, notes and payload.
    #[must_use]
    pub fn of(name: &str, deck: &Deck, notes: &str, extended: Option<&Object>) -> Self {
        let ids = |of: &[CardId]| of.iter().map(|id| id.0).collect();
        Self {
            name: name.to_string(),
            main: ids(&deck.main),
            extra: ids(&deck.extra),
            side: ids(&deck.side),
            notes: notes.to_string(),
            extended: extended.cloned(),
        }
    }

    /// `deck`.
    #[must_use]
    pub fn deck(&self) -> Deck {
        let cards = |of: &[i32]| of.iter().copied().map(CardId).collect();
        Deck { main: cards(&self.main), extra: cards(&self.extra), side: cards(&self.side) }
    }

    /// `bytes()`: the item's file.
    ///
    /// # Errors
    ///
    /// A number in the payload that is not finite, which kotlinx refuses to write.
    pub fn text(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }
}

/// `SyncedDeck.path(id)`.
#[must_use]
pub fn path(id: &str) -> String {
    format!("{FOLDER}{id}.json")
}

/// `SyncedDeck.idOf(path)`: the deck's id, or none for anything else.
#[must_use]
pub fn id_of(path: &str) -> Option<&str> {
    let id = path.strip_prefix(FOLDER)?.strip_suffix(".json")?;
    (!kotlin::is_blank(id) && !id.contains('/')).then_some(id)
}

/// `SyncedDeck.read(bytes)`: the deck, or none when it does not read.
#[must_use]
pub fn read(bytes: &[u8]) -> Option<SyncedDeck> {
    kotlinx::decode(&kotlin::decode_to_string(bytes), &JSON).ok()
}
