//! `core/deck/DeckEditor.kt`: every change to a decklist goes through here.
//!
//! Each function takes a deck and returns a new one, or the reason it would not: undo, a drop, a right-click and a
//! stepper all edit through the same rules. The copy limit and the sections a card may stand in are [`copy_limit`] and
//! [`section_accepts`], ported with the validator that reads them (R1).
//!
//! A position or a count is Kotlin's `Int` and may be anything, negative or past the end: each is taken as an `i32`
//! and read the way Kotlin reads it, so a drop before the first card lands first and a stepper below nothing takes
//! everything out.

use super::ban_source::BanSource;
use super::deck_validator::{copy_limit, section_accepts};
use crate::model::card::{BanStatus, Card, CardId, Format};
use crate::model::card_identity;
use crate::model::deck::{Deck, DeckSection};

/// `RejectionReason`: why an edit could not be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectionReason {
    /// The section is already at its largest.
    SectionFull,
    /// Adding would pass the copies allowed of this card across the whole deck.
    CopyLimit,
    /// An Extra Deck card in the Main Deck, or the other way round.
    WrongSection,
    /// A token or a skill: no deck card.
    NotPlayable,
    /// The card was not where it was taken from.
    NotPresent,
}

impl RejectionReason {
    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::SectionFull => "SECTION_FULL",
            Self::CopyLimit => "COPY_LIMIT",
            Self::WrongSection => "WRONG_SECTION",
            Self::NotPlayable => "NOT_PLAYABLE",
            Self::NotPresent => "NOT_PRESENT",
        }
    }
}

/// `DeckEdit`: an edit made, with a deck every rule allows, or refused, with why and the card it was about (none when
/// what was missing was a card; boxed, since a card is large and a refusal rare).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeckEdit {
    /// `Applied`.
    Applied(Deck),
    /// `Rejected`.
    Rejected(RejectionReason, Option<Box<Card>>),
}

fn rejected(reason: RejectionReason, card: &Card) -> DeckEdit {
    DeckEdit::Rejected(reason, Some(Box::new(card.clone())))
}

fn not_present() -> DeckEdit {
    DeckEdit::Rejected(RejectionReason::NotPresent, None)
}

/// `index in list.indices`: the position, when it is one of the list's.
fn index_in(index: i32, len: usize) -> Option<usize> {
    usize::try_from(index).ok().filter(|i| *i < len)
}

/// `index.coerceIn(0, len)`: a place to insert at, from before the first to after the last.
fn coerced(index: i32, len: usize) -> usize {
    usize::try_from(index).map_or(0, |i| i.min(len))
}

