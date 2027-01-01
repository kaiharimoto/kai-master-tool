//! How a turn opens (`DuelOpening.kt`): the turns that start themselves, the opening roll, and the table's own die and coin.
//! What a throw reads is stamped by the log as it is made; how it is seen to fall is [`super::dice`]'s.

use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::dice::throw::DiceThrow;
use neue_core::duel::dice::toss::Toss;
use neue_core::duel::turn_start::TurnStart;

use super::duels::Duels;
use crate::shell::App;

impl Duels {
    /// Whether a turn may open by itself: not over the network, where each player opens their own, nor in a replay.
    fn opens_itself(&self, app: &App) -> bool {
        app.settings().duel.auto_draw && !self.networked() && self.replay.is_none()
    }

    /// `beginTurn()`: the turn just begun opens by itself, its draw one step of undo.
    pub(super) fn begin_turn(&mut self, app: &App) {
        self.auto_turn = self.game.as_ref().filter(|_| self.opens_itself(app)).map(|g| g.state.turn);
        self.auto_group = None;
        // A turn that a change held for Ai begins opens once that change is made.
        if !self.releases() {
            self.resume_turn(app);
        }
    }

    /// `resumeTurn()`: the next steps of a turn's opening, each a move that Ai's watches are held to. It pauses while something
    /// waits on Ai and goes on from there; a table it no longer fits ends it.
    pub(super) fn resume_turn(&mut self, app: &App) {
        for _ in 0..4 {
            let Some(turn) = self.auto_turn else { return };
            let opens = self.opens_itself(app);
            let Some(g) = self.game.as_ref().filter(|g| opens && g.state.turn == turn) else {
                self.auto_turn = None;
                return;
            };
            if self.waits_on_ai() {
                return;
            }
            let Ok(Some(step)) = TurnStart::next(g) else {
                self.auto_turn = None;
                return;
            };
            let active = g.state.active;
            // The opening is the table's, never a move put back in a phase gone by.
            let past = self.insert_after.take();
            self.auto_acting = true;
            let ok = self.act(app, &[step], Some(active));
            self.auto_acting = false;
            self.insert_after = past;
            if !ok {
                self.auto_turn = None;
                return;
            }
        }
    }

    /// `mayRoll(seat, playsBoth)`: whether the person throws a seat's dice, or chooses for it: never a replay's, nor the seat
    /// the app's own search holds, which throws its own; at a networked table their own seat's; else the seat they sit at,
    /// or either where they play both. The dice of a match being watched are its players'.
    pub fn may_roll(&self, app: &App, seat: i32, plays_both: bool) -> bool {
        if self.replay.is_some() || self.spectating() || self.ais_turns(app) == Some(seat) {
            false
        } else if self.networked() {
            // The dice of a room that is watched are its players', though the table is drawn from a seat.
            !self.watching() && seat == self.my_seat()
        } else {
            // The dice hide nothing, so two who share the screen both throw, and whoever wins chooses, without turning it.
            let dice = || self.is_shared() && self.state().is_some_and(|s| s.before_turn_one());
            seat == self.bottom || plays_both || dice()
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
