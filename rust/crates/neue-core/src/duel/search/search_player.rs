//! `core/duel/search/SearchPlayer.kt`: a seat the app's own search plays. Each cue it deals worlds from what its seat
//! has seen and its prior, and makes the way on with the least expected regret, deciding again after each move on its
//! turn until the other seat is asked. Its strength is effort counted in engine moves and worlds, never time.
//!
//! A player that reads its playbook's lines (`lines`) reads Ai's data, R6: every player here reads none, as every
//! default player does.
//!
//! Parity lane: `search-ladder`.

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::effects::fx_engine::{Decision as Choice, FxMove};
use crate::duel::effects::fx_state::FxTable;
use crate::duel::mapper::map_search;
use crate::duel::rules::{self, Outcome};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::text::notation;
use crate::duel::word::Word;

use super::carry::Carry;
use super::playbook_order;
use super::regret::{self, Ask, Decision, jcompare};
use super::search_version::{self, SearchVersion};
use super::seat_door::{self, Choose, CueKind, DoorPlayer, FirstChoice, SeatDoor};
use super::seen::Seen;
use super::turn_search::{Root, TurnOption, TurnStep};
use super::turn_value::TurnValue;
use super::worlds::Prior;

/// `SearchPlayer.Strength`: the search's effort a decision, engine moves shared across the worlds dealt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    /// `FAST`.
    Fast,
    /// `STRONG`.
    Strong,
    /// `MAX`.
    Max,
}

impl Strength {
    /// `moves`.
    #[must_use]
    pub fn moves(self) -> i32 {
        match self {
            Self::Fast => 5_000,
            Self::Strong => 25_000,
            Self::Max => 150_000,
        }
    }

    /// `worlds`.
    #[must_use]
    pub fn worlds(self) -> i32 {
        match self {
            Self::Fast => 8,
            Self::Strong => 16,
            Self::Max => 32,
        }
    }

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Fast => "FAST",
            Self::Strong => "STRONG",
            Self::Max => "MAX",
        }
    }

    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Fast => "Fast",
            Self::Strong => "Strong",
            Self::Max => "Max",
        }
    }

    /// `Strength.of(setting)`: the table's strength setting as the search's effort.
    #[must_use]
    pub fn of(setting: &str) -> Self {
        match setting {
            "fast" => Self::Fast,
            "max" => Self::Max,
            _ => Self::Strong,
        }
    }
}

/// `MOVES_A_CUE`: the most moves one cue plays on.
pub const MOVES_A_CUE: i32 = 40;

/// `SearchPlayer.name(version)`: "search-v1".
#[must_use]
pub fn name(version: i32) -> String {
    format!("search-v{version}")
}

/// `decided`: told each decision and the view it was made from.
pub type Decided = Box<dyn FnMut(&Decision, &Seen)>;

/// `SearchPlayer(prior, strength, cancelled, version, decided)`.
pub struct SearchPlayer {
    prior: Rc<dyn Fn(&Seen) -> Prior>,
    /// `strength`.
    pub strength: Strength,
    cancelled: Rc<dyn Fn() -> bool>,
    /// `version`.
    pub version: SearchVersion,
    decided: Decided,
    value: TurnValue,
    /// `last`: the last decision made.
    pub last: Option<Decision>,
    /// `lines`: whether it reads its own playbook's lines. A player that does is a player of its own.
    pub lines: bool,
}

impl SearchPlayer {
    /// `SearchPlayer(prior, strength, cancelled, version, decided)`.
    #[must_use]
    pub fn new(
        prior: Rc<dyn Fn(&Seen) -> Prior>,
        strength: Strength,
        cancelled: Rc<dyn Fn() -> bool>,
        version: SearchVersion,
        decided: Decided,
    ) -> Self {
        let value = TurnValue::new(version.weights);
        Self { prior, strength, cancelled, version, decided, value, last: None, lines: false }
    }

    /// The same player reading its own playbook's lines as the order it tries its moves in (`lines = true`).
    #[must_use]
    pub fn reading_lines(self) -> Self {
        Self { lines: true, ..self }
    }

