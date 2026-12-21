//! `core/duel/effects/FxChain.kt`: the chain, triggers and timing: activations, spell speeds, priority, resolution and
//! the triggers an event sets off, formed into a chain by SEGOC.
//!
//! Kotlin works out each refusal once a table and keeps it; the port works it out as it is asked, the same answer.
//!
//! Parity lanes: `fx-rules`, `fx-moves`.

use std::borrow::Cow;
use std::rc::Rc;

use crate::board::board_card::CardPosition;
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::state::{PileKind, ZoneKind};
use crate::duel::verbs;
use crate::duel::view::DuelSight;
use crate::kotlin;

use super::card_script::{
    Ban, CardType, Effect, FxMemo, FxTag, Join, Kind, On, Op, Pick, ProcKind, Rel, Respond, Step, Timing, Where, op,
};
use super::fx_engine::{Chooser, Decision, Done, FxMove, FxPlay, FxSource};
use super::fx_filters::{self as filters, FxScope};
use super::fx_procs;
use super::fx_rules;
use super::fx_scribe::{FactsCatalog, FxScribe, FxStop};
use super::fx_state::{Bound, FxEvent, FxLink, FxState, FxTable, Pending, bound_get, bound_to};
use super::fx_steps::{self, FxAct};
use super::fx_walk;
use crate::duel::word::Word;

/// `MOST_LINKS`.
pub const MOST_LINKS: i32 = 32;
/// `MOST_TRIGGERS`.
pub const MOST_TRIGGERS: usize = 64;
/// `NEGATED`: why a card whose effects are negated cannot use them on the field.
pub const NEGATED: &str = "Its effects are negated this turn.";

fn count(n: usize) -> i32 {
    i32::try_from(n).expect("a count the size of an Int")
}

/// `moves(t, seat)`: the activations, passes and resolutions `seat` may make on `t`, already current.
#[must_use]
pub fn moves(t: &FxTable, seat: i32) -> Vec<FxMove> {
    let s = &t.state;
    let mut out = Vec::new();
    if s.chain.is_empty() {
        out.extend(activations(t, seat));
        return out;
    }
    if t.fx.resolving {
        if t.fx.links.iter().any(|l| l.link == count(s.chain.len())) {
            out.push(FxMove::Resolve);
        }
        return out;
    }
    if t.fx.priority.is_some_and(|p| p != seat) {
        return out;
    }
    out.extend(activations(t, seat));
    out.push(FxMove::Pass);
    out
}

/// `next(t)`: the seat with priority while a chain stands, the turn player otherwise.
#[must_use]
pub fn next(t: &FxTable) -> i32 {
    let s = &t.state;
    if s.solo {
        return s.active;
    }
    if !s.chain.is_empty()
        && !t.fx.resolving
        && let Some(p) = t.fx.priority
    {
        return p;
    }
    s.active
}

/// `activations(t, seat)`: every effect `seat` may activate now, in the table's order: its hand, its field, its GY and
/// its banished cards.
#[must_use]
pub fn activations(t0: &FxTable, seat: i32) -> Vec<FxMove> {
    let t = t0.current();
    let s = &t.state;
    let side = s.seat(seat).expect("a seat of the table's");
    let mut out = Vec::new();
    let piles = [
        side.hand.to_vec(),
        filters::area(super::card_script::Area::Field, seat, s),
        side.gy.to_vec(),
        side.banished.to_vec(),
    ];
    for uids in piles {
        for uid in uids {
            let Some(inst) = t.inst(uid) else { continue };
            let Some(script) = t.book.script(inst.code) else { continue };
            if inst.token && inst.code == 0 {
                continue;
            }
            for e in &script.effects {
                if e.kind == Kind::Continuous {
                    continue;
                }
                if work(&t, seat, uid, &e.id, false).is_none() {
                    out.push(FxMove::Activate { uid, effect: e.id.clone() });
                }
            }
        }
    }
    out
}

/// `refusal(t, seat, uid, effect)`: why `seat` may not activate `uid`'s effect now, in words.
#[must_use]
pub fn refusal(t0: &FxTable, seat: i32, uid: i32, effect: &str) -> Option<String> {
    work(&t0.current(), seat, uid, effect, true).map(Cow::into_owned)
}

