//! `core/deck/DeckValidator.kt`, with `DeckEditor`'s copy limit and section rule: a decklist against tournament rules.

use super::ban_source::BanSource;
use super::legality;
use crate::model::card::{Card, CardId, Format};
use crate::model::card_identity;
use crate::model::deck::{Deck, DeckSection};
use crate::model::unknown_card;

/// `IssueSeverity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueSeverity {
    /// Not legal as it stands.
    Error,
    /// Legal, but worth a word.
    Warning,
}

/// `DeckIssue`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckIssue {
    /// How bad.
    pub severity: IssueSeverity,
    /// In words.
    pub message: String,
    /// The section it is about.
    pub section: Option<DeckSection>,
    /// The card it is about.
    pub card: Option<CardId>,
}

/// `DeckValidation`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeckValidation {
    /// Every issue, in the order found.
    pub issues: Vec<DeckIssue>,
}

impl DeckValidation {
    /// `isLegal`: no errors.
    #[must_use]
    pub fn is_legal(&self) -> bool {
        self.issues.iter().all(|i| i.severity != IssueSeverity::Error)
    }
}

/// `DeckEditor.copyLimit`: the list's copies, three at most.
#[must_use]
pub fn copy_limit(card: &Card, format: Format, limits: Option<&dyn BanSource>) -> usize {
    limits.map_or_else(|| card.ban_status(format), |l| l.status_of(card)).max_copies().min(3)
}

/// `DeckEditor.sectionAccepts`: the Side Deck holds anything; the Extra Deck its cards, the Main Deck the rest. Of a number the
/// card list does not know nobody can say: anywhere.
#[must_use]
pub fn section_accepts(card: &Card, section: DeckSection) -> bool {
    if unknown_card::holds(card) {
        return true;
    }
    match section {
        DeckSection::Side => true,
        DeckSection::Extra => card.is_extra_deck(),
        DeckSection::Main => !card.is_extra_deck(),
    }
}

fn error(message: String, section: Option<DeckSection>, card: Option<CardId>) -> DeckIssue {
    DeckIssue { severity: IssueSeverity::Error, message, section, card }
}

/// `DeckValidator.validate`: sizes, then each card once (by card, not printing): copies, release, playable, section.
pub fn validate<'a>(
    deck: &Deck,
    cards: impl Fn(CardId) -> Option<&'a Card>,
    format: Format,
    as_of: Option<&str>,
    limits: Option<&dyn BanSource>,
) -> DeckValidation {
    let mut issues = Vec::new();
    for section in DeckSection::ENTRIES {
        let n = deck.section(section).len();
        if n < section.min_size() {
            issues.push(error(
                format!("{} Deck has {n} cards, minimum is {}.", section.display_name(), section.min_size()),
                Some(section),
                None,
            ));
        }
        if n > section.max_size() {
            issues.push(error(
                format!("{} Deck has {n} cards, maximum is {}.", section.display_name(), section.max_size()),
                Some(section),
                None,
            ));
        }
    }
    let mut distinct: Vec<CardId> = Vec::new();
    for id in deck.main.iter().chain(&deck.extra).chain(&deck.side) {
        if !distinct.contains(id) {
            distinct.push(*id);
        }
    }
    let mut seen: Vec<CardId> = Vec::new();
    for id in distinct {
        let Some(card) = cards(id) else {
            issues.push(error(format!("Passcode {} is not in the card database.", id.0), None, Some(id)));
            continue;
        };
        if seen.contains(&card.id) {
            continue;
        }
        seen.push(card.id);
        let copies = card_identity::copies_of_card(deck, card);
        let limit = copy_limit(card, format, limits);
        if copies > limit {
            let label = if limit == 0 { "is Forbidden".to_string() } else { format!("is limited to {limit}") };
            let on = limits.and_then(BanSource::label).map(|l| format!(" on the {l}")).unwrap_or_default();
            issues.push(error(format!("{} {label}{on}, deck has {copies}.", card.name), None, Some(id)));
        }
        if card.is_playable()
            && let Some(problem) = legality::problem(card, format, as_of)
        {
            issues.push(error(problem, None, Some(id)));
        }
        if !card.is_playable() {
            issues.push(error(format!("{} cannot be included in a deck.", card.name), None, Some(id)));
        }
        let passcodes = card.passcodes();
        for section in DeckSection::ENTRIES {
            if deck.section(section).iter().any(|p| passcodes.contains(p)) && !section_accepts(card, section) {
                issues.push(error(
                    format!("{} cannot be in the {} Deck.", card.name, section.display_name()),
                    Some(section),
                    Some(id),
                ));
            }
        }
    }
    if deck.main.len() > 40 {
        issues.push(DeckIssue {
            severity: IssueSeverity::Warning,
            message: format!("Main Deck is {} cards; 40 maximises consistency.", deck.main.len()),
            section: Some(DeckSection::Main),
            card: None,
        });
    }
    DeckValidation { issues }
}
