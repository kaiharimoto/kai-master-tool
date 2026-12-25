//! `core/duel/effects/FxSummons.kt`: the engine's summons and phases: Normal Summons and Sets with their Tributes, the
//! summoning procedures and moving the phase on. Summons start no chain; their events are handed back for the
//! triggers. Only cards the engine knows are summoned: a card with a script, or a Normal Monster.
//!
//! Parity lane: `fx-moves`.

use std::rc::Rc;

use crate::board::board_card::CardPosition;
use crate::duel::action::{self, DuelAction, Place, Under, Zone};
use crate::duel::rules;
use crate::duel::state::{PileKind, ZoneKind};
use crate::duel::word::Word;

use super::card_script::{Area, Cause, Dest, Event, FxTag, Pos, Proc, ProcKind};
use super::fx_engine::{Cards, Chooser, Decision, Done, FxMove, FxPlay, FxSource, Landing, Purpose, legal};
use super::fx_filters as filters;
use super::fx_procs;
use super::fx_rules;
use super::fx_state::{FxEvent, FxState, FxTable, bound_to};
use super::fx_steps::{self, FxAct, FxRun};

/// `HOW_NORMAL`.
pub const HOW_NORMAL: &str = "normal";
/// `HOW_SET`.
pub const HOW_SET: &str = "set";
/// `HOW_TRIBUTE`.
pub const HOW_TRIBUTE: &str = "tribute";

/// `known(t, uid)`: whether the engine knows `uid`: a script, or a Normal Monster's facts.
#[must_use]
pub fn known(t: &FxTable, uid: i32) -> bool {
    t.script(uid).is_some() || t.card(uid).is_some_and(|c| c.normal())
}

/// `moves(t, seat)`: the Normal Summons and Sets, the procedures and the phases `seat` may make now.
#[must_use]
pub fn moves(t: &FxTable, seat: i32) -> Vec<FxMove> {
    let s = &t.state;
    let mut out = Vec::new();
    let mine = s.active == seat || s.solo;
    if mine && fx_rules::main(s.phase) && fx_rules::open(t) {
        // A record may say a seat no table has.
        let Ok(side) = s.seat(seat) else { return out };
        for uid in side.hand.iter().copied() {
            if !known(t, uid) || fx_rules::normal_summon_refusal(t, seat, uid).is_some() {
                continue;
            }
            let Some(need) = tributes_for(t, uid) else { continue };
            let monsters = filters::area(Area::Monsters, seat, s);
            let room = (need > 0 && i32::try_from(monsters.len()).expect("a few") >= need)
                || (need == 0 && !fx_rules::free(s, seat, ZoneKind::Monster).is_empty());
            if !room {
                continue;
            }
            out.push(FxMove::NormalSummon { uid, set: false });
            out.push(FxMove::NormalSummon { uid, set: true });
        }
        for pile in [&side.hand, &side.extra, &side.gy, &side.banished] {
            for uid in pile.iter().copied() {
                if !known(t, uid) {
                    continue;
                }
                out.extend(fx_procs::open(t, seat, uid).into_iter().map(|proc| FxMove::Procedure { uid, proc }));
            }
        }
    }
    out.extend(fx_rules::phases(t, seat).into_iter().map(FxMove::Phase));
    out
}

/// Tributes `uid`'s Normal Summon needs, or none when it has no Level.
fn tributes_for(t: &FxTable, uid: i32) -> Option<i32> {
    let level = t.card(uid)?.level?;
    Some(fx_rules::tributes(level, t.script(uid).and_then(|s| s.summon.as_ref())))
}

/// `play(t, seat, move, chooser)`.
pub fn play(t: &FxTable, seat: i32, m: &FxMove, chooser: &mut dyn Chooser) -> FxPlay {
    match m {
        FxMove::Phase(to) => phase(t, seat, *to),
        FxMove::NormalSummon { uid, set } => normal(t, seat, *uid, *set, chooser),
        FxMove::Procedure { uid, proc } => procedure(t, seat, *uid, *proc, chooser),
        _ => FxPlay::Refused("Not a summon.".to_string()),
    }
}

fn tag(t: &FxTable, uid: i32, effect: &'static str, part: &'static str) -> FxTag {
    FxTag {
        script: t.inst(uid).map(|c| t.book.hash(c.code)).unwrap_or_default(),
        verified: t.book.verified_only,
        ..FxTag::of(uid, Word::Known(effect), part)
    }
}