/// [`refusal`] on a table already current; its words are made only when `told`.
#[allow(clippy::too_many_lines)]
#[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, the effect.
fn work(t: &FxTable, seat: i32, uid: i32, effect: &str, told: bool) -> Option<Cow<'static, str>> {
    let s = &t.state;
    let Some(inst) = t.inst(uid) else { return Some("No such card.".into()) };
    let Some(script) = t.script(uid) else {
        return Some("The engine has no written effect for this card: use it by hand.".into());
    };
    let Some(e) = script.effect(effect) else { return fx_rules::why(told, || format!("It has no effect {effect}.")) };
    if t.book.unread(inst.code, effect) {
        return Some(
            if fx_walk::too_deep(e) {
                "This effect nests deeper than the engine reads."
            } else {
                "This effect is written in a newer build's words."
            }
            .into(),
        );
    }
    if e.kind == Kind::Continuous {
        return Some("A continuous effect is never activated: it applies while the card is face-up.".into());
    }
    let Some(place) = s.place_of(uid) else { return Some("That card has left the duel.".into()) };
    if filters::controller_at(uid, Some(&place), s) != Some(seat) {
        return Some("Only its controller uses it.".into());
    }
    if !e.from.0.iter().any(|w| fx_procs::at(Some(&place), *w, seat)) {
        return fx_rules::why(told, || format!("Not from where it is: {}.", where_words(&e.from.0)));
    }
    let c = t.card(uid);
    match place {
        Place::Zone(_) if e.kind == Kind::Activation => {
            if inst.face_up() {
                return Some("It is face-up already: a card is activated once.".into());
            }
        }
        Place::Zone(_) => {
            if !inst.face_up() {
                return Some("A face-down card's effect is not used.".into());
            }
            if t.negated(uid) {
                return Some(NEGATED.into());
            }
        }
        Place::Pile(p) if p.kind == PileKind::Banished && !inst.face_up() => {
            return Some("A face-down banished card's effect is not used.".into());
        }
        _ => {}
    }
    if matches!(place, Place::Pile(p) if p.kind == PileKind::Hand) && e.kind == Kind::Activation {
        if c.as_ref().is_some_and(|c| c.type_ == CardType::Trap) && !e.from.0.contains(&Where::Hand) {
            return Some("A Trap is Set first, then activated.".into());
        }
        if fx_rules::spell_zones(t, seat, uid).is_empty() {
            return Some(fx_rules::NO_SPELL_ZONE.into());
        }
    }
    if t.fx.resolving {
        return Some("The chain is resolving: nothing is added to it now.".into());
    }
    let size = count(s.chain.len());
    if size >= MOST_LINKS {
        return fx_rules::why(told, || format!("A chain holds at most {MOST_LINKS} links."));
    }
    let speed = fx_rules::speed(e, c.as_deref());
    let waiting = t.fx.pending.iter().any(|p| p.uid == uid && p.effect == effect);
    let mine = s.solo || s.active == seat;
    if e.kind == Kind::Trigger {
        // Spell speed 1, a trigger on an activation too: it never answers a link.
        if !waiting {
            return fx_rules::why(told, || {
                format!(
                    "A trigger effect is used when its event happens: nothing set it off now{}",
                    if t.fx.inferred { " (as far as a log made by hand tells)." } else { "." }
                )
            });
        }
        if !s.chain.is_empty() {
            return Some("It waits for the chain to be over, then goes on a new chain.".into());
        }
    } else if speed <= 1 {
        if !mine {
            return Some(fx_rules::NOT_TURN.into());
        }
        if !fx_rules::main(s.phase) {
            return Some("Spell speed 1: only in your Main Phase.".into());
        }
        if !s.chain.is_empty() {
            return Some("Spell speed 1 starts a chain, never answers one.".into());
        }
        if !t.fx.pending.is_empty() {
            return Some("Triggers wait to go on a chain first.".into());
        }
    } else if s.chain.is_empty() {
        if !t.fx.pending.is_empty() {
            return Some("Triggers wait to go on a chain first.".into());
        }
    } else {
        if t.fx.priority.is_some_and(|p| p != seat) {
            return Some("Your opponent may respond first.".into());
        }
        let top = t.fx.links.iter().rev().find(|l| l.link == size).map_or(2, |l| l.speed);
        if speed < top {
            return fx_rules::why(told, || format!("Spell speed {speed} cannot answer spell speed {top}."));
        }
    }
    if let Some(r) = &e.respond
        && let Some(why) = respond_refusal(t, seat, uid, r)
    {
        return Some(why.into());
    }
    if let Some(why) = fx_rules::set_turn_refusal(t, uid, e) {
        return Some(why.into());
    }
    if let Some(why) = fx_rules::quick_play_refusal(t, seat, uid) {
        return Some(why.into());
    }
    if e.condition.as_ref().is_some_and(|c| !filters::holds(c, &FxScope::new(t, seat, Some(uid)))) {
        return Some("Its condition does not hold now.".into());
    }
    if let Some(why) = fx_rules::opt_refusal(t, seat, uid, effect, e.opt.as_ref()) {
        return Some(why.into());
    }
    if let Some(r) = fx_rules::restricted(t, seat, Ban::Activate, uid) {
        return fx_rules::why(told, || fx_rules::words(&r));
    }
    if let Some(why) = fx_rules::condition_refusal(t, seat, uid, e) {
        return Some(why.into());
    }
    feasible(t, seat, uid, e).map(Cow::Borrowed)
}

