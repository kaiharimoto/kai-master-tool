//! `core/ai/meta/FieldStore.kt` and `FieldArchive.kt`: the field as last read, kept on this device alone, and the name each
//! day's is kept under. Choosing one kept for a past day is Ai's tools' (R6).
//!
//! Parity lane: `field-store`.

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::prep::dates;
use crate::remote::tournament_decks::{DAY_MS, DeckFormat, TournamentDeck};

kotlinx_class! {
    /// `FieldSnapshot`: the field as last read.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FieldSnapshot {
        /// `readAt`: epoch milliseconds.
        "readAt" => pub read_at: i64,
        /// `format`: TCG, OCG or GENESYS.
        "format" => pub format: String,
        /// `tier`.
        "tier" => pub tier: i32,
        /// `days`.
        "days" => pub days: i32,
        /// `asOf`: the day it was read as of, when a past one.
        "asOf" => pub as_of: Option<String> = None,
        /// `lists`.
        "lists" => pub lists: Vec<StoredList> = Vec::new(),
    }
}

kotlinx_class! {
    /// `StoredList`: one tournament list as kept.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct StoredList {
        /// `number`.
        "number" => pub number: i32,
        /// `name`.
        "name" => pub name: String,
        /// `event`.
        "event" => pub event: String,
        /// `placement`.
        "placement" => pub placement: String,
        /// `players`.
        "players" => pub players: Option<i32> = None,
        /// `pilot`.
        "pilot" => pub pilot: Option<String> = None,
        /// `format`.
        "format" => pub format: String = "TCG".to_string(),
        /// `daysAgo`.
        "daysAgo" => pub days_ago: i32 = 0,
        /// `tier`.
        "tier" => pub tier: i32 = 0,
        /// `main`.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// `extra`.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// `side`.
        "side" => pub side: Vec<i32> = Vec::new(),
        /// `url`.
        "url" => pub url: String = String::new(),
        /// `date`.
        "date" => pub date: Option<String> = None,
        /// `day`.
        "day" => pub day: Option<String> = None,
    }
}

/// `FieldSnapshot.json`.
const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `FieldArchive.FOLDER`.
pub const FOLDER: &str = "archive";

/// `FieldSnapshot.decode`: none for anything that is not one.
#[must_use]
pub fn decode(text: &str) -> Option<FieldSnapshot> {
    kotlinx::decode(text, &JSON).ok()
}

/// `FieldSnapshot.encode`.
///
/// # Errors
///
/// None in practice: it holds no float.
pub fn encode(s: &FieldSnapshot) -> Result<String, Failure> {
    kotlinx::encode(s, &JSON)
}

impl StoredList {
    fn of(d: &TournamentDeck) -> Self {
        let codes = |cards: &[CardId]| cards.iter().map(|c| c.0).collect();
        Self {
            number: d.number,
            name: d.name.clone(),
            event: d.event.clone(),
            placement: d.placement.clone(),
            players: d.players,
            pilot: d.pilot.clone(),
            format: d.format.name().to_string(),
            days_ago: d.days_ago,
            tier: d.tier,
            main: codes(&d.deck.main),
            extra: codes(&d.deck.extra),
            side: codes(&d.deck.side),
            url: d.url.clone(),
            date: d.date.clone(),
            day: d.day.clone(),
        }
    }

    fn deck(&self) -> TournamentDeck {
        let cards = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect();
        let format = DeckFormat::ENTRIES.into_iter().find(|f| f.name() == self.format);
        TournamentDeck {
            number: self.number,
            name: self.name.clone(),
            event: self.event.clone(),
            placement: self.placement.clone(),
            players: self.players,
            pilot: self.pilot.clone(),
            format: format.unwrap_or(DeckFormat::Tcg),
            days_ago: self.days_ago,
            tier: self.tier,
            deck: Deck { main: cards(&self.main), extra: cards(&self.extra), side: cards(&self.side) },
            url: self.url.clone(),
            date: self.date.clone(),
            day: self.day.clone(),
        }
    }
}

impl FieldSnapshot {
    /// `FieldSnapshot.of`, of the field as it is now.
    #[must_use]
    pub fn of(read_at: i64, format: DeckFormat, tier: i32, days: i32, decks: &[TournamentDeck]) -> Self {
        let lists = decks.iter().map(StoredList::of).collect();
        Self { read_at, format: format.name().to_string(), tier, days, as_of: None, lists }
    }

    /// `decks()`: the lists as the field is read from them.
    #[must_use]
    pub fn decks(&self) -> Vec<TournamentDeck> {
        self.lists.iter().map(StoredList::deck).collect()
    }

    /// `FieldArchive.whole`: what is archived of a field just read, every list found, legal or not.
    #[must_use]
    pub fn whole(&self, read: &[TournamentDeck]) -> Self {
        Self { lists: read.iter().map(StoredList::of).collect(), ..self.clone() }
    }

    /// `FieldArchive.day`: the day it stands for, the day it was read as of, else the day it was read.
    #[must_use]
    pub fn day(&self) -> String {
        self.as_of.as_ref().map_or_else(
            || dates::iso(self.read_at.div_euclid(DAY_MS)),
            |day| String::from_utf16_lossy(&day.encode_utf16().take(10).collect::<Vec<_>>()),
        )
    }

    /// `FieldArchive.name`: the file it is kept in, under [`FOLDER`], by the day it stands for.
    #[must_use]
    pub fn archived_as(&self) -> String {
        format!("{}-{}-t{}-d{}.json", self.day(), kotlin::uppercase(&self.format), self.tier, self.days)
    }
}
