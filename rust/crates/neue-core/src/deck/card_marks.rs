//! `core/deck/CardMarks.kt`: what stands in a card's top-left corner. One mark at most, in this order: a card in the
//! deck that fails a check of its own under the rules in force wears an inverted cross with the issue's words; in
//! Genesys, the card's points; else the list's `0`, `1` or `2`, Forbidden always and the others when the Limit marks
//! setting asks.

use super::deck_rules::DeckRules;
use super::deck_validator::{DeckValidation, IssueSeverity, section_accepts};
use crate::model::card::{BanStatus, Card, CardId};
use crate::model::card_identity;
use crate::model::deck::{Deck, DeckSection};

/// `CornerMark`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CornerMark {
    /// `Fails`: the card fails where it stands, in the issues' words.
    Fails(String),
    /// `Points`: its Genesys points.
    Points(i32),
    /// `Limit`: the copies the list allows.
    Limit(usize),
}

/// `CardFailures`: the deck's failures by card, read off the validation of the rules in force. A card misplaced in a
/// section fails there only; anything else that names a card fails every copy of it, any printing.
#[derive(Debug, Clone, Default)]
pub struct CardFailures {
    /// Each card's failures wherever it stands, by canonical passcode, in the order first found.
    whole: Vec<(CardId, Vec<String>)>,
    /// A card's failures in one section only.
    placed: Vec<((CardId, DeckSection), Vec<String>)>,
}

/// Equal failures are equal whatever order the cards were found in, as Kotlin's maps are; each card's words keep
/// their order.
impl PartialEq for CardFailures {
    fn eq(&self, other: &Self) -> bool {
        fn same<K: PartialEq>(a: &[(K, Vec<String>)], b: &[(K, Vec<String>)]) -> bool {
            a.len() == b.len()
                && a.iter().all(|(k, words)| b.iter().any(|(other, theirs)| other == k && theirs == words))
        }
        same(&self.whole, &other.whole) && same(&self.placed, &other.placed)
    }
}

impl Eq for CardFailures {}

/// The words kept under `key`, a new key last.
fn push<K: PartialEq>(map: &mut Vec<(K, Vec<String>)>, key: K, words: &str) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some((_, list)) => list.push(words.to_string()),
        None => map.push((key, vec![words.to_string()])),
    }
}

impl CardFailures {
    /// `NONE`.
    pub const NONE: Self = Self { whole: Vec::new(), placed: Vec::new() };

    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.whole.is_empty() && self.placed.is_empty()
    }

    /// `of(card, section)`: why `card` fails where it stands, its words a space apart; none for a card drawn outside the
    /// deck and failing only where it stands, or failing nowhere.
    #[must_use]
    pub fn of(&self, card: &Card, section: Option<DeckSection>) -> Option<String> {
        let mut why: Vec<&str> = Vec::new();
        if let Some((_, words)) = self.whole.iter().find(|(id, _)| *id == card.id) {
            why.extend(words.iter().map(String::as_str));
        }
        if let Some(section) = section
            && let Some((_, words)) = self.placed.iter().find(|(key, _)| *key == (card.id, section))
        {
            why.extend(words.iter().map(String::as_str));
        }
        (!why.is_empty()).then(|| why.join(" "))
    }

    /// `cards`: the cards, by canonical passcode, that fail anywhere.
    #[must_use]
    pub fn cards(&self) -> Vec<CardId> {
        let mut out: Vec<CardId> = self.whole.iter().map(|(id, _)| *id).collect();
        for ((id, _), _) in &self.placed {
            if !out.contains(id) {
                out.push(*id);
            }
        }
        out
    }

    /// `of(validation, cards)`: the errors that name a card the pool knows, by card. Warnings and whole-deck errors
    /// mark nothing: they are no one card's fault.
    pub fn of_validation<'a>(validation: &DeckValidation, cards: impl Fn(CardId) -> Option<&'a Card>) -> Self {
        let mut out = Self::NONE;
        for issue in validation.issues.iter().filter(|i| i.severity == IssueSeverity::Error) {
            let Some(id) = issue.card else { continue };
            let Some(card) = cards(id) else { continue };
            let key = card_identity::canonical(id, &cards);
            match issue.section {
                // In a section the card may not stand in: that section's copies only.
                Some(section) if !section_accepts(card, section) => {
                    push(&mut out.placed, (key, section), &issue.message);
                }
                _ => push(&mut out.whole, key, &issue.message),
            }
        }
        out
    }

    /// `of(rules, deck, cards, today)`: `rules` checked on `deck` on `today`, by card.
    pub fn of_rules<'a>(
        rules: &DeckRules,
        deck: &Deck,
        cards: impl Fn(CardId) -> Option<&'a Card> + Copy,
        today: &str,
    ) -> Self {
        Self::of_validation(&rules.validate(deck, cards, today), cards)
    }
}

/// `CardMarks`: every corner mark the builder draws, from the rules in force and the deck's failures.
#[derive(Default)]
pub struct CardMarks {
    /// The rules in force.
    pub rules: DeckRules,
    /// The deck's failures under them.
    pub failures: CardFailures,
}

impl CardMarks {
    /// `of`: `card`'s corner mark. `section` is where it stands in the deck, none for a card drawn anywhere else; only
    /// a card in the deck can fail. `limit_marks` is the setting that shows Limited and Semi-Limited too.
    #[must_use]
    pub fn of(&self, card: &Card, section: Option<DeckSection>, limit_marks: bool) -> Option<CornerMark> {
        if section.is_some()
            && let Some(why) = self.failures.of(card, section)
        {
            return Some(CornerMark::Fails(why));
        }
        if self.rules.genesys_cap.is_some() {
            return card.genesys_points.filter(|p| *p > 0).map(CornerMark::Points);
        }
        let status = self.rules.status_of(card);
        let copies = status.max_copies();
        (status != BanStatus::Unlimited && (copies == 0 || limit_marks)).then_some(CornerMark::Limit(copies))
    }
}