/// Why `uid`'s `e` could not be activated now for what it pays and does.
fn feasible(t: &FxTable, seat: i32, uid: i32, e: &Effect) -> Option<&'static str> {
    let act = FxAct {
        link: Some(count(t.state.chain.len()) + 1),
        bound: bound_to(uid),
        ..FxAct::new(seat, uid, t.code(uid).unwrap_or(0), e.id.clone(), FxTag::COST)
    };
    if !fx_steps::able(t, &act, &e.cost) {
        return Some("Its cost cannot be paid now.");
    }
    if !fx_steps::able_targets(t, &act, &e.targets) {
        return Some("It has no legal target now.");
    }
    if !fx_steps::able(t, &act, fx_steps::first_part(&e.does)) {
        return Some("It would do nothing now.");
    }
    None
}

/// Why `r` is not met by the newest link.
fn respond_refusal(t: &FxTable, seat: i32, uid: i32, r: &Respond) -> Option<String> {
    let s = &t.state;
    let Some(top) = s.chain.last() else {
        return Some("It answers an activation: there is none to answer.".to_string());
    };
    let ok = match r.seat {
        Rel::You => top.seat == seat,
        Rel::Them => top.seat != seat,
        Rel::Any => true,
    };
    if !ok {
        return Some(format!(
            "It answers {} activations.",
            if r.seat == Rel::Them { "your opponent's" } else { "your own" }
        ));
    }
    if let Some(about) = &r.about
        && top.uid.is_none_or(|u| !filters::matches(about, u, &FxScope::new(t, seat, Some(uid))))
    {
        return Some("It does not answer that card.".to_string());
    }
    if !r.includes.is_empty() {
        let size = count(s.chain.len());
        let link = t.fx.links.iter().rev().find(|l| l.link == size);
        let Some(effect) = link.filter(|l| !l.effect.is_empty()).and_then(|l| t.book.effect(l.card, &l.effect)) else {
            return Some("The engine cannot tell what that link includes.".to_string());
        };
        let has = fx_walk::includes(effect);
        if !r.includes.iter().all(|i| has.contains(i)) {
            return Some("That activation does not include what it answers.".to_string());
        }
    }
    None
}

fn where_words(from: &[Where]) -> String {
    if from.len() == 1 {
        where_word(from[0]).to_string()
    } else {
        from.iter().map(|w| where_word(*w)).collect::<Vec<_>>().join(" or ")
    }
}

fn where_word(w: Where) -> &'static str {
    match w {
        Where::Hand => "the hand",
        Where::Deck => "the Deck",
        Where::Extra => "the Extra Deck",
        Where::MonsterZone => "a Monster Zone",
        Where::SpellZone => "a Spell & Trap Zone",
        Where::FieldZone => "the Field Zone",
        Where::Gy => "the GY",
        Where::Banished => "banishment",
    }
}

/// `play(t, seat, move, chooser)`: an activation, a pass or a resolution made.
pub fn play(t0: &FxTable, seat: i32, m: &FxMove, chooser: &mut dyn Chooser) -> FxPlay {
    let t = t0.current();
    match m {
        FxMove::Activate { uid, effect } => {
            if let Some(why) = refusal(&t, seat, *uid, effect) {
                return FxPlay::Refused(why);
            }
            FxScribe::play(t, chooser, Some(seat), |sc| activate(sc, seat, *uid, effect))
        }
        FxMove::Pass => {
            let s = t.state.clone();
            if s.chain.is_empty() {
                return FxPlay::Refused("There is no chain to pass on.".to_string());
            }
            if t.fx.resolving {
                return FxPlay::Refused("The chain is resolving: resolve its next link.".to_string());
            }
            if t.fx.priority.is_some_and(|p| p != seat) {
                return FxPlay::Refused("It is not your priority: your opponent may respond first.".to_string());
            }
            FxScribe::play(t, chooser, Some(seat), |sc| {
                let tag = rule(sc, 0);
                sc.emit(DuelAction::Answer(action::Answer { seat, respond: false }), tag)?;
                if sc.t.fx.passes >= 2 || s.solo {
                    resolve(sc)?;
                }
                Ok(())
            })
        }
        FxMove::Resolve => {
            if t.state.chain.is_empty() {
                return FxPlay::Refused("There is no chain to resolve.".to_string());
            }
            FxScribe::play(t, chooser, Some(seat), resolve)
        }
        _ => FxPlay::Refused("Not a chain move.".to_string()),
    }
}

