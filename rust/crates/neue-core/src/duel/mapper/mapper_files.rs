//! `core/duel/mapper/MapperFiles.kt`: where a deck's mapper files stand, which of them travel, and two of their shapes: the
//! starter table and the presets. `train/` beside them never leaves the device.
//!
//! Parity lane: `mapper-files`.
#![allow(clippy::case_sensitive_file_extension_comparisons)]

use super::board_query::BoardPreset;
use super::board_read;
use super::starter_table::Row;
use crate::ai::memory::ai_memory;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// `MapperPaths.DIR`: the folder under `effects/`.
pub const DIR: &str = "mapper";
/// `MapperPaths.TRAIN`: never synced nor backed up.
pub const TRAIN: &str = "train";

/// `MapperPaths.deck(deckId)`.
#[must_use]
pub fn deck(deck_id: &str) -> String {
    let id = ai_memory::safe_id(deck_id);
    format!("{DIR}/{}", if kotlin::is_blank(&id) { "deck" } else { &id })
}

fn side(deck_id: &str, name: &str, first: bool) -> String {
    format!("{}/{name}{}.json", deck(deck_id), if first { "" } else { "-2nd" })
}

/// `MapperPaths.library(deckId, first)`.
#[must_use]
pub fn library(deck_id: &str, first: bool) -> String {
    side(deck_id, "library", first)
}

/// `MapperPaths.run(deckId, first)`.
#[must_use]
pub fn run(deck_id: &str, first: bool) -> String {
    side(deck_id, "run", first)
}

/// `MapperPaths.starters(deckId, first)`.
#[must_use]
pub fn starters(deck_id: &str, first: bool) -> String {
    side(deck_id, "starters", first)
}

/// `MapperPaths.presets(deckId)`.
#[must_use]
pub fn presets(deck_id: &str) -> String {
    side(deck_id, "presets", true)
}

/// `MapperPaths.suite(deckId)`: the interruptions the deck is tested against.
#[must_use]
pub fn suite(deck_id: &str) -> String {
    side(deck_id, "suite", true)
}

/// `MapperPaths.syncs(rel)`: whether a file under `effects/` is a mapper's that travels.
#[must_use]
pub fn syncs(rel: &str) -> bool {
    match rel.split('/').collect::<Vec<_>>().as_slice() {
        [dir, deck, name] => {
            *dir == DIR
                && !deck.is_empty()
                && !deck.starts_with('.')
                && name.ends_with(".json")
                && !name.starts_with('.')
        }
        _ => false,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// `StarterRun`: a starter table as it is kept, with what it was run with.
    #[derive(Debug, Clone, PartialEq)]
    pub struct StarterRun {
        /// The shape's version.
        "version" => pub version: i32 = 1,
        /// The deck.
        "deckId" => pub deck_id: String = String::new(),
        /// Its print then.
        "deck" => pub deck: String = String::new(),
        /// The trusted scripts' print then.
        "library" => pub library: String = String::new(),
        /// Going first.
        "first" => pub first: bool = true,
        /// The seed.
        "seed" => pub seed: i64 = 1,
        /// The budget.
        "budget" => pub budget: i32 = 0,
        /// Pairs were mapped too.
        "pairs" => pub pairs: bool = true,
        /// The rows.
        "rows" => pub rows: Vec<Row> = Vec::new(),
        /// The engine moves it took.
        "moves" => pub moves: i64 = 0,
        /// How long.
        "ms" => pub ms: i64 = 0,
        /// When.
        "at" => pub at: i64 = 0,
        /// Stopped before every starter was mapped.
        "stopped" => pub stopped: bool = false,
        /// What the rows' boards are keyed by.
        "keys" always => pub keys: i32 = board_read::VERSION,
    }
}

impl StarterRun {
    /// `adopted(from, to)`: the table under the deck's print now, when it was made under an earlier print of the same deck.
    #[must_use]
    pub fn adopted(&self, from: &[String], to: &str) -> Self {
        let mut out = self.clone();
        if from.contains(&self.deck) && !to.is_empty() {
            out.deck = to.to_string();
        }
        out
    }

    /// `stale(deck, library)`.
    #[must_use]
    pub fn stale(&self, deck: &str, library: &str) -> bool {
        deck != self.deck || library != self.library || self.keys != board_read::VERSION
    }

    /// `encode()`.
    ///
    /// # Errors
    ///
    /// A chance that is no finite number.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }
}

/// `StarterRun.decode(text)`.
#[must_use]
pub fn decode_starters(text: &str) -> Option<StarterRun> {
    kotlinx::decode(text, &JSON).ok()
}

kotlinx_class! {
    /// `MapperPresets`: what the person and Ai ask of a deck's boards, and which was chosen last.
    #[derive(Debug, Clone, PartialEq)]
    pub struct MapperPresets {
        /// The shape's version.
        "version" => pub version: i32 = 1,
        /// The saved ones.
        "presets" => pub presets: Vec<BoardPreset> = Vec::new(),
        /// The one chosen, by id.
        "chosen" => pub chosen: String = String::new(),
    }
}

impl Default for MapperPresets {
    fn default() -> Self {
        crate::kotlinx::constant("{}")
    }
}

impl MapperPresets {
    /// `put(p)`: saved in place of one of its id, at the end.
    #[must_use]
    pub fn put(&self, p: BoardPreset) -> Self {
        let mut out = self.clone();
        out.presets.retain(|q| q.id != p.id);
        out.presets.push(p);
        out
    }

    /// `remove(id)`.
    #[must_use]
    pub fn remove(&self, id: &str) -> Self {
        let mut out = self.clone();
        out.presets.retain(|q| q.id != id);
        if out.chosen == id {
            out.chosen.clear();
        }
        out
    }

    /// `all`: the app's own, then the saved ones.
    #[must_use]
    pub fn all(&self) -> Vec<BoardPreset> {
        let own = BoardPreset::default_preset();
        let saved = self.presets.iter().filter(|p| p.id != own.id).cloned();
        std::iter::once(own.clone()).chain(saved).collect()
    }

    /// `byId(id)`.
    #[must_use]
    pub fn by_id(&self, id: &str) -> Option<BoardPreset> {
        self.all().into_iter().find(|p| p.id == id)
    }

    /// `encode()`.
    ///
    /// # Errors
    ///
    /// A weight that is no finite number.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }
}

/// `MapperPresets.decode(text)`.
#[must_use]
pub fn decode_presets(text: &str) -> Option<MapperPresets> {
    kotlinx::decode(text, &JSON).ok()
}
