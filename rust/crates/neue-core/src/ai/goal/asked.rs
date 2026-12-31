//! Which goals were set on this device, each in the words it was set in. A run works on a goal in somebody's words only where it was asked for on
//! its own device ([`super::judge::next`]), for what comes by a sync sets nothing going: a swarm's own goal is known by the swarm's folder,
//! and one set with no swarm begun by this file. On this device alone: no sync, no backup.

use std::collections::BTreeMap;

use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

/// Its file, under Ai's folder.
pub const PATH: &str = "run/goals.json";

kotlinx_class! {
    /// The goals set here.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct AskedHere {
        /// By their decks, each by its id in the deck's book.
        "decks" => pub decks: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `text` read; none where it does not read, which is never taken for an empty one by who writes.
#[must_use]
pub fn read(text: &str) -> Option<AskedHere> {
    kotlinx::decode(text, &JSON).ok()
}

/// The text to keep.
#[must_use]
pub fn write(asked: &AskedHere) -> String {
    kotlinx::encode(asked, &JSON).unwrap_or_default()
}

impl AskedHere {
    /// Those of `deck`.
    #[must_use]
    pub fn of(&self, deck: &str) -> BTreeMap<String, String> {
        self.decks.get(deck).cloned().unwrap_or_default()
    }

    /// With the goal `id` of `deck` set here in `words`.
    #[must_use]
    pub fn with(&self, deck: &str, id: &str, words: &str) -> Self {
        let mut next = self.clone();
        next.decks.entry(deck.to_string()).or_default().insert(id.to_string(), words.to_string());
        next
    }

    /// Without a deck that is gone.
    #[must_use]
    pub fn without(&self, deck: &str) -> Self {
        let mut next = self.clone();
        next.decks.remove(deck);
        next
    }
}
