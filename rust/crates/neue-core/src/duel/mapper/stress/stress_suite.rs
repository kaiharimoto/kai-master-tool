//! `core/duel/mapper/stress/StressSuite.kt`: the sets of interruptions a deck is tested against, in the order the person
//! put them. Its file is the Mapper's store (R7), and the sets proposed from the field read Ai's meta (R6).
//!
//! Parity lane: `mapper-stress`.

/// `StressSet.PERSON`.
pub const PERSON: &str = "person";
/// `StressSet.AI`.
pub const AI: &str = "ai";

/// `StressSet`: one set of interruptions held by the other seat, its cards sorted.
#[derive(Debug, Clone, PartialEq)]
pub struct StressSet {
    /// `cards`.
    pub cards: Vec<i32>,
    /// `by`.
    pub by: String,
    /// `why`.
    pub why: String,
    /// `share`: how much of the field plays it.
    pub share: Option<f64>,
    /// `at`.
    pub at: i64,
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

/// `StressSuite`: a deck's suite.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StressSuite {
    /// `sets`.
    pub sets: Vec<StressSet>,
}

impl StressSuite {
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
        Self { sets }
    }

    /// `remove(key)`.
    #[must_use]
    pub fn remove(&self, key: &str) -> Self {
        Self { sets: self.sets.iter().filter(|s| s.key() != key).cloned().collect() }
    }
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
