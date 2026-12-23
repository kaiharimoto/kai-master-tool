//! `core/duel/mapper/stress/StressSuite.kt`: the sets of interruptions a deck is tested against, in the order the person
//! put them, and the sets proposed from what the field plays. Its file is the Mapper's store.
//!
//! Parity lane: `mapper-stress`.

use crate::ai::meta::field_profile::FieldProfile;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::layout::double_to_int;
use crate::model::card::CardId;

/// `StressSet.PERSON`.
pub const PERSON: &str = "person";
/// `StressSet.AI`.
pub const AI: &str = "ai";

kotlinx_class! {
    /// `StressSet`: one set of interruptions held by the other seat, its cards sorted.
    #[derive(Debug, Clone, PartialEq)]
    pub struct StressSet {
        /// `cards`.
        "cards" => pub cards: Vec<i32>,
        /// `by`.
        "by" => pub by: String = PERSON.to_string(),
        /// `why`.
        "why" => pub why: String = String::new(),
        /// `share`: how much of the field plays it.
        "share" => pub share: Option<f64> = None,
        /// `at`.
        "at" => pub at: i64 = 0,
    }
}

impl StressSet {
    /// `StressSet(cards)` by the person.
    #[must_use]
    pub fn new(cards: Vec<i32>) -> Self {
        Self { cards, by: PERSON.to_string(), why: String::new(), share: None, at: 0 }
    }

    /// `key`.
    #[must_use]
    pub fn key(&self) -> String {
        key_of(&self.cards)
    }
}

kotlinx_class! {
    /// `StressSuite`: a deck's suite.
    #[derive(Debug, Clone, PartialEq)]
    pub struct StressSuite {
        /// `version`.
        "version" => pub version: i32 = 1,
        /// `sets`.
        "sets" => pub sets: Vec<StressSet> = Vec::new(),
    }
}

impl Default for StressSuite {
    fn default() -> Self {
        Self { version: 1, sets: Vec::new() }
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

/// `StressSuite.decode(text)`: none for a file that does not read.
#[must_use]
pub fn decode(text: &str) -> Option<StressSuite> {
    kotlinx::decode(text, &JSON).ok()
}

impl StressSuite {
    /// `encode()`.
    ///
    /// # Errors
    ///
    /// A share that is no finite number.
    pub fn encode(&self) -> Result<String, Failure> {
        kotlinx::encode(self, &JSON)
    }

    /// `byKey(key)`.
    #[must_use]
    pub fn by_key(&self, key: &str) -> Option<&StressSet> {
        self.sets.iter().find(|s| s.key() == key)
    }

    /// `put(set)`: added, or put in place of the one with its key; its cards sorted.
    #[must_use]
    pub fn put(&self, set: &StressSet) -> Self {
        let mut cards = set.cards.clone();
        cards.sort_unstable();
        let s = StressSet { cards, ..set.clone() };
        let k = s.key();
        let sets = if self.sets.iter().any(|x| x.key() == k) {
            self.sets.iter().map(|x| if x.key() == k { s.clone() } else { x.clone() }).collect()
        } else {
            let mut v = self.sets.clone();
            v.push(s);
            v
        };
        Self { sets, ..self.clone() }
    }

    /// `remove(key)`.
    #[must_use]
    pub fn remove(&self, key: &str) -> Self {
        Self { sets: self.sets.iter().filter(|s| s.key() != key).cloned().collect(), ..self.clone() }
    }
}

/// `fromField(profile, cards, top, at)`: the field's most played answers one by one, then its two most played together; a
/// card that is not `known` is passed over.
#[must_use]
pub fn from_field(profile: &FieldProfile, known: &dyn Fn(CardId) -> bool, top: usize, at: i64) -> Vec<StressSet> {
    let common: Vec<_> = profile.interaction().into_iter().filter(|c| known(c.card)).take(top).collect();
    let mut sets: Vec<StressSet> = Vec::new();
    for c in &common {
        // `toInt()`: what is before the point.
        let percent = double_to_int(c.share * 100.0);
        let why = format!("played by {percent} % of the field");
        sets.push(StressSet { why, share: Some(c.share), at, ..StressSet::new(vec![c.card.0]) });
    }
    if let [a, b, ..] = common[..] {
        let mut cards = vec![a.card.0, b.card.0];
        cards.sort_unstable();
        let why = "the field's two most played answers together".to_string();
        sets.push(StressSet { why, share: Some(a.share * b.share), at, ..StressSet::new(cards) });
    }
    sets
}

/// `keyOf(cards)`: the passcodes sorted, joined by "+".
#[must_use]
pub fn key_of(cards: &[i32]) -> String {
    let mut c = cards.to_vec();
    c.sort_unstable();
    c.iter().map(i32::to_string).collect::<Vec<_>>().join("+")
}

/// `cardsOf(key)`: the cards a key names; empty when it is not one.
#[must_use]
pub fn cards_of(key: &str) -> Vec<i32> {
    let parts: Vec<&str> = crate::kotlin::split(key, '+').collect();
    let cards: Vec<i32> = parts.iter().filter_map(|p| crate::kotlin::to_int_or_null(p)).collect();
    if cards.len() == parts.len() { cards } else { Vec::new() }
}

/// `words(key, name)`: "A + B"; the key itself when it names no cards.
#[must_use]
pub fn words(key: &str, name: &dyn Fn(i32) -> String) -> String {
    let c = cards_of(key);
    if c.is_empty() { key.to_string() } else { c.iter().map(|x| name(*x)).collect::<Vec<_>>().join(" + ") }
}

/// `short(key, name)`: each card's first word, at most eight characters, "Ash+Effect".
#[must_use]
pub fn short(key: &str, name: &dyn Fn(i32) -> String) -> String {
    let c = cards_of(key);
    if c.is_empty() {
        return key.to_string();
    }
    c.iter()
        .map(|x| {
            let n = name(*x);
            let first = n.split(' ').next().unwrap_or("").to_string();
            first.encode_utf16().take(8).collect::<Vec<u16>>()
        })
        .map(|u| String::from_utf16_lossy(&u))
        .collect::<Vec<_>>()
        .join("+")
}
