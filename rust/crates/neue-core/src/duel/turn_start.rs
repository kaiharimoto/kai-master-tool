//! `core/duel/TurnStart.kt`: turns that draw for themselves. With the setting on, the table makes the incoming
//! player's draw itself, never on the first turn; the phases stay the player's.
//!
//! Parity lane: `duel-log`.

use super::Thrown;
use super::action::{self, DuelAction};
use super::log::{DuelEntry, DuelGame};
use super::state::DuelState;
use crate::board::board_card::DuelPhase;

/// `TurnStart`.
pub struct TurnStart;

impl TurnStart {
    /// `FOR_AI`: what every cue tells Ai while the table draws, so that it never draws twice for its own seat.
    pub const FOR_AI: &'static str = "The table draws for each turn's player at this table: after End Turn it draws one card for the player whose turn begins (never on turn 1) and leaves the turn in the Draw Phase. On your turn your draw is done for you \u{2014} never `draw` for it \u{2014} and you move on through the Standby Phase to Main Phase 1 yourself, as a player does.";

    /// `next(g)`: the step to make now, or none.
    ///
    /// # Errors
    ///
    /// The seat whose turn it is is no seat of the table, where Kotlin throws.
    pub fn next(g: &DuelGame) -> Result<Option<DuelAction>, Thrown> {
        Self::next_for(&g.state, Self::drew_this_turn(g))
    }

    /// `next(s, drawn)`.
    ///
    /// # Errors
    ///
    /// The seat whose turn it is is no seat of the table, where Kotlin throws.
    pub fn next_for(s: &DuelState, drawn: bool) -> Result<Option<DuelAction>, Thrown> {
        // Turn 1 waits for the opening roll's choice.
        if s.before_turn_one() || !s.chain.is_empty() || s.proposal.is_some() || s.window.is_some() {
            return Ok(None);
        }
        if s.conceded.is_some() || s.seats.iter().any(|seat| seat.lp <= 0) {
            return Ok(None);
        }
        if s.phase != DuelPhase::Draw || drawn || s.turn <= 1 || s.seat(s.active)?.deck.is_empty() {
            return Ok(None);
        }
        Ok(Some(DuelAction::Draw(action::Draw { seat: s.active, n: 1 })))
    }

    /// `afterOpening(entries, from, to)`: where a turn's play begins, past its draw and its moves to Main Phase 1.
    #[must_use]
    pub fn after_opening(entries: &[DuelEntry], from: usize, to: usize) -> usize {
        let mut k = from;
        while k < to {
            let a = &entries[k].action;
            let opening = matches!(a, DuelAction::Draw(_))
                || matches!(a, DuelAction::Phase(p) if p.phase == DuelPhase::Standby || p.phase == DuelPhase::Main1);
            if !opening && !DuelGame::is_talk(a) {
                break;
            }
            k += 1;
        }
        k
    }

    /// `drewThisTurn(g)`: whether the turn player has drawn since the turn began.
    #[must_use]
    pub fn drew_this_turn(g: &DuelGame) -> bool {
        let active = g.state.active;
        for k in (g.floor..g.cursor).rev() {
            match &g.entries[k].action {
                DuelAction::EndTurn => return false,
                DuelAction::Draw(d) if d.seat == active => return true,
                _ => {}
            }
        }
        false
    }
}