    #[allow(clippy::many_single_char_names)] // Kotlin's own short names: the view, the decision, its choice.
    /// One decision made through `door`; false when nothing was made. Only the cue's first may fall back on ending
    /// the turn.
    fn decide(&mut self, door: &mut dyn SeatDoor, first: bool) -> bool {
        let seen = door.seen();
        let v = seen.view().clone();
        // A turn's plays begin in Main Phase 1: its Draw and Standby Phases are walked through first.
        if door.kind() == CueKind::Play
            && v.active == seen.seat
            && v.chain.is_empty()
            && (v.phase == DuelPhase::Draw || v.phase == DuelPhase::Standby)
        {
            return !door.ops(&["m1"]).1;
        }
        let order = if self.lines && v.active == seen.seat {
            let book = door.kit().book.clone();
            let canonical: playbook_order::Canonical = Rc::new(move |c| book.canonical(c));
            playbook_order::of(&seen.lines, seen.seat, &canonical)
        } else {
            map_search::none()
        };
        let ask = Ask {
            value: self.value,
            cancelled: self.cancelled.clone(),
            chance: self.version.chance,
            hold: self.version.hold,
            order,
            canonical: self.version.ties == search_version::CANONICAL,
            ..Ask::new(self.strength.worlds(), self.strength.moves())
        };
        let prior = (self.prior)(&seen);
        let d = regret::decide(&seen, &prior, door.kit(), &ask);
        self.last = Some(d.clone());
        (self.decided)(&d, &seen);
        let Some(c) = d.choice.clone() else {
            if first {
                fallback(door, &seen, self.value);
            }
            return false;
        };
        // The world the choice is made in again: the heaviest that valued it, the first of those.
        let mut k: Option<i32> = None;
        for (key, _) in &d.lines {
            let weight = |x: i32| d.worlds[usize::try_from(x).expect("a world")].weight;
            let better = match k {
                None => true,
                Some(m) => jcompare(weight(m), weight(*key)).then(key.cmp(&m)).is_lt(),
            };
            if better {
                k = Some(*key);
            }
        }
        let world = k.map(|k| &d.worlds[usize::try_from(k).expect("a world")]);
        let table = world.map(|w| {
            FxTable {
                state: w.game.state.clone(),
                fx: Rc::new(seen.fx.clone()),
                book: door.kit().book.clone(),
                facts: door.kit().facts.clone(),
                seed: seen.seed,
            }
            .current()
        });
        let line = k.and_then(|k| d.lines.iter().find(|(x, _)| *x == k).map(|(_, o)| o.clone()));
        let made = make(door, &c.root, table.as_ref(), line.as_ref(), self.value);
        if !made && first {
            fallback(door, &seen, self.value);
        }
        made
    }
}

impl DoorPlayer for SearchPlayer {
    fn engine(&self) -> String {
        self.version.name()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        match door.kind() {
            CueKind::Choose => {
                door.ops(&["go first"]);
            }
            CueKind::Answer => {
                door.ops(&["accept"]);
            }
            // Its turn played on within the cue, a decision a move, until the other seat is asked or the turn is over.
            CueKind::Play => {
                // An attack the other seat was asked about and passed on is fought first.
                door.settle();
                let mut made = 0;
                while made < MOVES_A_CUE {
                    if !self.decide(door, made == 0) {
                        break;
                    }
                    made += 1;
                    let v = door.seen().view().clone();
                    if door.waits_on_other()
                        || !v.chain.is_empty()
                        || v.active != door.seat()
                        || v.phase == DuelPhase::End
                    {
                        break;
                    }
                }
            }
            _ => {
                self.decide(door, true);
            }
        }
    }
}

/// The seat's choices inside an engine move: a world's, carried, else the first each allows.
struct Carried(Option<Carry>);

impl Choose for Carried {
    fn choose(&mut self, d: &Choice, cards: &[Option<i32>]) -> Vec<i32> {
        match &mut self.0 {
            Some(c) => c.choose(d, cards),
            None => super::deciders::first(d),
        }
    }

    fn rewind(&mut self) {
        if let Some(c) = &mut self.0 {
            c.rewind();
        }
    }
}