fn rule(sc: &FxScribe, uid: i32) -> FxTag {
    FxTag {
        memo: Some(Rc::new(FxMemo::batch(sc.t.fx.batch.wrapping_add(1)))),
        ..FxTag::of(uid, FxTag::RULE, FxTag::RULE)
    }
}

/// `activate(sc, seat, uid, effect)`: the card's move, costs, targets and link.
#[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, the effect.
pub(crate) fn activate(sc: &mut FxScribe, seat: i32, uid: i32, effect: &Word) -> Result<(), FxStop> {
    let t = sc.t.clone();
    let Some(script) = t.script(uid) else { return Err(FxStop::refuse("No written effect.")) };
    let Some(e) = script.effect(effect) else {
        return Err(FxStop::refuse(format!("It has no effect {effect}.")));
    };
    let code = t.code(uid).unwrap_or(0);
    let link = count(t.state.chain.len()) + 1;
    let act = FxAct {
        link: Some(link),
        bound: bound_to(uid),
        script: t.book.hash(code),
        verified: t.book.verified_only,
        ..FxAct::new(seat, uid, code, effect.clone(), FxTag::ACTIVATE)
    };
    let tag = |sc: &FxScribe, part: &'static str| FxTag {
        part: Word::Known(part),
        memo: Some(Rc::new(FxMemo::batch(sc.t.fx.batch.wrapping_add(1)))),
        ..act.tag()
    };
    // The card's own move: a Spell or Trap from the hand to its zone, a set one turned face-up.
    if e.kind == Kind::Activation {
        match t.state.place_of(uid) {
            Some(Place::Pile(p)) if p.kind == PileKind::Hand => {
                let zones = fx_rules::spell_zones(&sc.t, seat, uid);
                if zones.is_empty() {
                    return Err(FxStop::refuse(fx_rules::NO_SPELL_ZONE));
                }
                let closed = if sc.words() { fx_rules::closed_zones(&sc.t, seat, &zones) } else { Vec::new() };
                let d = Decision::Zone {
                    among: zones.clone(),
                    card: Some(uid),
                    positions: vec![CardPosition::FaceUpAtk],
                    effect: Some(FxSource { uid, effect: effect.clone(), label: e.label.clone() }),
                    closed,
                };
                let z = zones[usize::try_from(sc.ask(&d)?[0]).expect("a legal answer")];
                // A new Field Spell replaces the old.
                if z.kind == ZoneKind::Field
                    && let Some(old) = fx_rules::at(&sc.t.state, &z)
                {
                    let owner = sc.t.inst(old).map_or(seat, |c| c.owner);
                    let to = Place::pile(owner, PileKind::Gy, None);
                    let tg = tag(sc, FxTag::ACTIVATE);
                    sc.emit(
                        DuelAction::Move(action::Move {
                            uid: old,
                            to,
                            pos: None,
                            how: Some(Word::Known("send")),
                            over: false,
                        }),
                        tg,
                    )?;
                }
                let tg = tag(sc, FxTag::ACTIVATE);
                let m = action::Move {
                    uid,
                    to: Place::Zone(z),
                    pos: Some(CardPosition::FaceUpAtk),
                    how: Some(Word::Known("activate")),
                    over: false,
                };
                sc.emit(DuelAction::Move(m), tg)?;
            }
            Some(Place::Zone(_)) if sc.t.inst(uid).is_some_and(|c| !c.face_up()) => {
                let tg = tag(sc, FxTag::ACTIVATE);
                sc.emit(DuelAction::Position(action::Position { uid, pos: CardPosition::FaceUpAtk }), tg)?;
            }
            _ => {}
        }
    }
    let paid = fx_steps::exec(sc, &FxAct { part: Word::Known(FxTag::COST), ..act.clone() }, &e.cost)?;
    if !paid.whole {
        return Err(FxStop::refuse("Its cost cannot be paid in full."));
    }
    let aimed =
        fx_steps::targets_of(sc, &FxAct { bound: paid.bound, declared: paid.declared, ..act.clone() }, &e.targets)?;
    let targets = bound_get(&aimed.bound, Pick::TARGETS).cloned().unwrap_or_default();
    let bound: Bound = aimed.bound.iter().filter(|(k, _)| k != Pick::SELF).cloned().collect();
    let memo = FxMemo {
        batch: Some(sc.t.fx.batch.wrapping_add(1)),
        bound: crate::kotlinx::Map(bound.to_vec()),
        declared: crate::kotlinx::Map(aimed.declared.to_vec()),
        ..FxMemo::default()
    };
    sc.emit(
        DuelAction::ChainAdd(action::ChainAdd { seat, uid: Some(uid), note: e.label.clone(), targets }),
        FxTag { memo: Some(Rc::new(memo)), ..act.tag() },
    )?;
    // "The turn you activate this": its conditions bind from the activation, lifted only if the activation is negated.
    if !e.leaves.is_empty() {
        let steps: Vec<Step> = e
            .leaves
            .iter()
            .map(|r| Step::new(Op::Restrict(op::Restrict { restriction: r.clone() }), Join::With))
            .collect();
        fx_steps::exec(sc, &FxAct { bound: aimed.bound, declared: aimed.declared, ..act }, &steps)?;
    }
    Ok(())
}

