//! What a seat the app's own search plays is handed with each cue, borrowed from `core/duel/match` (R6): the door
//! (`match/SeatDoor.kt`'s `SeatDoor` and `Choose`), what a cue asks (`match/MatchReferee.kt`'s `CueKind`) and a player
//! cued through its door (`match/AiMatch.kt`'s `DoorPlayer`). The table behind a door, its referee and the typed
//! words it plays, are a later stage's; the ladder's lane hands the players a door that replays Kotlin's table.
//!
//! Kotlin's door is `suspend`; a cue here runs to its end on the caller's thread, as a match on this computer does.
//!
//! Parity lane: `search-ladder`.

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::effects::fx_engine::{Decision, FxMove};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::text::notation;

use super::regret::jcompare;
use super::seen::Seen;
use super::turn_value::HAND;
use super::worlds::{self, Prior};

/// `CueKind`: what a cue asks of a seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueKind {
    /// `CHOOSE`: the opening roll's winner chooses to go first or second.
    Choose,
    /// `PLAY`: the turn player plays its turn.
    Play,
    /// `RESPOND`: a response window is open on the other seat's move.
    Respond,
    /// `CHAIN`: the other seat's chain link stands.
    Chain,
    /// `RESOLVE`: both have passed, the seat resolves its newest link.
    Resolve,
    /// `ANSWER`: the other seat asks to move the phase on.
    Answer,
}

impl CueKind {
    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Choose => "CHOOSE",
            Self::Play => "PLAY",
            Self::Respond => "RESPOND",
            Self::Chain => "CHAIN",
            Self::Resolve => "RESOLVE",
            Self::Answer => "ANSWER",
        }
    }

    /// The kind of a Kotlin name.
    #[must_use]
    pub fn of(name: &str) -> Option<Self> {
        [Self::Choose, Self::Play, Self::Respond, Self::Chain, Self::Resolve, Self::Answer]
            .into_iter()
            .find(|k| k.name() == name)
    }
}

/// `SeatDoor.Choose`: the seat's own choice inside one of its moves.
pub trait Choose {
    /// `choose(d, cards)`: `cards` the codes of the cards offered the seat may see, none where hidden.
    fn choose(&mut self, d: &Decision, cards: &[Option<i32>]) -> Vec<i32>;

    /// `rewind()`: the table makes the move again from the start.
    fn rewind(&mut self) {}
}

/// `SeatDoor`: what a cue asks, what the seat has seen, and its two ways to move.
pub trait SeatDoor {
    /// `seat`.
    fn seat(&self) -> i32;
    /// `kind`.
    fn kind(&self) -> CueKind;
    /// `kit`.
    fn kit(&self) -> &GoldfishKit;
    /// `waitsOnOther`: a response window the seat's move opened waits on the other seat.
    fn waits_on_other(&self) -> bool;
    /// `seen()`: what the seat has seen of the table now.
    fn seen(&mut self) -> Seen;
    /// `engine(move, choose)`: a move made by the engine, the seat's choices by `choose`; none when made, else why not.
    fn engine(&mut self, m: &FxMove, choose: &mut dyn Choose) -> Option<String>;
    /// `ops(ops)`: typed words as the table plays them; its words back, and whether one was refused.
    fn ops(&mut self, ops: &[&str]) -> (String, bool);
    /// `settle()`: the battle the seat's newest attack still owes, made; false when none is owed.
    fn settle(&mut self) -> bool;
}

/// `DoorPlayer`: a seat the app plays itself, cued through its door.
pub trait DoorPlayer {
    /// `engine`: the engine this seat is, as its moves and its records say it.
    fn engine(&self) -> String;
    /// `cue(door)`.
    fn cue(&mut self, door: &mut dyn SeatDoor);
}

/// `Deciders.first` as a [`Choose`]: every choice the first the decision allows.
#[derive(Debug, Clone, Copy, Default)]
pub struct FirstChoice;

impl Choose for FirstChoice {
    fn choose(&mut self, d: &Decision, _: &[Option<i32>]) -> Vec<i32> {
        super::deciders::first(d)
    }
}

/// The seat's own link resolved by the engine, which the other seat has passed on: by a pass, or as the next link where the
/// chain is resolving already and nobody is asked again (B231, B233). None when made, else why not.
pub fn resolve_own(door: &mut dyn SeatDoor, choose: &mut dyn Choose) -> Option<String> {
    let m = if door.seen().fx.resolving { FxMove::Resolve } else { FxMove::Pass };
    door.engine(&m, choose)
}

/// The turn ended, its hand down to six first (B1817): the End Phase, if it is not there yet, then the cards it can best spare, one
/// at a time, and the end once none is over; left for the next cue where the other seat is asked or an effect was set off. `lost` is what the hand loses with a card; of
/// two it loses as much by, the one it holds another of goes, and else the one drawn last. Whether the table let it.
pub(crate) fn ends(door: &mut dyn SeatDoor, lost: &mut dyn FnMut(&FxTable, i32) -> f64) -> bool {
    let seat = door.seat();
    for _ in 0..MOST_DISCARDED {
        let Some(t) = table(door).filter(|t| t.state.active == seat) else { break };
        let hand = t.state.seat(seat).map_or_else(|_| Vec::new(), |s| s.hand.to_vec());
        if i32::try_from(hand.len()).is_ok_and(|n| n <= HAND) {
            break;
        }
        if t.state.phase != DuelPhase::End {
            if door.ops(&["ep"]).1 {
                break;
            }
            if door.waits_on_other() {
                return true;
            }
            continue;
        }
        let code = |uid: i32| t.state.card(uid).map(|c| c.code);
        let mut least: Option<(f64, bool, i32)> = None;
        for uid in hand.iter().rev().copied() {
            let only = !hand.iter().any(|u| *u != uid && code(*u) == code(uid));
            let loses = lost(&t, uid);
            if least.is_none_or(|(x, o, _)| jcompare(loses, x).then(only.cmp(&o)).is_lt()) {
                least = Some((loses, only, uid));
            }
        }
        let at = least.and_then(|(_, _, uid)| notation::coord_of(&t.state, uid, seat, 0));
        // Refused, the turn ends as it stands: a duel never waits on it.
        if at.is_none_or(|at| door.ops(&[&format!("g {at}")]).1) {
            break;
        }
        // What its going sets off is asked about before the turn is over.
        if door.waits_on_other() || door.seen().fx.pending.iter().any(|p| p.seat == seat) {
            return true;
        }
    }
    !door.ops(&["end"]).1
}

/// More than any turn leaves over six: a hand is never emptied by a table that does not take a card from it.
const MOST_DISCARDED: usize = 60;

/// The table as its seat sees it: one world dealt with nothing guessed.
pub(super) fn table(door: &mut dyn SeatDoor) -> Option<FxTable> {
    let seen = door.seen();
    let w = worlds::deal(&seen, &Prior::Blank, 1, door.kit(), worlds::HOLD_BACK).into_iter().next()?;
    Some(
        FxTable {
            state: w.game.state.clone(),
            fx: Rc::new(seen.fx.clone()),
            book: door.kit().book.clone(),
            facts: door.kit().facts.clone(),
            seed: seen.seed,
        }
        .current(),
    )
}