fn phase(t: &FxTable, seat: i32, to: crate::board::board_card::DuelPhase) -> FxPlay {
    if t.state.active != seat && !t.state.solo {
        return FxPlay::Refused(fx_rules::NOT_TURN.to_string());
    }
    if let Some(why) = fx_rules::phase_refusal(&t.state, to, fx_rules::open(t)) {
        return FxPlay::Refused(why);
    }
    let a = DuelAction::Phase(action::Phase { phase: to });
    commit(t, vec![a], vec![FxTag::of(0, FxTag::RULE, FxTag::RULE)], FxState::clone(&t.fx), Vec::new())
}

fn mv(uid: i32, to: Place, pos: Option<CardPosition>, how: &'static str) -> DuelAction {
    DuelAction::Move(action::Move { uid, to, pos, how: Some(Word::Known(how)), over: false })
}

#[allow(clippy::too_many_lines)]
fn normal(t: &FxTable, seat: i32, uid: i32, as_set: bool, chooser: &mut dyn Chooser) -> FxPlay {
    if !known(t, uid) {
        return FxPlay::Refused("The engine does not know this card: summon it by hand.".to_string());
    }
    if let Some(why) = fx_rules::normal_summon_refusal(t, seat, uid) {
        return FxPlay::Refused(why);
    }
    let Some(c) = t.card(uid) else { return FxPlay::Refused(fx_rules::NOT_MAIN_DECK_MONSTER.to_string()) };
    let Some(need) = tributes_for(t, uid) else { return FxPlay::Refused(fx_rules::NOT_MAIN_DECK_MONSTER.to_string()) };
    let Some(slot) = fx_rules::normal_slot(t, seat, uid) else { return FxPlay::Refused(fx_rules::USED.to_string()) };
    let s = &t.state;
    let tributes: Vec<i32> = if need == 0 {
        Vec::new()
    } else {
        let among = filters::area(Area::Monsters, seat, s);
        let size = i32::try_from(among.len()).expect("a few");
        if size < need {
            let rule = t.script(uid).and_then(|s| s.summon.as_ref());
            return FxPlay::Refused(
                fx_rules::tribute_refusal(c.level.unwrap_or(0), rule, size)
                    .unwrap_or_else(|| "Not enough Tributes.".to_string()),
            );
        }
        let words = chooser.reads_words();
        let d = Decision::Cards(Cards {
            purpose: Purpose::Tribute,
            to: Some(Landing { dest: Dest::Gy, seat, positions: Vec::new() }),
            from: if words { among.iter().map(|u| s.place_of(*u)).collect() } else { Vec::new() },
            effect: Some(FxSource {
                uid,
                effect: Word::Known(FxTag::RULE),
                label: Word::Known(if as_set { "Set" } else { "Tribute Summon" }),
            }),
            ..Cards::new(
                &if words { format!("Tribute for {}", c.name) } else { String::new() },
                among.clone(),
                need,
                need,
            )
        });
        let Some(answer) = ask(chooser, &d) else { return FxPlay::Cancelled };
        answer.into_iter().map(|i| among[usize::try_from(i).expect("a legal answer")]).collect()
    };
    let zones: Vec<Zone> = (0..5)
        .map(|i| Zone { seat, kind: ZoneKind::Monster, index: i })
        .filter(|z| fx_rules::at(s, z).is_none_or(|u| tributes.contains(&u)))
        .collect();
    let pos = if as_set { CardPosition::FaceDownDef } else { CardPosition::FaceUpAtk };
    let source = FxSource {
        uid,
        effect: Word::Known(FxTag::RULE),
        label: Word::Known(if as_set { "Set" } else { "Normal Summon" }),
    };
    let closed = if chooser.reads_words() { fx_rules::closed_zones(t, seat, &zones) } else { Vec::new() };
    let Some(zone) = pick_zone(&zones, chooser, uid, vec![pos], source, closed) else {
        return if zones.is_empty() {
            FxPlay::Refused("No Monster Zone is free.".to_string())
        } else {
            FxPlay::Cancelled
        };
    };
    let owner = |m: i32| t.inst(m).map_or(seat, |c| c.owner);
    let mut actions: Vec<DuelAction> = tributes
        .iter()
        .map(|m| {
            let (to, p) = fx_steps::grave_for(t, *m, owner(*m));
            mv(*m, to, p, HOW_TRIBUTE)
        })
        .collect();
    actions.push(mv(uid, Place::Zone(zone), Some(pos), if as_set { HOW_SET } else { HOW_NORMAL }));
    let mut events = Vec::new();
    let ev = |event, u, from, to, cause, summon, source| FxEvent {
        event,
        uid: u,
        seat,
        from,
        to,
        cause,
        summon,
        source,
        batch: 0,
    };
    for m in &tributes {
        let from = s.place_of(*m);
        events.push(ev(
            Event::SentToGy,
            *m,
            from,
            Some(Place::pile(owner(*m), PileKind::Gy, None)),
            Some(Cause::Tribute),
            None,
            Some(uid),
        ));
        events.push(ev(Event::LeftField, *m, from, None, Some(Cause::Tribute), None, Some(uid)));
    }
    if !as_set {
        let kind = if tributes.is_empty() { ProcKind::Normal } else { ProcKind::Tribute };
        events.push(ev(Event::Summoned, uid, s.place_of(uid), Some(Place::Zone(zone)), None, Some(kind), None));
        events.push(ev(Event::NormalSummoned, uid, s.place_of(uid), Some(Place::Zone(zone)), None, Some(kind), None));
    }
    let mut fx = FxState::clone(&t.fx);
    let used = fx.normals_used(seat);
    fx.normals.insert(seat, used.wrapping_add(1));
    if slot != fx_rules::OWN
        && let Some(g) = fx.grants.get_mut(usize::try_from(slot).expect("a grant's index"))
    {
        g.used = true;
    }
    if as_set {
        fx.set_cards.insert(uid);
    } else {
        fx.summoned.insert(uid, if tributes.is_empty() { ProcKind::Normal } else { ProcKind::Tribute });
    }
    fx.sent.extend(tributes.iter().copied());
    for m in &tributes {
        fx.move_card(*m, Some(&Place::pile(owner(*m), PileKind::Gy, None)));
    }
    fx.move_card(uid, Some(&Place::Zone(zone)));
    let tg = tag(t, uid, FxTag::RULE, FxTag::RULE);
    let tags = actions.iter().map(|_| tg.clone()).collect();
    commit(t, actions, tags, fx, events)
}