/// `resolve(sc)`: the newest link resolves; with the last one, the triggers waiting form a new chain.
pub(crate) fn resolve(sc: &mut FxScribe) -> Result<(), FxStop> {
    let t = sc.t.clone();
    let n = count(t.state.chain.len());
    if n == 0 {
        return Err(FxStop::refuse("There is no chain to resolve."));
    }
    let cl = t.state.chain.last().expect("a link").clone();
    let Some(fl) = t.fx.links.iter().rev().find(|l| l.link == n).cloned() else {
        return Err(FxStop::refuse(format!("The engine did not see Chain Link {n} activated: resolve it by hand.")));
    };
    if fl.effect.is_empty() {
        return Err(FxStop::refuse(format!(
            "The engine cannot tell which effect Chain Link {n} is: resolve it by hand."
        )));
    }
    let Some(e) = t.book.effect(fl.card, &fl.effect) else {
        return Err(FxStop::refuse(format!("Chain Link {n} has no written effect: resolve it by hand.")));
    };
    if t.book.unread(fl.card, &fl.effect) {
        return Err(FxStop::refuse(format!("Chain Link {n}'s effect is written in a newer build's words.")));
    }
    let act = FxAct {
        link: Some(n),
        bound: fl.bound.clone(),
        script: fl.script.clone(),
        verified: fl.verified,
        declared: fl.declared.clone(),
        ..FxAct::new(fl.seat, fl.uid, fl.card, fl.effect.clone(), FxTag::RESOLVE)
    };
    // Its card's effects negated since it was activated on the field: it resolves doing nothing.
    let quelled = fl.uid != 0 && t.fx.life(fl.uid) == fl.life && t.negated(fl.uid);
    if !cl.negated && !fl.effect_negated && !quelled {
        let bound = recheck(sc, &act, &fl, e)?;
        fx_steps::exec(sc, &FxAct { bound, ..act.clone() }, &e.does)?;
    }
    let now = sc.t.clone();
    for a in verbs::resolve(&now.state, &FactsCatalog(&now.facts), false) {
        let tag = if a == DuelAction::ChainResolve {
            FxTag { memo: Some(Rc::new(FxMemo::batch(sc.t.fx.batch.wrapping_add(1)))), ..act.tag() }
        } else {
            let uid = match &a {
                DuelAction::Move(m) => m.uid,
                _ => 0,
            };
            rule(sc, uid)
        };
        sc.emit(a, tag)?;
    }
    if sc.t.state.chain.is_empty() {
        segoc(sc)?;
    }
    Ok(())
}

