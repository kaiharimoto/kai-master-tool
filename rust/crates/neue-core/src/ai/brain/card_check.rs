//! `core/ai/brain/CardCheck.kt`: a card entry checked against the card itself: every card it names is one the pool knows
//! and one the deck holds. A card this version of the deck does not hold makes it stale, never refuted.
//!
//! Parity lane: `ai-line-check`.

use crate::ai::distinct;
use crate::ai::playbook::playbook::{Kind, Play};

use super::brain_items::BrainState;

/// `CardCheck.Reading`, and `RulingCheck.Reading`: a state and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// `state`.
    pub state: BrainState,
    /// `why`.
    pub why: String,
}

impl Reading {
    pub(super) fn new(state: BrainState, why: impl Into<String>) -> Self {
        Self { state, why: why.into() }
    }
}

/// `CardCheck.read(p, known, holds)`: `p`'s cards read; none when `p` is no card entry.
#[must_use]
pub fn read(p: &Play, known: &dyn Fn(&str) -> bool, holds: &dyn Fn(&str) -> bool) -> Option<Reading> {
    if p.kind != Kind::Card {
        return None;
    }
    let named = distinct(p.all_cards());
    let but = |test: &dyn Fn(&str) -> bool| -> Vec<String> { named.iter().filter(|n| !test(n)).cloned().collect() };
    let (unknown, absent) = (but(known), but(holds));
    Some(if named.is_empty() {
        Reading::new(BrainState::Said, "it names no card")
    } else if !unknown.is_empty() {
        Reading::new(BrainState::Uncheckable, format!("no card is called {}", unknown.join(", ")))
    } else if !absent.is_empty() {
        Reading::new(BrainState::Stale, format!("{} not in this version of the deck", absent.join(", ")))
    } else {
        let held = named.join(", ");
        Reading::new(BrainState::Shown, format!("the deck holds {held}; the rest of what it says is not measured yet"))
    })
}