#[allow(clippy::too_many_lines)]
#[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, the effect.
fn procedure(t: &FxTable, seat: i32, uid: i32, index: i32, chooser: &mut dyn Chooser) -> FxPlay {
    let s = &t.state;
    if s.active != seat && !s.solo {
        return FxPlay::Refused(fx_rules::NOT_TURN.to_string());
    }
    if !fx_rules::main(s.phase) {
        return FxPlay::Refused("A monster is summoned by its procedure in your Main Phase.".to_string());
    }
    if !fx_rules::open(t) {
        return FxPlay::Refused(fx_rules::NOT_OPEN.to_string());
    }
    if !known(t, uid) {
        return FxPlay::Refused("The engine does not know this card: summon it by hand.".to_string());
    }
    let Some(option) = fx_procs::options(t, seat, uid).into_iter().find(|o| o.index == index) else {
        return FxPlay::Refused(why(t, seat, uid, index));
    };
    let Some(c) = t.card(uid) else { return FxPlay::Refused("That card is not known.".to_string()) };
    let word = fx_rules::proc_word(option.kind);
    let source = FxSource { uid, effect: Word::Known(FxTag::PROC), label: format!("{word} Summon").into() };
    // The materials: one set of the legal ones.
    let k = if option.sets.len() == 1 {
        0
    } else {
        let all: Vec<i32> = option.sets.iter().flatten().copied().collect();
        let among: Vec<i32> = filters::area(Area::Monsters, seat, s).into_iter().filter(|u| all.contains(u)).collect();
        let least = option.sets.iter().map(|x| i32::try_from(x.len()).expect("a few")).min().expect("a set");
        let most = option.sets.iter().map(|x| i32::try_from(x.len()).expect("a few")).max().expect("a set");
        let words = chooser.reads_words();
        let d = Decision::Cards(Cards {
            purpose: Purpose::Material,
            to: if option.kind == ProcKind::Xyz {
                None
            } else {
                Some(Landing { dest: Dest::Gy, seat, positions: Vec::new() })
            },
            from: if words { among.iter().map(|u| s.place_of(*u)).collect() } else { Vec::new() },
            effect: Some(source.clone()),
            ..Cards::new(
                &if words { format!("Materials for {}", c.name) } else { String::new() },
                among.clone(),
                least,
                most,
            )
        });
        let Some(answer) = ask(chooser, &d) else { return FxPlay::Cancelled };
        let mut chosen: Vec<i32> =
            answer.into_iter().map(|i| among[usize::try_from(i).expect("a legal answer")]).collect();
        chosen.sort_unstable();
        chosen.dedup();
        let as_set = |x: &[i32]| {
            let mut v = x.to_vec();
            v.sort_unstable();
            v.dedup();
            v
        };
        let Some(k) = option.sets.iter().position(|x| as_set(x) == chosen) else {
            return FxPlay::Refused(format!("Those materials do not make a {word} Summon of {}.", c.name));
        };
        k
    };
    let materials = option.sets[k].clone();
    let mut now = t.clone();
    let mut pre: Vec<DuelAction> = Vec::new();
    let mut pre_tags: Vec<FxTag> = Vec::new();
    let mut pre_events: Vec<FxEvent> = Vec::new();
    let mut fx = FxState::clone(&t.fx);
    let inherent = match &option.proc {
        Proc::Inherent(p) => Some(p.clone()),
        _ => None,
    };
    if let Some(proc) = &inherent {
        fx = fx_rules::use_(t, seat, uid, &Word::Known(FxTag::PROC), proc.opt.as_ref(), None);
        now = t.with_fx(fx.clone());
        if !proc.cost.is_empty() {
            let act = FxAct {
                bound: bound_to(uid),
                script: t.inst(uid).map(|c| t.book.hash(c.code)).unwrap_or_default(),
                verified: t.book.verified_only,
                ..FxAct::new(seat, uid, t.code(uid).unwrap_or(0), FxTag::PROC, FxTag::COST)
            };
            match fx_steps::run(&now, &act, &proc.cost, chooser) {
                FxRun::Refused(why) => return FxPlay::Refused(why),
                FxRun::Cancelled => return FxPlay::Cancelled,
                FxRun::Done { actions, tags, state, fx: after, events, .. } => {
                    pre.extend(actions);
                    pre_tags.extend(tags);
                    pre_events.extend(events);
                    now = FxTable { state, fx: Rc::new(after.clone()), ..now };
                    fx = after;
                }
            }
        }
    }
    let zones = if inherent.is_some() { fx_rules::summon_zones(&now, seat, uid, &[]) } else { option.zones[k].clone() };
    let wanted = if option.kind == ProcKind::Link {
        Pos::Attack
    } else if let Some(p) = &inherent {
        p.pos
    } else {
        Pos::Either
    };
    // Its zone and its position are the player's, each asked when there is more than one.
    let allowed = fx_steps::positions(wanted, option.kind == ProcKind::Link);
    let closed = if chooser.reads_words() { fx_rules::closed_zones(&now, seat, &zones) } else { Vec::new() };
    let Some(zone) = pick_zone(&zones, chooser, uid, allowed.clone(), source.clone(), closed) else {
        return if zones.is_empty() {
            FxPlay::Refused("No zone is free for it.".to_string())
        } else {
            FxPlay::Cancelled
        };
    };
    let Some(answer) = ask(chooser, &Decision::Position { card: uid, among: allowed.clone(), effect: Some(source) })
    else {
        return FxPlay::Cancelled;
    };
    let position = allowed[usize::try_from(answer[0]).expect("a legal answer")];
    let actions = fx_procs::actions(&now, option.kind, uid, &materials, zone, position);
    let events = fx_procs::events(&now, seat, option.kind, uid, &materials, zone);
    fx.summoned.insert(uid, option.kind);
    fx.proper.insert(uid);
    if option.kind != ProcKind::Xyz {
        fx.sent.extend(materials.iter().copied().filter(|m| now.inst(*m).is_none_or(|c| !c.token)));
    }
    if let Some(code) = t.code(uid) {
        fx.specials.entry(seat).or_default().insert(code);
    } else {
        fx.specials.entry(seat).or_default();
    }
    for m in &materials {
        let to = if option.kind == ProcKind::Xyz {
            Place::Under(Under { host: uid, index: -1 })
        } else {
            Place::pile(now.inst(*m).map_or(seat, |c| c.owner), PileKind::Gy, None)
        };
        fx.move_card(*m, Some(&to));
    }
    fx.move_card(uid, Some(&Place::Zone(zone)));
    fx.proper.insert(uid);
    let tg = tag(t, uid, FxTag::PROC, FxTag::PROC);
    let mut all = pre;
    let mut tags = pre_tags;
    tags.extend(actions.iter().map(|_| tg.clone()));
    all.extend(actions);
    pre_events.extend(events);
    commit(t, all, tags, fx, pre_events)
}