/// `fl`'s targets checked again as it resolves: each that moved since, or no longer matches its pick, is dropped
/// and said.
fn recheck(sc: &mut FxScribe, act: &FxAct, fl: &FxLink, e: &Effect) -> Result<Bound, FxStop> {
    if e.targets.is_empty() {
        return Ok(fl.bound.clone());
    }
    let t = sc.t.clone();
    let scope = act.scope(&t);
    let mut gone: Vec<i32> = Vec::new();
    for (i, p) in e.targets.iter().enumerate() {
        let mine = bound_get(&fl.bound, &fx_steps::target_key(i)).cloned().unwrap_or_default();
        let legal = filters::candidates(&Pick { ref_: None, bind: None, ..p.clone() }, &scope);
        for u in mine {
            let moved = t.inst(u).is_none() || fl.lives.get(&u).is_some_and(|l| *l != t.fx.life(u));
            if (moved || !legal.contains(&u)) && !gone.contains(&u) {
                gone.push(u);
            }
        }
    }
    if gone.is_empty() {
        return Ok(fl.bound.clone());
    }
    let keep: Bound = fl
        .bound
        .iter()
        .map(|(k, v)| {
            let target = k == Pick::TARGETS
                || k.starts_with(&format!("{}#", Pick::TARGETS))
                || e.targets.iter().any(|p| p.bind.as_deref() == Some(k));
            (k.clone(), if target { v.iter().copied().filter(|u| !gone.contains(u)).collect() } else { v.clone() })
        })
        .collect();
    let words = if gone.len() == 1 { "a target is".to_string() } else { format!("{} targets are", gone.len()) };
    let text = format!("Chain Link {}: {words} no longer there or no longer fits, and dropped.", fl.link);
    let tag = FxTag { memo: Some(Rc::new(FxMemo::batch(sc.t.fx.batch))), ..act.tag() };
    sc.emit(DuelAction::Note(action::Note { text, seat: Some(fl.seat) }), tag)?;
    Ok(keep)
}

/// `gather(t, events)`: the triggers `events` set off, put in the pending list to wait for the chain or action to end.
#[must_use]
pub fn gather(t: &FxTable, events: &[FxEvent]) -> FxState {
    if events.is_empty() || t.book.triggers().is_empty() {
        return FxState::clone(&t.fx);
    }
    // No trigger of the book waits for an event of these kinds: nothing fits.
    if !events.iter().any(|e| t.book.awaited().contains(&e.event)) {
        return FxState::clone(&t.fx);
    }
    let s = &t.state;
    let watchers: Cow<'_, [i32]> = match s.cards.printed(&t.book, &t.facts) {
        Some(printed) => Cow::Borrowed(&printed.watchers),
        None => {
            let watch = s.cards.values().filter(|c| !c.token && t.book.watches(c.code));
            let mut watchers: Vec<i32> = watch.map(|c| c.uid).collect();
            watchers.sort_unstable();
            Cow::Owned(watchers)
        }
    };
    if watchers.is_empty() {
        return FxState::clone(&t.fx);
    }
    let mut pending = t.fx.pending.clone();
    for ev in events {
        for uid in watchers.iter() {
            let uid = *uid;
            let Some(script) = t.script(uid) else { continue };
            // Where the card is and who controls it, asked only once one of its effects fits the event.
            let mut placed: Option<(Place, i32)> = None;
            for e in &script.effects {
                if e.kind != Kind::Trigger || t.book.unread(script.card, &e.id) {
                    continue;
                }
                let Some(tr) = &e.trigger else { continue };
                if !fits(&tr.on, ev) {
                    continue;
                }
                if ev.uid != 0 && tr.self_ && ev.uid != uid {
                    continue;
                }
                let (place, seat) = if let Some(p) = placed {
                    p
                } else {
                    let Some(place) = s.place_of(uid) else { break };
                    let Some(seat) = filters::controller_at(uid, Some(&place), s) else { break };
                    placed = Some((place, seat));
                    (place, seat)
                };
                if ev.uid != 0
                    && !tr.self_
                    && tr
                        .about
                        .as_ref()
                        .is_some_and(|about| !filters::matches(about, ev.uid, &FxScope::new(t, seat, Some(uid))))
                {
                    continue;
                }
                if !e.from.0.iter().any(|w| fx_procs::at(Some(&place), *w, seat)) {
                    continue;
                }
                if pending.iter().any(|p| p.uid == uid && p.effect == e.id) {
                    continue;
                }
                if pending.len() >= MOST_TRIGGERS {
                    return FxState { pending, ..FxState::clone(&t.fx) };
                }
                pending.push(Pending {
                    uid,
                    card: t.code(uid).unwrap_or(0),
                    effect: e.id.clone(),
                    seat,
                    mandatory: !tr.optional,
                    event: ev.clone(),
                    last: true,
                });
            }
        }
    }
    if pending.len() == t.fx.pending.len() {
        FxState::clone(&t.fx)
    } else {
        FxState { pending, ..FxState::clone(&t.fx) }
    }
}

