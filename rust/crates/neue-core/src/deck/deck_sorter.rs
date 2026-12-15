//! `core/deck/DeckSorter.kt`: a section put in order.
//!
//! Sorting is an edit, not a view: a decklist's stored order is what goes back out to `.ydk`. The result is a
//! permutation of what came in, and a passcode the pool does not know keeps its place among the others at the end.
//! The sort is stable, as Kotlin's `sortedWith` is, so equal cards keep the order they were put in.
//!
//! [`SortMode`] is the stored settings' own enum (`stored::generated`), since the classic settings keep it by name.

use std::cmp::Ordering;

use crate::kotlin;
use crate::model::card::{Card, CardCategory, CardId, Format};
pub use crate::stored::generated::SortMode;

impl SortMode {
    /// `displayName`: the mode in the menu's words.
    #[must_use]
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Manual => "Manual",
            Self::Type => "Type",
            Self::Name => "Name",
            Self::Level => "Level",
            Self::Atk => "ATK",
            Self::Banlist => "Banlist",
        }
    }
}

/// `categoryRank`: monsters, then spells, then traps, then anything else.
fn category_rank(card: &Card) -> u8 {
    match card.category() {
        CardCategory::Monster => 0,
        CardCategory::Spell => 1,
        CardCategory::Trap => 2,
        CardCategory::Other => 3,
    }
}

/// A stat with none read as -1, so a Link monster's level and DEF sort below every number and not as zero.
fn or_less(stat: Option<i32>) -> i32 {
    stat.unwrap_or(-1)
}

fn by_name(a: &Card, b: &Card) -> Ordering {
    kotlin::compare(&a.name, &b.name)
}

fn compare(mode: SortMode, format: Format, a: &Card, b: &Card) -> Ordering {
    match mode {
        SortMode::Type => category_rank(a)
            .cmp(&category_rank(b))
            .then_with(|| or_less(b.level).cmp(&or_less(a.level)))
            .then_with(|| by_name(a, b)),
        SortMode::Name => by_name(a, b),
        SortMode::Level => or_less(b.level).cmp(&or_less(a.level)).then_with(|| by_name(a, b)),
        SortMode::Atk => or_less(b.atk).cmp(&or_less(a.atk)).then_with(|| by_name(a, b)),
        // Forbidden first: the cards a deck check will stop on, at the top.
        SortMode::Banlist => {
            a.ban_status(format).max_copies().cmp(&b.ban_status(format).max_copies()).then_with(|| by_name(a, b))
        }
        SortMode::Manual => Ordering::Equal,
    }
}

/// `sort`: `ids` in `mode`'s order, the cards `cards` does not know after the rest in their own order. Manual, and a
/// list of fewer than two, come back as they went in.
pub fn sort<'a>(
    ids: &[CardId],
    cards: impl Fn(CardId) -> Option<&'a Card>,
    mode: SortMode,
    format: Format,
) -> Vec<CardId> {
    if mode == SortMode::Manual || ids.len() < 2 {
        return ids.to_vec();
    }
    let mut known: Vec<(CardId, &Card)> = Vec::new();
    let mut unknown: Vec<CardId> = Vec::new();
    for id in ids {
        match cards(*id) {
            Some(card) => known.push((*id, card)),
            None => unknown.push(*id),
        }
    }
    known.sort_by(|(_, a), (_, b)| compare(mode, format, a, b));
    known.into_iter().map(|(id, _)| id).chain(unknown).collect()
}