/// Why procedure `index` is not open to `uid` now, in words.
fn why(t: &FxTable, seat: i32, uid: i32, index: i32) -> String {
    let proc = t
        .script(uid)
        .and_then(|s| s.summon.as_ref())
        .and_then(|r| usize::try_from(index).ok().and_then(|i| r.procs.get(i)));
    let Some(proc) = proc else { return "It has no such procedure.".to_string() };
    let kind = match proc {
        Proc::Link(_) => ProcKind::Link,
        Proc::Synchro(_) => ProcKind::Synchro,
        Proc::Xyz(_) => ProcKind::Xyz,
        Proc::Inherent(_) => ProcKind::Inherent,
        _ => return "That is summoned by an effect, not a procedure of its own.".to_string(),
    };
    if let Some(why) = fx_rules::special_refusal(t, seat, uid, kind) {
        return why;
    }
    if let Proc::Inherent(p) = proc {
        if let Some(why) = fx_rules::opt_refusal(t, seat, uid, FxTag::PROC, p.opt.as_ref()) {
            return why.to_string();
        }
        return "Its condition does not hold, or it is not where it is summoned from.".to_string();
    }
    "No legal materials, or no zone left for it.".to_string()
}

/// One zone of `zones` for `card`: the only one, or the chooser's; none when there is none or it cancelled.
fn pick_zone(
    zones: &[Zone],
    chooser: &mut dyn Chooser,
    card: i32,
    positions: Vec<CardPosition>,
    source: FxSource,
    closed: Vec<(Zone, String)>,
) -> Option<Zone> {
    if zones.is_empty() {
        return None;
    }
    let d = Decision::Zone { among: zones.to_vec(), card: Some(card), positions, effect: Some(source), closed };
    ask(chooser, &d).map(|a| zones[usize::try_from(a[0]).expect("a legal answer")])
}

