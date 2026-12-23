//! `core/ai/vision/ReadCards.kt`: card names read off a picture, matched to cards. The pool's own search goes first, and
//! [`name_match`] after it for what a model misread.
//!
//! Parity lane: `ai-pictures`.

use super::name_match::{self, SURE};
use crate::ai::card_words::{self, Resolved, remove_surrounding};
use crate::ai::{distinct, double_to_int};
use crate::kotlin;
use crate::model::card::Card;
use crate::search::card_index::CardIndex;

/// `ReadCards.Read`: a line as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// The card's name.
    pub name: String,
    /// How many.
    pub count: i32,
    /// The section it stood in.
    pub section: Option<String>,
}

/// `ReadCards.Match`: the card a line means.
#[derive(Debug, Clone, PartialEq)]
pub struct Match<'a> {
    /// The line.
    pub read: Read,
    /// The card.
    pub card: Option<&'a Card>,
    /// 0 to 1: 1 is the name exactly, [`SURE`] and above is taken without asking.
    pub sureness: f64,
    /// When not sure, the nearest other names.
    pub nearest: Vec<String>,
}

impl Match<'_> {
    /// `sure`.
    #[must_use]
    pub fn sure(&self) -> bool {
        self.card.is_some() && self.sureness >= SURE
    }
}

/// `ReadCards.resolve(read, index)`.
#[must_use]
pub fn resolve<'a>(read: &Read, index: &'a CardIndex) -> Match<'a> {
    let found = |card: Option<&'a Card>, sureness, nearest| Match { read: read.clone(), card, sureness, nearest };
    let name = kotlin::trim(remove_surrounding(kotlin::trim(&read.name), "[[", "]]"));
    if let Some(card) = index.by_name(name) {
        return found(Some(card), 1.0, Vec::new());
    }
    let searched = match card_words::resolve(name, index) {
        Resolved::Found { card, guessed, .. } => {
            Some((card, if guessed { name_match::score(name, &card.name) } else { 1.0 }))
        }
        Resolved::Unknown { .. } => None,
    };
    // The pool's search is sure: take it. Otherwise weigh every name by how it reads.
    if let Some((card, score)) = searched.filter(|(_, score)| *score >= SURE) {
        return found(Some(card), score, Vec::new());
    }
    let names = distinct(index.cards().iter().map(|c| c.name.clone()));
    let fuzzy = name_match::best(name, &names, 4);
    let pick = match fuzzy.first() {
        None => searched,
        Some(best) => searched
            .filter(|(_, score)| *score >= best.score)
            .or_else(|| index.by_name(&best.name).map(|c| (c, best.score))),
    };
    let (card, sureness) = pick.map_or((None, 0.0), |(c, s)| (Some(c), s));
    let nearest = if sureness < SURE {
        let others = fuzzy.into_iter().map(|s| s.name).filter(|n| card.is_none_or(|c| c.name != *n));
        others.take(3).collect()
    } else {
        Vec::new()
    };
    found(card, sureness, nearest)
}

/// `ReadCards.describe(matches)`: one line a card, marked sure, check or not found.
#[must_use]
pub fn describe(matches: &[Match]) -> String {
    let sure = matches.iter().filter(|m| m.sure()).count();
    let mut out = format!("{sure} of {} read with confidence.", matches.len());
    for (i, m) in matches.iter().enumerate() {
        let count = if m.read.count > 1 { format!("{} ", m.read.count) } else { String::new() };
        let place = m.read.section.as_ref().map(|s| format!(" [{s}]")).unwrap_or_default();
        let or = |lead: &str| {
            if m.nearest.is_empty() { String::new() } else { format!(" \u{2014} {lead}: {}", m.nearest.join("; ")) }
        };
        let line = match m.card {
            None => format!("NOT FOUND \"{}\"{}", m.read.name, or("nearest")),
            Some(c) if m.sure() => format!("ok {count}{}{place}", c.name),
            Some(c) => {
                let sure = double_to_int(m.sureness * 100.0);
                format!("CHECK \"{}\" \u{2192} {count}{}{place} ({sure}% sure){}", m.read.name, c.name, or("or"))
            }
        };
        out += &format!("\n{}. {line}", i + 1);
    }
    kotlin::trim_end(&out).to_string()
}
