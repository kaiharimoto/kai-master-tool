//! How a turn opens (`DuelOpening.kt`): the turns that start themselves, and the opening roll. The dice themselves, thrown by
//! the hand and drawn, are R7.3d's: here a roll is its numbers, stamped by the log as every chance is.

use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::turn_start::TurnStart;

use super::duels::Duels;
use crate::shell::App;

impl Duels {
    /// The turn just begun opens by itself (`beginTurn`, `resumeTurn`): its draw, one step of undo.
    pub(super) fn begin_turn(&mut self, app: &App) {
        // Over the network each player opens their own.
        if !app.settings().duel.auto_draw || self.networked() {
            return;
        }
        let Some(turn) = self.state().map(|s| s.turn) else { return };
        self.auto_group = None;
        for _ in 0..4 {
            let Some(g) = self.game.as_ref().filter(|g| g.state.turn == turn) else { return };
            let Ok(Some(step)) = TurnStart::next(g) else { return };
            let active = g.state.active;
            // The opening is the table's, never a move put back in a phase gone by.
            let past = self.insert_after.take();
            self.auto_acting = true;
            let ok = self.act(app, &[step], Some(active));
            self.auto_acting = false;
            self.insert_after = past;
            if !ok {
                return;
            }
        }
    }

    /// `mayRoll(seat, playsBoth)`: whether the person throws a seat's dice, or chooses for it.
    pub fn may_roll(&self, app: &App, seat: i32, plays_both: bool) -> bool {
        // Ai throws its own.
        if self.searched_seat(app) == Some(seat) {
            return false;
        }
        if self.networked() { seat == self.my_seat() } else { seat == self.bottom || plays_both }
    }

    /// `throwDice(seat)`: a seat's two dice, with no hand behind the throw.
    pub fn throw_dice(&mut self, app: &App, seat: i32) -> bool {
        let roll = action::OpeningRoll { seat, values: Vec::new(), toss: None };
        self.act(app, &[DuelAction::OpeningRoll(roll)], Some(seat))
    }

    /// `goFirst(seat, first)`: the roll's winner goes first, or second.
    pub fn go_first(&mut self, app: &App, seat: i32, first: bool) -> bool {
        self.act(app, &[DuelAction::GoFirst(action::GoFirst { seat, first })], Some(seat))
    }
}