/// Whether the event `ev` is the one `on` waits for.
fn fits(on: &On, ev: &FxEvent) -> bool {
    if on.event != ev.event {
        return false;
    }
    if on.cause.is_some() && on.cause != ev.cause {
        return false;
    }
    if let Some(from) = on.from
        && !where_is(ev.from.as_ref(), from)
    {
        return false;
    }
    if !on.summon.is_empty() {
        let Some(k) = ev.summon else { return false };
        let special = !matches!(k, ProcKind::Normal | ProcKind::Tribute | ProcKind::Flip);
        if !on.summon.iter().any(|x| {
            *x == k || (*x == ProcKind::Normal && k == ProcKind::Tribute) || (*x == ProcKind::Special && special)
        }) {
            return false;
        }
    }
    true
}

/// Whether `p` is a `where`, whoever's side.
fn where_is(p: Option<&Place>, w: Where) -> bool {
    match p {
        Some(Place::Pile(x)) => fx_procs::at(p, w, x.seat),
        Some(Place::Zone(z)) => fx_procs::at(p, w, z.seat),
        _ => false,
    }
}

/// `segoc(sc)`: the triggers waiting form a new chain, with the chain empty, in the rulebook's order.
pub(crate) fn segoc(sc: &mut FxScribe) -> Result<(), FxStop> {
    if !sc.t.state.chain.is_empty() || sc.t.fx.pending.is_empty() {
        return Ok(());
    }
    // Optional WHEN triggers whose event was not last miss the timing.
    for p in &sc.t.fx.pending.clone() {
        if !p.mandatory && !p.last && timing(&sc.t, p) == Some(Timing::When) {
            skip(sc, p, "missed the timing")?;
        }
    }
    let tp = sc.t.state.active;
    for (seat, mandatory) in [(tp, true), (1 - tp, true), (tp, false), (1 - tp, false)] {
        let mut group: Vec<Pending> =
            sc.t.fx.pending.iter().filter(|p| p.seat == seat && p.mandatory == mandatory).cloned().collect();
        if group.is_empty() {
            continue;
        }
        let mut usable_now = Vec::new();
        for p in group {
            let t = sc.t.clone();
            match usable(&t, &p) {
                Some(why) => skip(sc, &p, &why)?,
                None => usable_now.push(p),
            }
        }
        group = usable_now;
        // Each decision says whose it is; its words never name a card hidden from the seat whose move this is.
        let viewer = sc.by.unwrap_or(tp);
        if !mandatory {
            let mut yes_now = Vec::new();
            for p in group {
                let t = sc.t.clone();
                let label_of = t.book.effect(p.card, &p.effect).map(|e| e.label.clone()).unwrap_or_default();
                let d = Decision::YesNo {
                    why: format!("{}use {}?", whose(viewer, seat), label(&t, &p, Some(viewer))),
                    effect: Some(FxSource { uid: p.uid, effect: p.effect.clone(), label: label_of }),
                    by: Some(seat),
                };
                let yes = sc.ask(&d)?[0] == 1;
                if yes {
                    yes_now.push(p);
                } else {
                    skip(sc, &p, "not used")?;
                }
            }
            group = yes_now;
        }
        let ordered: Vec<Pending> = if group.len() > 1 {
            let t = sc.t.clone();
            let labels = group.iter().map(|p| label(&t, p, Some(viewer))).collect();
            let d = Decision::Order { triggers: group.clone(), labels, by: Some(seat) };
            sc.ask(&d)?.into_iter().map(|i| group[usize::try_from(i).expect("a legal answer")].clone()).collect()
        } else {
            group
        };
        for p in ordered {
            let t = sc.t.clone();
            match usable(&t, &p) {
                Some(why) => skip(sc, &p, &why)?,
                None => activate(sc, p.seat, p.uid, &p.effect)?,
            }
        }
    }
    Ok(())
}

fn whose(viewer: i32, seat: i32) -> &'static str {
    if seat == viewer { "" } else { "Your opponent's trigger: " }
}

fn timing(t: &FxTable, p: &Pending) -> Option<Timing> {
    t.book.effect(p.card, &p.effect).and_then(|e| e.trigger.as_ref()).map(|tr| tr.timing)
}

/// A waiting trigger's card and effect, in words: "a card's effect" where `viewer` cannot see it.
fn label(t: &FxTable, p: &Pending, viewer: Option<i32>) -> String {
    let seen = viewer.is_none_or(|v| DuelSight::sees(&t.state, p.uid, Some(v)));
    let e = t.book.effect(p.card, &p.effect);
    if !seen {
        return "a card's effect".to_string();
    }
    let name = t.card(p.uid).map_or_else(|| "a card".to_string(), |c| c.name.clone());
    format!("{name}'s {}", e.map(|e| e.label.clone()).filter(|l| !kotlin::is_blank(l)).unwrap_or(Word::Known("effect")))
}

