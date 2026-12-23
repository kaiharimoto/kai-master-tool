//! `core/ai/meta/FieldStore.kt` and `FieldArchive.kt`: the field as last read, kept on this device alone, and the name each
//! day's is kept under, read back ([`Key`]) and chosen for a past day ([`pick`]).
//!
//! Parity lanes: `field-store` and `field-words`.

use std::sync::LazyLock;

use crate::ai::take;
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::prep::dates;
use crate::prep::prep_plan::epoch_day;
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

    /// `FieldArchive.name`: the file it is kept in, under [`FOLDER`], by the day it stands for.
    #[must_use]
    pub fn archived_as(&self) -> String {
        name(&self.day(), &self.format, self.tier, self.days)
    }

    /// `FieldArchive.day`: the day it stands for, the one it was read as of, else the one it was read.
    #[must_use]
    pub fn day(&self) -> String {
        self.as_of.as_ref().map_or_else(|| dates::iso(self.read_at.div_euclid(DAY_MS)), |day| take(day, 10))
    }
}

/// `FieldArchive.name(day, format, tier, days)`.
#[must_use]
pub fn name(day: &str, format: &str, tier: i32, days: i32) -> String {
    format!("{day}-{}-t{tier}-d{days}.json", kotlin::uppercase(format))
}

/// `FieldArchive.Key`: a kept file's day, format, tier and window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// `yyyy-MM-dd`.
    pub day: String,
    /// The format, in capitals.
    pub format: String,
    /// The events' tier.
    pub tier: i32,
    /// The window, in days.
    pub days: i32,
}

static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{4}-\d{2}-\d{2})-([A-Z]+)-t(\d)-d(\d+)\.json$", false));

/// `FieldArchive.key(name)`: read back from a file's name; none for anything else, and for a window past an `Int`, where
/// Kotlin throws.
#[must_use]
pub fn key(name: &str) -> Option<Key> {
    let m = KEY.match_entire(name)?;
    let whole = |i: usize| kotlin::to_int_or_null(m.group(i));
    Some(Key { day: m.group(1).to_string(), format: m.group(2).to_string(), tier: whole(3)?, days: whole(4)? })
}

/// `FieldArchive.pick(names, day, format, tier, days)`: the kept field to read for `day`: that day's exactly when kept, else
/// the newest of its format kept on or before it.
#[must_use]
pub fn pick(names: &[String], day: &str, format: &str, tier: Option<i32>, days: Option<i32>) -> Option<Key> {
    let format = kotlin::uppercase(format);
    let mut keys: Vec<Key> = names.iter().filter_map(|n| key(n)).filter(|k| k.format == format).collect();
    keys.retain(|k| tier.is_none_or(|t| k.tier == t));
    if let Some(at) = keys.iter().position(|k| k.day == day && days.is_none_or(|d| k.days == d)) {
        return Some(keys.swap_remove(at));
    }
    let limit = epoch_day(Some(day))?;
    keys.retain(|k| epoch_day(Some(&k.day)).is_some_and(|d| d <= limit));
    // The first of those that stand level, as Kotlin's.
    keys.into_iter().rev().max_by(|a, b| kotlin::compare(&a.day, &b.day).then(a.days.cmp(&b.days)))
}
