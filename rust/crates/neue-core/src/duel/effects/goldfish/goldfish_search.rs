//! `core/duel/effects/goldfish/GoldfishSearch.kt`'s `LineStep` and `usedBy`: one move of a line, and the cards whose
//! written effect a move used. The goldfish's search itself is a later slice.
//!
//! Parity lane: `mapper-run`.

use crate::duel::effects::card_script::FxTag;
use crate::duel::effects::fx_engine::{Done, FxMove};
use crate::duel::effects::fx_state::FxTable;

use super::kit::GoldfishKit;

/// `LineStep`: `seat` made `mv`, its choices answered with `answers` in the order they were asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineStep {
    /// `seat`.
    pub seat: i32,
    /// `move`.
    pub mv: FxMove,
    /// `answers`.
    pub answers: Vec<Vec<i32>>,
    /// `card`: the canonical passcode of the card the move is about; none for a pass or a phase.
    pub card: Option<i32>,
    /// `touched`: cards played as inert this move moved, canonical, in the order met.
    pub touched: Vec<i32>,
    /// `effects`: the cards whose written effect or procedure the move used, canonical, in the order met.
    pub effects: Vec<i32>,
}

/// `usedBy(p, before, after, kit)`: the cards `p`'s tags say were activated or summoned by procedure, canonical, read
/// on `after` else `before`, each once in the order met.
#[must_use]
pub fn used_by(p: &Done, before: &FxTable, after: &FxTable, kit: &GoldfishKit) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for tag in &p.tags {
        if tag.part != FxTag::ACTIVATE && tag.part != FxTag::PROC {
            continue;
        }
        if let Some(c) = after.code(tag.uid).or_else(|| before.code(tag.uid)).map(|c| kit.canonical(c))
            && !out.contains(&c)
        {
            out.push(c);
        }
    }
    out
}
