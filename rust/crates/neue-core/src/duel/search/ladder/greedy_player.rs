//! `core/duel/search/ladder/GreedyPlayer.kt`: the ladder's anchor, the obvious line and nothing else. It Normal Summons
//! its strongest monster, attacks with each monster, strongest first, the weakest face-up monster it beats (directly
//! when they control none), and ends the turn. It activates no effect and answers nothing.
//!
//! Parity lane: `search-ladder`.

use std::cmp::Ordering;
use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::battle::DuelBattle;
use crate::duel::effects::fx_engine::{self, FxMove};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::state::DuelState;
use crate::duel::text::notation;

use super::super::seat_door::{CueKind, DoorPlayer, FirstChoice, SeatDoor};
use super::super::worlds::{self, Prior};

/// `GreedyPlayer.VERSION`: its name on its moves and its games.
pub const VERSION: &str = "greedy";

/// `GreedyPlayer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct GreedyPlayer;

impl DoorPlayer for GreedyPlayer {
    fn engine(&self) -> String {
        VERSION.to_string()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        match door.kind() {
            CueKind::Choose => {
                door.ops(&["go first"]);
            }
            CueKind::Answer => {
                door.ops(&["accept"]);
            }
            // Its own link the other passed on: the engine's pass resolves it.
            CueKind::Resolve => {
                door.engine(&FxMove::Pass, &mut FirstChoice);
            }
            CueKind::Play => play(door),
            _ => {
                door.ops(&["pass"]);
            }
        }
    }
}

/// Its turn from where it stands; it returns whenever the other seat is asked.
fn play(door: &mut dyn SeatDoor) {
    let seat = door.seat();
    // An attack the other seat was asked about and passed on is fought first.
    door.settle();
    let Some(mut s) = state(door) else { return };
    if s.active != seat {
        return;
    }
    if s.phase == DuelPhase::Draw || s.phase == DuelPhase::Standby {
        if door.ops(&["m1"]).1 {
            return;
        }
        let Some(now) = state(door) else { return };
        s = now;
    }
    if s.phase == DuelPhase::Main1 {
        let Some(t) = table(door) else { return };
        // Its strongest monster, by printed ATK; the lowest uid among equals.
        let mut summon: Option<(i32, i32, FxMove)> = None;
        for m in fx_engine::moves(&t, seat) {
            let FxMove::NormalSummon { uid, set: false } = m else { continue };
            let power = atk(&t.state, uid, door);
            if summon.as_ref().is_none_or(|(best, bu, _)| best.cmp(&power).then(uid.cmp(bu)).is_lt()) {
                summon = Some((power, uid, m));
            }
        }
        if let Some((_, _, m)) = summon {
            door.engine(&m, &mut FirstChoice);
            if asked(door) {
                return;
            }
            let Some(now) = state(door) else { return };
            s = now;
        }
        // The first turn has no Battle Phase.
        let them = s.seat(1 - seat).map_or(0, |x| x.lp);
        if s.turn > 1 && them > 0 {
            if door.ops(&["bp"]).1 {
                return end(door);
            }
            if asked(door) {
                return;
            }
        }
    }
    let Some(s) = state(door) else { return };
    if s.phase == DuelPhase::Battle {
        loop {
            let Some(now) = state(door) else { return };
            let Some((a, target)) = attack(&now, seat, door) else { break };
            let Some(from) = notation::coord_of(&now, a, seat, 0) else { break };
            let to = match target {
                Some(t) => match notation::coord_of(&now, t, seat, 0) {
                    Some(c) => c,
                    None => return end(door),
                },
                None => "direct".to_string(),
            };
            if door.ops(&[&format!("a {from} {to}")]).1 {
                break;
            }
            if asked(door) {
                return;
            }
            door.settle();
        }
    }
    end(door);
}

fn end(door: &mut dyn SeatDoor) {
    let Some(s) = state(door) else { return };
    if s.active == door.seat() && s.chain.is_empty() {
        door.ops(&["end"]);
    }
}

/// The other seat is asked, or a chain stands: nothing more until it is answered.
fn asked(door: &mut dyn SeatDoor) -> bool {
    door.waits_on_other() || !door.seen().view().chain.is_empty()
}

/// The next attack: its strongest monster that has not attacked, and the weakest it beats (none: directly).
fn attack(s: &DuelState, seat: i32, door: &dyn SeatDoor) -> Option<(i32, Option<i32>)> {
    let catalog = &door.kit().catalog;
    let atk = |u: i32| s.card(u).and_then(|c| DuelBattle::atk(c, catalog)).unwrap_or(0);
    let def = |u: i32| s.card(u).and_then(|c| DuelBattle::def(c, catalog)).unwrap_or(0);
    let attacked: Vec<i32> = s.attacks.iter().filter(|a| a.seat == seat).map(|a| a.attacker).collect();
    let theirs = monsters(s, 1 - seat);
    let mut mine: Vec<i32> = monsters(s, seat)
        .into_iter()
        .filter(|u| !attacked.contains(u) && s.card(*u).is_some_and(|c| c.face_up() && !c.defense()))
        .collect();
    mine.sort_by(|x, y| atk(*y).cmp(&atk(*x)).then(x.cmp(y)));
    for a in mine {
        if theirs.is_empty() {
            return Some((a, None));
        }
        let strength_of = |u: i32| if s.card(u).is_some_and(|c| c.defense()) { def(u) } else { atk(u) };
        let beaten = theirs.iter().copied().filter(|u| {
            s.card(*u).is_some_and(|c| c.face_up() && (if c.defense() { atk(a) > def(*u) } else { atk(a) > atk(*u) }))
        });
        let mut pick: Option<i32> = None;
        for u in beaten {
            let better = match pick {
                None => true,
                Some(p) => strength_of(u).cmp(&strength_of(p)).then(u.cmp(&p)) == Ordering::Less,
            };
            if better {
                pick = Some(u);
            }
        }
        if let Some(p) = pick {
            return Some((a, Some(p)));
        }
    }
    None
}

fn monsters(s: &DuelState, seat: i32) -> Vec<i32> {
    let Ok(side) = s.seat(seat) else { return Vec::new() };
    let mut out: Vec<i32> = side.monsters.iter().flatten().copied().collect();
    out.extend(s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == seat)));
    out
}

fn atk(s: &DuelState, uid: i32, door: &dyn SeatDoor) -> i32 {
    s.card(uid).and_then(|c| DuelBattle::atk(c, &door.kit().catalog)).unwrap_or(0)
}

/// The table as its seat sees it: one world dealt with nothing guessed.
fn table(door: &mut dyn SeatDoor) -> Option<FxTable> {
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

fn state(door: &mut dyn SeatDoor) -> Option<Rc<DuelState>> {
    table(door).map(|t| t.state)
}
