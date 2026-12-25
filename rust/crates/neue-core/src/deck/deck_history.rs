//! `core/deck/DeckHistory.kt`: one step of the undo history, in words.
//!
//! The undo stack keeps whole decks, not edits, so what a step was is read back off the decks either side of it:
//! cards in, cards out, a card moved between sections, a section reordered, or, when the cards did not change, the
//! groups, the hand goals or the deck itself. Every list here is in the order the cards first appear, as Kotlin's
//! `groupingBy` and `groupBy` keep it.

use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::{Deck, DeckSection};

/// Each distinct item and how often it comes, in the order each first comes: `groupingBy { it }.eachCount()` and
/// `groupBy { it }`'s sizes.
fn tally<T: PartialEq + Copy>(items: impl IntoIterator<Item = T>) -> Vec<(T, usize)> {
    let mut out: Vec<(T, usize)> = Vec::new();
    for item in items {
        match out.iter_mut().find(|(seen, _)| *seen == item) {
            Some((_, n)) => *n += 1,
            None => out.push((item, 1)),
        }
    }
    out
}

fn count_of(tallied: &[(CardId, usize)], id: CardId) -> i64 {
    tallied.iter().find(|(seen, _)| *seen == id).map_or(0, |(_, n)| i64::try_from(*n).unwrap_or(i64::MAX))
}

/// `MutableList.remove(element)`: the first item equal to `item`.
fn remove_first<T: PartialEq>(list: &mut Vec<T>, item: &T) {
    if let Some(at) = list.iter().position(|each| each == item) {
        list.remove(at);
    }
}

/// How many, when more than one: `2× `.
fn times(n: usize) -> String {
    if n > 1 { format!("{n}\u{d7} ") } else { String::new() }
}

/// Where, when not the Main Deck: ` (side)`.
fn place(section: DeckSection) -> String {
    if section == DeckSection::Main {
        String::new()
    } else {
        format!(" ({})", kotlin::lowercase(section.display_name()))
    }
}

/// What a copy gone and a copy come are of one another.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The same copy in another section.
    Moved,
    /// The same card in the same section, in another artwork.
    Drawn,
    /// Both.
    MovedAndDrawn,
}

/// `describe`: the step from `before` to `after` in words. `name` names a passcode; one it cannot is said by number.
#[must_use]
pub fn describe(
    before: &Deck,
    after: &Deck,
    groups_changed: bool,
    deck_changed: bool,
    goals_changed: bool,
    name: impl Fn(CardId) -> Option<String>,
) -> String {
    let n = |id: CardId| name(id).unwrap_or_else(|| id.0.to_string());
    if deck_changed {
        return if after.total_cards() == 0 {
            "Started a new deck".to_string()
        } else {
            format!("Opened a deck of {}", after.total_cards())
        };
    }
    let mut gained: Vec<(CardId, DeckSection)> = Vec::new();
    let mut lost: Vec<(CardId, DeckSection)> = Vec::new();
    for section in DeckSection::ENTRIES {
        let b = tally(before.section(section).iter().copied());
        let a = tally(after.section(section).iter().copied());
        let mut keys: Vec<CardId> = b.iter().map(|(id, _)| *id).collect();
        for (id, _) in &a {
            if !keys.contains(id) {
                keys.push(*id);
            }
        }
        for id in keys {
            let d = count_of(&a, id) - count_of(&b, id);
            for _ in 0..d.max(0) {
                gained.push((id, section));
            }
            for _ in 0..(-d).max(0) {
                lost.push((id, section));
            }
        }
    }
    // An alternate artwork has a passcode of its own and is the same card, by the one name of both (B21).
    let same = |a: CardId, b: CardId| name(a).is_some_and(|of| name(b) == Some(of));
    // A card out of one section and into another is a move.
    let mut moves: Vec<(CardId, DeckSection, DeckSection)> = Vec::new();
    let mut artworks: Vec<(CardId, DeckSection)> = Vec::new();
    for step in [Step::Moved, Step::Drawn, Step::MovedAndDrawn] {
        for out in lost.clone() {
            let alike = |g: &(CardId, DeckSection)| match step {
                Step::Moved => g.0 == out.0 && g.1 != out.1,
                Step::Drawn => g.1 == out.1 && same(g.0, out.0),
                Step::MovedAndDrawn => g.1 != out.1 && same(g.0, out.0),
            };
            let Some(into) = gained.iter().copied().find(alike) else { continue };
            if step == Step::Drawn {
                artworks.push(into);
            } else {
                moves.push((into.0, out.1, into.1));
            }
            remove_first(&mut lost, &out);
            remove_first(&mut gained, &into);
        }
    }
    let mut parts: Vec<String> = Vec::new();
    for ((id, _, to), all) in tally(moves.iter().copied()) {
        parts.push(format!("{}{} to {}", times(all), n(id), kotlin::lowercase(to.display_name())));
    }
    for ((id, section), all) in tally(gained.iter().copied()) {
        parts.push(format!("+ {}{}{}", times(all), n(id), place(section)));
    }
    for ((id, section), all) in tally(lost.iter().copied()) {
        parts.push(format!("\u{2212} {}{}{}", times(all), n(id), place(section)));
    }
    for ((id, section), all) in tally(artworks.iter().copied()) {
        parts.push(format!("Another artwork of {}{}{}", times(all), n(id), place(section)));
    }
    let reordered = DeckSection::ENTRIES.into_iter().find(|s| before.section(*s) != after.section(*s));
    match (parts.as_slice(), reordered) {
        ([only], _) if !moves.is_empty() && gained.is_empty() && lost.is_empty() && artworks.is_empty() => {
            format!("Moved {only}")
        }
        ([only], _) => only.clone(),
        ([first, rest @ ..], _) => format!("{first}, and {} more", rest.len()),
        ([], Some(section)) => format!("Reordered the {} deck", kotlin::lowercase(section.display_name())),
        ([], None) if goals_changed => "Changed the hand goals".to_string(),
        ([], None) if groups_changed => "Changed the groups".to_string(),
        ([], None) => "No change".to_string(),
    }
}

/// `addedAt`: where the copy an add put into a section landed: the first place `before` and `after` differ, or the
/// end. None when the section did not grow by one, which is an add the deck refused.
#[must_use]
pub fn added_at(before: &[CardId], after: &[CardId]) -> Option<usize> {
    if after.len() != before.len() + 1 {
        return None;
    }
    Some((0..before.len()).find(|i| before.get(*i) != after.get(*i)).unwrap_or(before.len()))
}