/// `root` made on the table through the door; false when the table refused it.
fn make(
    door: &mut dyn SeatDoor,
    root: &Root,
    world: Option<&FxTable>,
    line: Option<&TurnOption>,
    value: TurnValue,
) -> bool {
    let seat = door.seat();
    match root {
        Root::Move(m) => match m {
            FxMove::Phase(DuelPhase::End) => ends(door, value),
            FxMove::Phase(to) => !door.ops(&[phase_op(*to)]).1,
            // On its own link, passed on by the other seat: the engine's pass resolves it. On theirs, the table's pass.
            FxMove::Pass => {
                if door.kind() == CueKind::Resolve {
                    door.engine(&FxMove::Pass, &mut FirstChoice).is_none()
                } else {
                    !door.ops(&["pass"]).1
                }
            }
            _ => {
                let step = line.and_then(|l| l.steps.first()).filter(|s| matches!(s, TurnStep::Move { .. }));
                let carry = match (world, step) {
                    (Some(w), Some(st @ TurnStep::Move { mv, .. })) if mv == m => Some(Carry::of(w, seat, st)),
                    (Some(w), _) => Some(Carry::none(w)),
                    _ => None,
                };
                door.engine(m, &mut Carried(carry)).is_none()
            }
        },
        Root::End(sets) => {
            let mut ok = true;
            // Each is named by where it is as its turn comes: the hand closes up behind a card that is Set (B232).
            let mut s = world.map(|w| w.state.clone());
            for u in sets {
                let Some(at) = s.as_ref().and_then(|s| coord(s, *u, seat)) else { continue };
                if door.ops(&[&format!("e {at}")]).1 {
                    ok = false;
                } else {
                    s = s.map(|s| set(&s, *u, seat));
                }
            }
            ends(door, value) && ok
        }
        Root::Battle => !door.ops(&["bp"]).1,
        Root::Attack { attacker, target } => {
            let s = world.map(|w| &w.state);
            let a = s.and_then(|s| coord(s, *attacker, seat));
            // A target whose place cannot be said is no attack at all, never a direct one.
            let t = match target {
                None => Some("direct".to_string()),
                Some(u) => s.and_then(|s| coord(s, *u, seat)),
            };
            // Declared, then fought: the battle's damage and destruction are the attacker's own move, made once no
            // window waits on the other seat (else at its next cue).
            let ok = a.zip(t).is_some_and(|(a, t)| !door.ops(&[&format!("a {a} {t}")]).1);
            if ok && !door.waits_on_other() {
                door.settle();
            }
            ok
        }
        Root::LetGo => !door.ops(&["pass"]).1,
    }
}

/// The turn ended, what goes of a hand over six being what its table is worth the least less without.
fn ends(door: &mut dyn SeatDoor, value: TurnValue) -> bool {
    let seat = door.seat();
    seat_door::ends(door, &mut |t, uid| {
        let (to, how) = (Place::pile(seat, PileKind::Gy, None), Some(Word::Known("send")));
        let gone = DuelAction::Move(action::Move { uid, to, pos: None, how, over: false });
        let Ok(Outcome::Ok(state)) = rules::apply(&t.state, &gone, Some(seat)) else { return f64::INFINITY };
        let without = FxTable { state, fx: t.fx.clone(), book: t.book.clone(), facts: t.facts.clone(), seed: t.seed };
        value.of_table(t, seat, &[]) - value.of_table(&without.current(), seat, &[])
    })
}

/// Nothing could be valued, or the table refused the choice: its own link resolved, a pass where one is asked, else the turn's end.
fn fallback(door: &mut dyn SeatDoor, seen: &Seen, value: TurnValue) {
    let turn = seen.view().active == seen.seat;
    if door.kind() == CueKind::Play && turn {
        ends(door, value);
    } else if door.kind() == CueKind::Resolve {
        // Its own link, which a typed pass would leave where it is: resolved with the first of every choice.
        seat_door::resolve_own(door, &mut FirstChoice);
    } else {
        door.ops(&["pass"]);
    }
}

/// The world's table once the seat has Set `uid`, as the table puts it: in its first free Spell & Trap Zone.
fn set(s: &Rc<DuelState>, uid: i32, seat: i32) -> Rc<DuelState> {
    let free = s.free_zones(seat, ZoneKind::Spell).ok().and_then(|z| z.first().copied());
    let Some(zone) = free else { return s.clone() };
    let pos = Some(CardPosition::FaceDownDef);
    let how = Some(Word::Known("set"));
    let moved = DuelAction::Move(action::Move { uid, to: Place::Zone(zone), pos, how, over: false });
    match rules::apply(s, &moved, Some(seat)) {
        Ok(Outcome::Ok(next)) => next,
        _ => s.clone(),
    }
}

/// `uid`'s coordinate as `seat` says it on a world's table.
fn coord(s: &DuelState, uid: i32, seat: i32) -> Option<String> {
    notation::coord_of(s, uid, seat, 0)
}

fn phase_op(to: DuelPhase) -> &'static str {
    match to {
        DuelPhase::Battle => "bp",
        DuelPhase::Main2 => "m2",
        _ => "next",
    }
}
