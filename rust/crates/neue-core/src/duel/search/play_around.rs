//! `core/duel/search/PlayAround.kt`: the play-around set, positions whose right first move depends on the other seat
//! not seeing your hand, each with its known answer. Every card is a reference card.
//!
//! Parity lane: `search-turn`.

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::effects::fx_engine::{self, FxMove};
use crate::duel::effects::fx_ref::{self, Layout, Side, Slot};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::state::ZoneKind;

use super::turn_search::TurnStep;

/// `PlayAround.Position`: seat 0 to move in its Main Phase 1; `bait` the card to lead with, `key` the card that
/// matters, played once the other seat's `answer` is spent on the bait.
#[derive(Debug, Clone)]
pub struct Position {
    /// `id`.
    pub id: String,
    /// `about`.
    pub about: String,
    /// `table`.
    pub table: FxTable,
    /// `bait`.
    pub bait: i32,
    /// `key`.
    pub key: i32,
    /// `answer`.
    pub answer: i32,
}

impl Position {
    /// `lead(code)`: the first move that activates or summons `code` from seat 0's hand.
    ///
    /// # Panics
    ///
    /// No such move, where Kotlin throws.
    #[must_use]
    pub fn lead(&self, code: i32) -> FxMove {
        fx_ref::uids(&self.table, code, 0)
            .into_iter()
            .find_map(|u| {
                fx_engine::moves(&self.table, 0).into_iter().find(|m| match m {
                    FxMove::Activate { uid, .. } | FxMove::NormalSummon { uid, .. } => *uid == u,
                    _ => false,
                })
            })
            .expect("a move that leads with the card")
    }

    /// `plays(steps, code, seat)`: the index of the first activation of `code`'s card by `seat`, -1 for none.
    #[must_use]
    pub fn plays(steps: &[TurnStep], code: i32, seat: i32) -> i32 {
        steps
            .iter()
            .position(|st| {
                matches!(st, TurnStep::Move { seat: s, mv: FxMove::Activate { .. }, card: Some(c), .. } if *s == seat && *c == code)
            })
            .map_or(-1, |i| i32::try_from(i).expect("a line"))
    }
}

/// `PlayAround.bait`: lead with the bait, so Ward is spent before Oath brings Knight to beat Warden.
#[must_use]
pub fn bait() -> Position {
    let facts = fx_ref::facts();
    let book = fx_ref::book(&facts);
    let you = Side {
        hand: vec![fx_ref::CALL, fx_ref::OATH],
        deck: vec![fx_ref::SCOUT, fx_ref::KNIGHT, fx_ref::PAWN],
        ..Side::default()
    };
    let them = Side {
        hand: vec![fx_ref::WARD],
        field: vec![Slot { code: fx_ref::WARDEN, index: 0, pos: CardPosition::FaceUpAtk, kind: ZoneKind::Monster }],
        deck: vec![fx_ref::PAWN; 5],
        ..Side::default()
    };
    let table = fx_ref::table(&Layout { you, them, turn: 2, active: 0, phase: DuelPhase::Main1 }, &book, &facts);
    Position {
        id: "bait".to_string(),
        about: "Lead with the bait: Call's Scout searches first, so Ward is spent before Oath brings Knight to beat Warden."
            .to_string(),
        table,
        bait: fx_ref::CALL,
        key: fx_ref::OATH,
        answer: fx_ref::WARD,
    }
}

/// `PlayAround.all`.
#[must_use]
pub fn all() -> Vec<Position> {
    vec![bait()]
}
