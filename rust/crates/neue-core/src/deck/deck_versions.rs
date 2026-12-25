//! `core/deck/DeckVersions.kt`: a deck's versions, one immutable file each: where they live, a new one, their numbers and
//! what changed between two.
//!
//! Parity lane: `deck-versions`.

use crate::ai::evidence::ledger;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::model::card::{Card, CardId};
use crate::model::card_identity;
use crate::model::deck::{Deck, DeckSection};

/// Finds a card by passcode.
pub type Cards<'a, 'c> = &'a dyn Fn(CardId) -> Option<&'c Card>;

kotlinx_class! {
    /// `DeckVersion`: the deck's cards as they were saved under one print.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DeckVersion {
        /// The deck it is a version of.
        "deckId" => pub deck_id: String = String::new(),
        /// The Main and Extra Decks' print by card; the file's name.
        "print" => pub print: String = String::new(),
        /// The deck's name when it was saved.
        "name" => pub name: String = String::new(),
        /// When it was first saved, epoch ms.
        "at" => pub at: i64 = 0,
        /// The Main Deck.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// The Extra Deck.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// The Side Deck.
        "side" => pub side: Vec<i32> = Vec::new(),
        /// The print it was changed from.
        "parent" => pub parent: Option<String> = None,
        /// For a duplicate's first version, the deck it was duplicated from.
        "parentDeck" => pub parent_deck: Option<String> = None,
        /// The person's own word for it; blank for none.
        "label" => pub label: String = String::new(),
        /// The document's version.
        "version" => pub version: i32 = VERSION,
    }
}

/// `DeckVersion.VERSION`.
pub const VERSION: i32 = 1;

impl DeckVersion {
    /// `deck`.
    #[must_use]
    pub fn deck(&self) -> Deck {
        let ids = |of: &[i32]| of.iter().map(|id| CardId(*id)).collect();
        Deck { main: ids(&self.main), extra: ids(&self.extra), side: ids(&self.side) }
    }
}

const JSON: Config =
    Config { ignore_unknown_keys: true, is_lenient: true, coerce_input_values: true, ..Config::DEFAULT };

/// `DeckVersionCodec.encode(v)`.
///
/// # Errors
///
/// None that a version can hold: it has no floats.
pub fn encode(v: &DeckVersion) -> Result<String, Failure> {
    kotlinx::encode(v, &JSON)
}

/// `DeckVersionCodec.decode(text)`: none for a broken file, or one with no print.
#[must_use]
pub fn decode(text: &str) -> Option<DeckVersion> {
    kotlinx::decode::<DeckVersion>(text, &JSON).ok().filter(|v| !kotlin::is_blank(&v.print))
}

/// `FOLDER`: under `<data>/`, where neither sync nor a restore mistakes a version for a deck.
pub const FOLDER: &str = "deckversions";

/// `UNKNOWN`: what a print no version holds is called.
pub const UNKNOWN: &str = "an unknown version";

/// `dir(deckId)`.
#[must_use]
pub fn dir(deck_id: &str) -> String {
    format!("{FOLDER}/{}", safe(deck_id))
}

/// `path(deckId, print)`.
#[must_use]
pub fn path(deck_id: &str, print: &str) -> String {
    format!("{}/{}.json", dir(deck_id), safe(print))
}

/// A name a file may carry, so no id can reach outside its folder. A character past the first plane is two units, neither
/// a letter.
fn safe(s: &str) -> String {
    let kept = |c: &char| *c == '-' || *c == '_' || u16::try_from(u32::from(*c)).is_ok_and(kotlin::is_letter_or_digit);
    let name: String = s.chars().filter(kept).collect();
    if name.is_empty() { "deck".to_string() } else { name }
}

/// What a save is: the deck, under its id and name, at a moment, and for a duplicate the deck and print it came from.
#[derive(Debug, Clone, Copy)]
pub struct Saved<'a> {
    /// The deck's id.
    pub deck_id: &'a str,
    /// Its cards.
    pub deck: &'a Deck,
    /// Its name.
    pub name: &'a str,
    /// When, epoch ms.
    pub at: i64,
    /// The deck it was duplicated from.
    pub parent_deck: Option<&'a str>,
    /// And that deck's print.
    pub parent_print: Option<&'a str>,
}

