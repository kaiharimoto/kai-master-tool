//! `core/ai/swarm/EffectsPlan.kt`: which field cards' effects a campaign may have written today: only those the person asked
//! for, within its budget, the ones that unblock the most checks first.
//!
//! Parity lane: `swarm-campaign`.

use super::campaign::EffectsBudget;
use crate::ai::{double_to_long, long_to_double};
use crate::kotlin;

/// `EffectsPlan.Card`: a card with no written effect, and how many checks it blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// Its passcode.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// The checks it blocks.
    pub unblocks: i32,
}

/// What was written already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Written {
    /// Today.
    pub today: i32,
    /// In all.
    pub total: i32,
}

/// `EffectsPlan.next(cards, budget, writtenToday, writtenTotal, asked, allowed)`.
#[must_use]
pub fn next<'a>(
    cards: &'a [Card],
    budget: &EffectsBudget,
    written: Written,
    asked: &[i32],
    allowed: bool,
) -> Vec<&'a Card> {
    if !allowed {
        return Vec::new();
    }
    let day = budget.per_day.wrapping_sub(written.today).max(0);
    let total = if budget.total <= 0 { i32::MAX } else { budget.total.wrapping_sub(written.total).max(0) };
    let mut out: Vec<&Card> = cards.iter().filter(|c| asked.contains(&c.id)).collect();
    out.sort_by(|a, b| b.unblocks.cmp(&a.unblocks).then(a.id.cmp(&b.id)));
    out.truncate(usize::try_from(day.min(total)).unwrap_or(0));
    out
}

/// `EffectsPlan.words(cards, decks, dollars)`: the start card's line.
#[must_use]
pub fn words(cards: i32, decks: i32, dollars: Option<f64>) -> String {
    let cost = dollars.map_or_else(
        || ", at a cost the app cannot price".to_string(),
        |d| format!(", about ${}", kotlin::double_to_string(long_to_double(double_to_long(d * 100.0)) / 100.0)),
    );
    format!("Write the effects of {cards} cards across {decks} field decks{cost}")
}
