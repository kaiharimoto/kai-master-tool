//! `core/duel/effects/goldfish/EndBoard.kt`: the end board read off a table. Only what a turn's value reads is here,
//! a seat's field and its Set cards (`BoardCheck.field`, `BoardCheck.set`) and its interruptions (`Interruptions`); a
//! target's conditions and their words are the goldfish's, a later slice.
//!
//! Parity lane: `search-value`.

use crate::duel::state::DuelState;

use super::super::card_script::{Area, CardType, Dest, Effect, Event, Kind, Op, Opt, Pick, Rel, Step, Where};
use super::super::fx_state::FxTable;
use crate::duel::word::Word;

/// `BoardCheck.field(t, seat)`: its Monster Zones, the Extra Monster Zone it holds, its Spell & Trap Zones and Field
/// Zone.
#[must_use]
pub fn field(t: &FxTable, seat: i32) -> Vec<i32> {
    let s: &DuelState = &t.state;
    let Ok(side) = s.seat(seat) else { return Vec::new() };
    let mut out: Vec<i32> = side.monsters.iter().flatten().copied().collect();
    out.extend(s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == seat)));
    out.extend(side.spells.iter().flatten().copied());
    out.extend(side.field);
    out
}

/// `BoardCheck.set(t, seat)`: its Set Spells and Traps, face-down in its Spell & Trap Zones.
#[must_use]
pub fn set(t: &FxTable, seat: i32) -> Vec<i32> {
    let s = &t.state;
    let Ok(side) = s.seat(seat) else { return Vec::new() };
    side.spells.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| !c.face_up())).collect()
}

/// `Interruptions.groups(t, seat)`: the once-per-turn groups that count, each with the card and effect that stands for
/// it, in the order first met.
#[must_use]
pub fn groups(t: &FxTable, seat: i32) -> Vec<(String, (i32, String))> {
    let s = &t.state;
    let mut out: Vec<(String, (i32, String))> = Vec::new();
    let mut consider = |uid: i32, place: Where, set: bool| {
        let Some(script) = t.script(uid) else { return };
        let Some(code) = t.code(uid) else { return };
        for e in &script.effects {
            if !e.from.0.contains(&place) {
                continue;
            }
            let usable = match e.kind {
                Kind::Quick => !set,
                Kind::Activation => set && place == Where::SpellZone && quick_or_trap(t, uid),
                Kind::Trigger => !set && e.trigger.as_ref().is_some_and(|tr| tr.on.event == Event::Activated),
                _ => false,
            };
            if !usable || !answers(e) {
                continue;
            }
            let key = match &e.opt {
                Some(Opt::ByName(o)) => format!("name:{code}:{}", o.group.as_deref().unwrap_or(&e.id)),
                Some(Opt::PerDuel) => format!("duel:{code}:{}", e.id),
                _ => format!("copy:{uid}:{}", e.id),
            };
            if !out.iter().any(|(k, _)| *k == key) {
                out.push((key, (uid, e.id.to_string())));
            }
        }
    };
    let Ok(side) = s.seat(seat) else { return out };
    let mut monsters: Vec<i32> = side.monsters.iter().flatten().copied().collect();
    monsters.extend(s.emz.iter().flatten().copied().filter(|u| s.card(*u).is_some_and(|c| c.controller == seat)));
    for u in monsters {
        if s.card(u).is_some_and(|c| c.face_up()) {
            consider(u, Where::MonsterZone, false);
        }
    }
    for u in side.spells.iter().flatten().copied() {
        let face_up = s.card(u).is_some_and(|c| c.face_up());
        consider(u, Where::SpellZone, !face_up);
    }
    if let Some(u) = side.field
        && s.card(u).is_some_and(|c| c.face_up())
    {
        consider(u, Where::FieldZone, false);
    }
    for u in side.gy.iter().copied() {
        consider(u, Where::Gy, false);
    }
    out
}

/// A set card whose own activation may be used on the other player's turn: a Trap, or a Quick-Play Spell.
fn quick_or_trap(t: &FxTable, uid: i32) -> bool {
    let Some(c) = t.card(uid) else { return false };
    c.type_ == CardType::Trap || (c.type_ == CardType::Spell && c.is_spell_sub("Quick-Play"))
}

/// `Interruptions.answers(e)`: its steps negate, or destroy, banish or return a card the other player may hold.
#[must_use]
pub fn answers(e: &Effect) -> bool {
    let mut theirs: Vec<Word> = e.targets.iter().filter(|p| reaches_them(p)).filter_map(|p| p.bind.clone()).collect();
    theirs.push(Word::Known(Pick::TARGETS));
    let any_target = e.targets.iter().any(reaches_them);
    e.does.iter().any(|s| answers_step(s, &theirs, any_target))
}

fn answers_step(step: &Step, theirs: &[Word], any_target: bool) -> bool {
    let hits =
        |p: &Pick| reaches_them(p) || (p.ref_.as_ref().is_some_and(|r| theirs.iter().any(|t| t == r)) && any_target);
    match &step.op {
        Op::Negate(_) => true,
        Op::NegateEffects(o) => hits(&o.pick),
        Op::Destroy(o) => hits(&o.pick),
        Op::Banish(o) => hits(&o.pick),
        Op::Return(o) => hits(&o.pick),
        Op::Move(o) => o.to != Dest::MonsterZone && o.to != Dest::SpellZone && o.to != Dest::FieldZone && hits(&o.pick),
        Op::Choose(o) => o.options.iter().any(|opt| opt.iter().any(|s| answers_step(s, theirs, any_target))),
        Op::If(o) => o.then.iter().chain(o.otherwise.iter()).any(|s| answers_step(s, theirs, any_target)),
        _ => false,
    }
}

fn reaches_them(p: &Pick) -> bool {
    p.from.iter().any(|s| {
        (s.rel == Rel::Them || s.rel == Rel::Any)
            && matches!(
                s.area,
                Area::Monsters | Area::Spells | Area::Field | Area::Gy | Area::Banished | Area::Hand | Area::Materials
            )
    })
}
