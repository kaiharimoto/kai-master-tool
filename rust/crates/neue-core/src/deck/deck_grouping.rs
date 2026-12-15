//! `core/deck/DeckGrouping.kt`: a section's copies collapsed into one entry a card, for display only. The deck stays
//! an ordered multiset, since that is what a `.ydk` file is.

use crate::model::card::CardId;

/// `CardStack`: one card and how many copies of it a section holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardStack {
    /// The passcode.
    pub id: CardId,
    /// Its copies.
    pub count: usize,
    /// Where the first copy sits, so a stack can still point back at the list.
    pub first_index: usize,
}

/// `stacks`: one stack a passcode, in the order each first appears, as the deck lists them.
#[must_use]
pub fn stacks(section: &[CardId]) -> Vec<CardStack> {
    let mut out: Vec<CardStack> = Vec::new();
    for (index, id) in section.iter().enumerate() {
        match out.iter_mut().find(|stack| stack.id == *id) {
            Some(stack) => stack.count += 1,
            None => out.push(CardStack { id: *id, count: 1, first_index: index }),
        }
    }
    out
}