/// A count as Kotlin's `Int` arithmetic holds it, wide enough that no sum here can overflow.
fn signed(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

/// `add`: a copy at the end of `section`. Kotlin's default section is the card's own ([`Card::required_section`]).
#[must_use]
pub fn add(deck: &Deck, card: &Card, section: DeckSection, format: Format, limits: Option<&dyn BanSource>) -> DeckEdit {
    let end = i32::try_from(deck.section(section).len()).unwrap_or(i32::MAX);
    add_at(deck, card, section, end, format, limits)
}

/// `addAt`: a copy at an exact place, checked in Kotlin's order: playable, the section, room, then the copies of the
/// card in the whole deck, by card and not by printing.
#[must_use]
pub fn add_at(
    deck: &Deck,
    card: &Card,
    section: DeckSection,
    index: i32,
    format: Format,
    limits: Option<&dyn BanSource>,
) -> DeckEdit {
    if !card.is_playable() {
        return rejected(RejectionReason::NotPlayable, card);
    }
    if !section_accepts(card, section) {
        return rejected(RejectionReason::WrongSection, card);
    }
    let contents = deck.section(section);
    if contents.len() >= section.max_size() {
        return rejected(RejectionReason::SectionFull, card);
    }
    let limit = copy_limit(card, format, limits);
    if card_identity::copies_of_card(deck, card) >= limit {
        return rejected(RejectionReason::CopyLimit, card);
    }
    let mut cards = contents.to_vec();
    cards.insert(coerced(index, contents.len()), card.id);
    DeckEdit::Applied(deck.with(section, cards))
}

/// `remove`: the last copy of exactly this passcode in `section`, so repeated taps feel stable.
#[must_use]
pub fn remove(deck: &Deck, id: CardId, section: DeckSection) -> DeckEdit {
    let contents = deck.section(section);
    let Some(index) = contents.iter().rposition(|each| *each == id) else { return not_present() };
    let mut cards = contents.to_vec();
    cards.remove(index);
    DeckEdit::Applied(deck.with(section, cards))
}

/// `removeAt`: the copy at an exact place.
#[must_use]
pub fn remove_at(deck: &Deck, section: DeckSection, index: i32) -> DeckEdit {
    let contents = deck.section(section);
    let Some(index) = index_in(index, contents.len()) else { return not_present() };
    let mut cards = contents.to_vec();
    cards.remove(index);
    DeckEdit::Applied(deck.with(section, cards))
}

/// Whether `id` is a printing of `card`.
fn is_of(card: &Card, id: CardId) -> bool {
    card.id == id || card.alternate_ids.contains(&id)
}

/// `move`: one copy of the card, whichever printing the deck holds, from one section to the end of another, as one edit. The same section
/// is no edit at all; the destination is checked before the source. Kotlin's `format` is not read, and is left out.
#[must_use]
pub fn move_copy(deck: &Deck, card: &Card, from: DeckSection, to: DeckSection) -> DeckEdit {
    if from == to {
        // Kotlin says that it moved one that is not there.
        let there = deck.section(from).iter().any(|id| is_of(card, *id));
        return if there { DeckEdit::Applied(deck.clone()) } else { not_present() };
    }
    if !section_accepts(card, to) {
        return rejected(RejectionReason::WrongSection, card);
    }
    if deck.section(to).len() >= to.max_size() {
        return rejected(RejectionReason::SectionFull, card);
    }
    // The very printing named, else any of the card's: it keeps the artwork it has (B21).
    let source = deck.section(from);
    let other = || source.iter().rev().copied().find(|id| is_of(card, *id));
    let held = if source.contains(&card.id) { card.id } else { other().unwrap_or(card.id) };
    let removed = remove(deck, held, from);
    let DeckEdit::Applied(removed) = removed else { return removed };
    // The copies are as many as before, so the list cannot refuse a move.
    let mut target = removed.section(to).to_vec();
    target.push(held);
    DeckEdit::Applied(removed.with(to, target))
}

/// `reorder`: the copy at `from_index` taken out and put back at `to_index`, both places in the section.
#[must_use]
pub fn reorder(deck: &Deck, section: DeckSection, from_index: i32, to_index: i32) -> DeckEdit {
    let contents = deck.section(section);
    let (Some(from), Some(to)) = (index_in(from_index, contents.len()), index_in(to_index, contents.len())) else {
        return not_present();
    };
    let mut cards = contents.to_vec();
    let moved = cards.remove(from);
    cards.insert(to, moved);
    DeckEdit::Applied(deck.with(section, cards))
}

/// `reorderTo`: the copy at `from_index` put before what stands at `insert_before` now, which may be the end. A drop to
/// the right lands one place earlier once the card is lifted; a drop onto itself is no edit.
#[must_use]
pub fn reorder_to(deck: &Deck, section: DeckSection, from_index: i32, insert_before: i32) -> DeckEdit {
    let contents = deck.section(section);
    let Some(from) = index_in(from_index, contents.len()) else { return not_present() };
    let Some(before) = usize::try_from(insert_before).ok().filter(|i| *i <= contents.len()) else {
        return not_present();
    };
    let target = if before > from { before - 1 } else { before };
    if target == from {
        return DeckEdit::Applied(deck.clone());
    }
    let mut cards = contents.to_vec();
    let moved = cards.remove(from);
    cards.insert(target, moved);
    DeckEdit::Applied(deck.with(section, cards))
}

/// `moveAt`: the copy at `from_index` into another section before `insert_before`, as one edit. Within a section it is
/// [`reorder_to`], whatever card is named; across, the copy there must be one of the card's printings, which it keeps. Kotlin's
/// `format` is not read, and is left out.
#[must_use]
pub fn move_at(
    deck: &Deck,
    card: &Card,
    from: DeckSection,
    from_index: i32,
    to: DeckSection,
    insert_before: i32,
) -> DeckEdit {
    if from == to {
        return reorder_to(deck, from, from_index, insert_before);
    }
    let source = deck.section(from);
    let Some(index) = index_in(from_index, source.len()).filter(|i| source.get(*i).is_some_and(|id| is_of(card, *id)))
    else {
        return not_present();
    };
    if !section_accepts(card, to) {
        return rejected(RejectionReason::WrongSection, card);
    }
    if deck.section(to).len() >= to.max_size() {
        return rejected(RejectionReason::SectionFull, card);
    }
    let mut cards = source.to_vec();
    cards.remove(index);
    let removed = deck.with(from, cards);
    // The copies are as many as before, so the list cannot refuse a move.
    let mut target = removed.section(to).to_vec();
    target.insert(coerced(insert_before, target.len()), source[index]);
    DeckEdit::Applied(removed.with(to, target))
}

/// `setCount`: the card's copies in `section` set to `count`, held to what the section's room and the list allow
/// rather than refused. Every printing of the card is a copy of it; they stay where the first stood, each with its
/// printing, and a new copy takes the printing of the last.
#[must_use]
pub fn set_count(
    deck: &Deck,
    card: &Card,
    section: DeckSection,
    count: i32,
    format: Format,
    limits: Option<&dyn BanSource>,
) -> DeckEdit {
    if !card.is_playable() {
        return rejected(RejectionReason::NotPlayable, card);
    }
    if !section_accepts(card, section) {
        return rejected(RejectionReason::WrongSection, card);
    }
    let contents = deck.section(section);
    let printings = card.passcodes();
    let here: Vec<CardId> = contents.iter().copied().filter(|id| printings.contains(id)).collect();
    let elsewhere = signed(card_identity::copies_of_card(deck, card)) - signed(here.len());
    let room = signed(section.max_size()) - (signed(contents.len()) - signed(here.len()));
    let allowed = signed(copy_limit(card, format, limits)) - elsewhere;
    let target = i64::from(count).clamp(0, room.min(allowed).max(0));
    let target = usize::try_from(target).unwrap_or(0);

    let without: Vec<CardId> = contents.iter().copied().filter(|id| !printings.contains(id)).collect();
    let insert_at = contents.iter().position(|id| printings.contains(id)).unwrap_or(without.len());
    let copies: Vec<CardId> = if target <= here.len() {
        here[..target].to_vec()
    } else {
        let last = here.last().copied().unwrap_or(card.id);
        here.iter().copied().chain(std::iter::repeat_n(last, target - here.len())).collect()
    };
    let at = insert_at.min(without.len());
    let mut rebuilt = without[..at].to_vec();
    rebuilt.extend(copies);
    rebuilt.extend_from_slice(&without[at..]);
    DeckEdit::Applied(deck.with(section, rebuilt))
}

/// `removeAll`: every copy of exactly this passcode, from every section.
#[must_use]
pub fn remove_all(deck: &Deck, id: CardId) -> DeckEdit {
    let mut out = deck.clone();
    for section in DeckSection::ENTRIES {
        let kept = out.section(section).iter().copied().filter(|each| *each != id).collect();
        out = out.with(section, kept);
    }
    DeckEdit::Applied(out)
}

/// `remainingCopies`: how many more copies the list allows, none below zero.
#[must_use]
pub fn remaining_copies(deck: &Deck, card: &Card, format: Format, limits: Option<&dyn BanSource>) -> usize {
    copy_limit(card, format, limits).saturating_sub(card_identity::copies_of_card(deck, card))
}

/// `isForbidden`: banned outright by the list given, else by the pool's in `format`.
#[must_use]
pub fn is_forbidden(card: &Card, format: Format, limits: Option<&dyn BanSource>) -> bool {
    limits.map_or_else(|| card.ban_status(format), |l| l.status_of(card)) == BanStatus::Forbidden
}