/// The chooser's answer to `d`, or none when it is no legal answer; a decision with one legal answer is not put.
fn ask(chooser: &mut dyn Chooser, d: &Decision) -> Option<Vec<i32>> {
    let count = |n: usize| i32::try_from(n).expect("a few");
    let only = match d {
        Decision::Cards(c) if c.min == c.max && count(c.among.len()) == c.min => {
            Some((0..count(c.among.len())).collect())
        }
        Decision::Zone { among, .. } if among.len() == 1 => Some(vec![0]),
        Decision::Position { among, .. } if among.len() == 1 => Some(vec![0]),
        _ => None,
    };
    if let Some(only) = only {
        chooser.told(d, &only);
        return Some(only);
    }
    let answer = chooser.choose(d);
    legal(d, &answer).then_some(answer)
}

/// `commit(t, actions, tags, fx, events)`: the play. Kotlin applies `actions` to the table here, and again one by one as
/// the play is carried on ([`super::fx_chain::after`]), which alone answers for the table; the port applies them there
/// only, so `state` is still the table before them.
fn commit(t: &FxTable, actions: Vec<DuelAction>, tags: Vec<FxTag>, fx: FxState, events: Vec<FxEvent>) -> FxPlay {
    FxPlay::Done(Done { actions, tags, state: t.state.clone(), fx, events })
}

/// The table's refusal of `actions`, in the words Kotlin's `commit` gives it; a correct engine never meets one.
pub(crate) fn refused(t: &FxTable, actions: &[DuelAction]) -> Option<FxPlay> {
    let made = rules::apply_all(&t.state, actions, None).expect("the physics throws only on a table no engine makes");
    made.err().map(|problem| FxPlay::Refused(format!("The table refused it: {problem}")))
}