/// `next(existing, …)`: the version a save makes; none when its print is held already.
#[must_use]
pub fn next(existing: &[DeckVersion], saved: &Saved<'_>, cards: Option<Cards<'_, '_>>) -> Option<DeckVersion> {
    let print = ledger::fingerprint(saved.deck, cards);
    if existing.iter().any(|v| v.print == print) {
        return None;
    }
    let newest = existing.iter().reduce(|best, v| if v.at > best.at { v } else { best });
    let ids = |of: &[CardId]| of.iter().map(|id| id.0).collect();
    Some(DeckVersion {
        deck_id: saved.deck_id.to_string(),
        print,
        name: saved.name.to_string(),
        at: saved.at,
        main: ids(&saved.deck.main),
        extra: ids(&saved.deck.extra),
        side: ids(&saved.deck.side),
        parent: newest.map(|v| v.print.clone()).or_else(|| saved.parent_print.map(String::from)),
        parent_deck: if newest.is_none() { saved.parent_deck.map(String::from) } else { None },
        label: String::new(),
        version: VERSION,
    })
}

/// `numbered(versions)`: oldest first, numbered from 1.
#[must_use]
pub fn numbered(versions: &[DeckVersion]) -> Vec<(usize, &DeckVersion)> {
    let mut all: Vec<&DeckVersion> = versions.iter().collect();
    all.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| kotlin::compare(&a.print, &b.print)));
    all.into_iter().enumerate().map(|(i, v)| (i + 1, v)).collect()
}

/// `changedFrom(v, versions)`: the version of the same deck that `version` was changed from, with its number. A duplicate's
/// first came from another deck's, whose print is its own too, and so from none of this deck's (B74).
#[must_use]
pub fn changed_from<'a>(version: &DeckVersion, versions: &'a [DeckVersion]) -> Option<(usize, &'a DeckVersion)> {
    let parent = version.parent.as_ref().filter(|_| version.parent_deck.is_none())?;
    numbered(versions).into_iter().find(|(_, v)| v.print == *parent)
}

/// `nameOf(print, versions)`: `v3`, or that it is unknown.
#[must_use]
pub fn name_of(print: Option<&str>, versions: &[DeckVersion]) -> String {
    let found = print.and_then(|p| numbered(versions).into_iter().find(|(_, v)| v.print == p));
    found.map_or_else(|| UNKNOWN.to_string(), |(n, _)| format!("v{n}"))
}

/// `Change`: one card's change between two versions, copies in above nothing and out below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// Where.
    pub section: DeckSection,
    /// The card, by its own passcode.
    pub card: CardId,
    /// How many copies.
    pub delta: i32,
}

/// `changes(from, to, cards)`: every change by card, the Main Deck first, the most copies first.
#[must_use]
pub fn changes(from: &Deck, to: &Deck, cards: Option<Cards<'_, '_>>) -> Vec<Change> {
    let read = |id: CardId| cards.and_then(|f| f(id));
    let mut out = Vec::new();
    for section in DeckSection::ENTRIES {
        let mut own: Vec<Change> = Vec::new();
        for (ids, by) in [(from.section(section), -1), (to.section(section), 1)] {
            for card in card_identity::canonicalised(ids, read) {
                match own.iter_mut().find(|c| c.card == card) {
                    Some(c) => c.delta += by,
                    None => own.push(Change { section, card, delta: by }),
                }
            }
        }
        own.retain(|c| c.delta != 0);
        own.sort_by_key(|c| (std::cmp::Reverse(c.delta.abs()), c.card.0));
        out.extend(own);
    }
    out
}

/// `words(changes, name, most)`: the changes in a line, and how many more there are.
pub fn words(changes: &[Change], name: impl Fn(CardId) -> String, most: usize) -> String {
    if changes.is_empty() {
        return "no change by card".to_string();
    }
    let said = |c: &Change| {
        let place =
            if c.section == DeckSection::Main { String::new() } else { format!("{} ", c.section.display_name()) };
        format!("{place}{}{} {}", if c.delta > 0 { "+" } else { "\u{2212}" }, c.delta.abs(), name(c.card))
    };
    let shown = changes.iter().take(most).map(said).collect::<Vec<_>>().join(" \u{b7} ");
    if changes.len() > most { format!("{shown} \u{b7} and {} more", changes.len() - most) } else { shown }
}

/// `lineage(deckId, of)`: the decks it descends from by duplication, nearest first, each with the print it was duplicated
/// at. A circle stops.
pub fn lineage(deck_id: &str, of: impl Fn(&str) -> Vec<DeckVersion>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    let mut at = deck_id.to_string();
    loop {
        let first = of(&at).into_iter().reduce(|best, v| if v.at < best.at { v } else { best });
        let Some((parent, print)) = first.and_then(|v| v.parent_deck.zip(v.parent)) else { return out };
        if parent == deck_id || out.iter().any(|(seen, _)| *seen == parent) {
            return out;
        }
        at.clone_from(&parent);
        out.push((parent, print));
    }
}
