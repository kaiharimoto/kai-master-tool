//! `core/duel/mapper/BoardRead.kt`'s `BoardTraits`: a seat's board counted, what a turn's end is valued by. The
//! stress tests' `through` map and the network's value heads are R4.4's, so only the counts are here.
//!
//! Parity lane: `search-value`.

use crate::duel::action::Place;
use crate::duel::effects::card_script::{Effect, Event, FxTag, Kind, Op, Opt, Pick, Where};
use crate::duel::effects::fx_rules;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::fx_steps::{self, FxAct};
use crate::duel::effects::fx_walk;
use crate::duel::effects::goldfish::end_board;
use crate::duel::state::ZoneKind;

/// `BoardTraits`: a seat's board counted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BoardTraits {
    /// `interruptions`: answers the board holds on the other player's turn, one per once-per-turn group.
    pub interruptions: i32,
    /// `negates`: of them, the ones that negate.
    pub negates: i32,
    /// `removal`: of them, the ones that destroy, banish or return a card of theirs.
    pub removal: i32,
    /// `bodies`: face-up monsters.
    pub bodies: i32,
    /// `set`: Set Spells and Traps.
    pub set: i32,
    /// `hand`: cards left in hand.
    pub hand: i32,
    /// `gy`.
    pub gy: i32,
    /// `banished`.
    pub banished: i32,
    /// `handInterruptions`: effects in the hand that could answer on the other player's turn.
    pub hand_interruptions: i32,
}

fn count(n: usize) -> i32 {
    i32::try_from(n).expect("a count the size of an Int")
}

/// `BoardTraits.of(t, seat, fodder)`: seat `seat`'s board on `t`, counted; `fodder` left out of the cards counted in
/// the hand, the GY and banished.
///
/// # Panics
///
/// A seat the table does not have, where Kotlin throws.
#[must_use]
pub fn of(t: &FxTable, seat: i32, fodder: &[i32]) -> BoardTraits {
    let s = &t.state;
    let groups: Vec<(i32, String)> = end_board::groups(t, seat)
        .into_iter()
        .map(|(_, v)| v)
        .filter(|(uid, effect)| usable(t, seat, *uid, effect))
        .collect();
    let mut negates = 0;
    let mut removal = 0;
    for (uid, effect) in &groups {
        let Some(e) = t.script(*uid).and_then(|sc| sc.effect(effect)) else { continue };
        if fx_walk::steps(&e.does).iter().any(|st| negates_op(&st.op)) {
            negates += 1;
        } else {
            removal += 1;
        }
    }
    let side = s.seat(seat).expect("a seat of the table");
    let face_up = end_board::field(t, seat)
        .into_iter()
        .filter(|u| {
            s.card(*u).is_some_and(|c| c.face_up())
                && matches!(s.place_of(*u), Some(Place::Zone(z)) if z.kind == ZoneKind::Monster || z.kind == ZoneKind::Emz)
        })
        .count();
    BoardTraits {
        interruptions: count(groups.len()),
        negates,
        removal,
        bodies: count(face_up),
        set: count(end_board::set(t, seat).len()),
        hand: count(side.hand.iter().filter(|u| !fodder.contains(u)).count()),
        gy: count(side.gy.iter().filter(|u| !fodder.contains(u)).count()),
        banished: count(side.banished.iter().filter(|u| !fodder.contains(u)).count()),
        hand_interruptions: hand_traps(t, seat),
    }
}

/// Whether the board could use `uid`'s `effect` on the other player's turn as it stands: not spent for the Duel, its
/// cost payable.
fn usable(t: &FxTable, seat: i32, uid: i32, effect: &str) -> bool {
    let Some(e) = t.script(uid).and_then(|sc| sc.effect(effect)) else { return false };
    if matches!(e.opt, Some(Opt::PerDuel)) && fx_rules::opt_refusal(t, seat, uid, effect, e.opt.as_ref()).is_some() {
        return false;
    }
    payable(t, seat, uid, e)
}

fn payable(t: &FxTable, seat: i32, uid: i32, e: &Effect) -> bool {
    if e.cost.is_empty() {
        return true;
    }
    let act = FxAct {
        link: Some(1),
        bound: vec![(Pick::SELF.to_string(), vec![uid])],
        ..FxAct::new(seat, uid, t.code(uid).unwrap_or(0), &e.id, FxTag::COST)
    };
    fx_steps::able(t, &act, &e.cost)
}

/// The hand's answers: a Quick Effect (or a trigger on an activation) used from the hand that answers, its cost
/// payable.
fn hand_traps(t: &FxTable, seat: i32) -> i32 {
    let mut groups: Vec<String> = Vec::new();
    let Ok(side) = t.state.seat(seat) else { return 0 };
    for uid in side.hand.iter().copied() {
        let Some(code) = t.code(uid) else { continue };
        let Some(script) = t.script(uid) else { continue };
        for e in &script.effects {
            let from_hand = e.from.0.contains(&Where::Hand)
                && (e.kind == Kind::Quick
                    || (e.kind == Kind::Trigger
                        && e.trigger.as_ref().is_some_and(|tr| tr.on.event == Event::Activated)));
            if !from_hand || !end_board::answers(e) || !usable(t, seat, uid, &e.id) {
                continue;
            }
            let key = match &e.opt {
                Some(Opt::ByName(o)) => format!("name:{code}:{}", o.group.clone().unwrap_or_else(|| e.id.clone())),
                _ => format!("copy:{uid}:{}", e.id),
            };
            if !groups.contains(&key) {
                groups.push(key);
            }
        }
    }
    count(groups.len())
}

fn negates_op(op: &Op) -> bool {
    match op {
        Op::Negate(_) | Op::NegateEffects(_) => true,
        Op::Choose(c) => c.options.iter().any(|o| o.iter().any(|s| negates_op(&s.op))),
        Op::If(i) => i.then.iter().chain(i.otherwise.iter()).any(|s| negates_op(&s.op)),
        _ => false,
    }
}