/// Why the waiting trigger `p` cannot go on the chain now.
fn usable(t: &FxTable, p: &Pending) -> Option<String> {
    let Some(inst) = t.inst(p.uid) else { return Some("it left the duel".to_string()) };
    let Some(e) = t.script(p.uid).and_then(|s| s.effect(&p.effect)) else {
        return Some("it has no such effect".to_string());
    };
    let Some(place) = t.state.place_of(p.uid) else { return Some("it left the duel".to_string()) };
    if !e.from.0.iter().any(|w| fx_procs::at(Some(&place), *w, p.seat)) {
        return Some("it is no longer where it is used from".to_string());
    }
    if matches!(place, Place::Zone(_)) && !inst.face_up() {
        return Some("it is face-down".to_string());
    }
    if count(t.state.chain.len()) >= MOST_LINKS {
        return Some("the chain is full".to_string());
    }
    if e.condition.as_ref().is_some_and(|c| !filters::holds(c, &FxScope::new(t, p.seat, Some(p.uid)))) {
        return Some("its condition does not hold".to_string());
    }
    if fx_rules::opt_refusal(t, p.seat, p.uid, &p.effect, e.opt.as_ref()).is_some() {
        return Some("once per turn: used".to_string());
    }
    if fx_rules::restricted(t, p.seat, Ban::Activate, p.uid).is_some() {
        return Some("a restriction forbids it".to_string());
    }
    if fx_rules::condition_refusal(t, p.seat, p.uid, e).is_some() {
        return Some("a condition of its own forbids it".to_string());
    }
    feasible(t, p.seat, p.uid, e).map(|why| {
        let mut units: Vec<u16> = why.encode_utf16().collect();
        if let Some(first) = units.first_mut() {
            *first = kotlin::lowercase_char(*first);
        }
        let lowered = String::from_utf16_lossy(&units);
        let trimmed = lowered.strip_suffix('.').unwrap_or(&lowered);
        trimmed.strip_suffix(" now").unwrap_or(trimmed).to_string()
    })
}

/// `p` let go, said in the log; a card hidden from the other seat now is not named.
fn skip(sc: &mut FxScribe, p: &Pending, why: &str) -> Result<(), FxStop> {
    let t = sc.t.clone();
    let hidden = matches!(t.state.place_of(p.uid), Some(Place::Pile(x)) if matches!(x.kind, PileKind::Hand | PileKind::Deck | PileKind::Extra))
        || t.inst(p.uid).is_some_and(|c| !c.face_up());
    let what = if hidden { "A card's trigger".to_string() } else { label(&t, p, None) };
    let tag = FxTag {
        script: t.book.hash(p.card),
        verified: t.book.verified_only,
        memo: Some(Rc::new(FxMemo::batch(t.fx.batch))),
        ..FxTag::of(p.uid, p.effect.clone(), FxTag::SKIP)
    };
    sc.emit(DuelAction::Note(action::Note { text: format!("{what}: {why}."), seat: Some(p.seat) }), tag)
}

/// `after(t, seat, p, chooser)`: a summon, a procedure or a phase carried on, each of its entries given its batch and
/// folded again, then the triggers it set off put on a chain.
pub(crate) fn after(t: &FxTable, seat: i32, p: Done, chooser: &mut dyn Chooser) -> FxPlay {
    let given = p.tags.iter().filter_map(|g| g.memo.as_ref().and_then(|m| m.batch)).max();
    let next = given.unwrap_or(t.fx.batch).wrapping_add(1);
    let tags: Vec<FxTag> = p
        .tags
        .iter()
        .map(|g| {
            if g.memo.as_ref().is_some_and(|m| m.batch.is_some()) {
                g.clone()
            } else {
                let memo = FxMemo { batch: Some(next), ..g.memo.as_deref().cloned().unwrap_or_default() };
                FxTag { memo: Some(Rc::new(memo)), ..g.clone() }
            }
        })
        .collect();
    let mut sc = FxScribe::new(t.clone(), chooser, Some(seat));
    let made = (|| -> Result<usize, FxStop> {
        for (i, a) in p.actions.iter().enumerate() {
            sc.emit(a.clone(), tags[i].clone())?;
        }
        let own = sc.events.len();
        segoc(&mut sc)?;
        Ok(own)
    })();
    match made {
        Ok(own) => {
            let mut events = p.events;
            events.extend(sc.events.iter().skip(own).cloned());
            let done = sc.done(Vec::new());
            FxPlay::Done(Done { events, ..done })
        }
        Err(stop) => stop.play(),
    }
}
