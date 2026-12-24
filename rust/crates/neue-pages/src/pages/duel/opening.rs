//! How a turn opens (`DuelOpening.kt`): the turns that start themselves, the opening roll, and the table's own die and coin.
//! What a throw reads is stamped by the log as it is made; how it is seen to fall is [`super::dice`]'s.

use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::dice::throw::DiceThrow;
use neue_core::duel::dice::toss::Toss;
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

    /// `mayRoll(seat, playsBoth)`: whether the person throws a seat's dice, or chooses for it: never a replay's, nor the seat
    /// the app's own search holds, which throws its own; at a networked table their own seat's; else the seat they sit at,
    /// or either where they play both. The dice of a match being watched are its players'.
    pub fn may_roll(&self, app: &App, seat: i32, plays_both: bool) -> bool {
        if self.replay.is_some() || self.spectating() || self.searched_seat(app) == Some(seat) {
            false
        } else if self.networked() {
            seat == self.my_seat()
        } else {
            seat == self.bottom || plays_both
        }
    }

    /// `throwDice(seat, toss)`: a seat's two dice, thrown by a hand, or with none behind the throw (a key, a line).
    pub fn throw_dice(&mut self, app: &App, seat: i32, toss: Option<DiceThrow>) -> bool {
        let roll = action::OpeningRoll { seat, values: Vec::new(), toss };
        self.act(app, &[DuelAction::OpeningRoll(roll)], Some(seat))
    }

    /// `throwChance(seat, coin, toss)`: a seat's own die rolled or coin flipped, by a hand, or from its corner.
    pub fn throw_chance(&mut self, app: &App, seat: i32, coin: bool, toss: Option<Toss>) -> bool {
        let thrown = if coin {
            DuelAction::Coin(Box::new(action::Coin { seat, heads: true, toss }))
        } else {
            DuelAction::Dice(Box::new(action::Dice { seat, value: 1, toss }))
        };
        self.act(app, &[thrown], Some(seat))
    }

    /// `stowChance(seat, coin)`: a seat's die, its coin, or both put back beside its Extra Deck.
    pub fn stow_chance(&mut self, app: &App, seat: i32, coin: Option<bool>) -> bool {
        self.act(app, &[DuelAction::Stow(action::Stow { seat, coin })], Some(seat))
    }

    /// `goFirst(seat, first)`: the roll's winner goes first, or second.
    pub fn go_first(&mut self, app: &App, seat: i32, first: bool) -> bool {
        self.act(app, &[DuelAction::GoFirst(action::GoFirst { seat, first })], Some(seat))
    }
}
