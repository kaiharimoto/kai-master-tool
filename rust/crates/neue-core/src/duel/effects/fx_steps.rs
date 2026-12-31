//! `core/duel/effects/FxSteps.kt`: the step executor. Every op is turned into ordinary `DuelAction`s with its `how`
//! word, each applied by the physics as it is made and folded into the engine's state from its tagged entry.
//!
//! Steps joined by "and", "and if you do" or "also" are one batch; "then" and "also, after that" begin a new one. A run
//! joined by "and" happens both or neither. Choices are the chooser's, asked only when there is more than one legal
//! answer.
//!
//! Parity lanes: `fx-rules`, `fx-moves`.

use std::rc::Rc;
use std::sync::Arc;

use crate::board::board_card::CardPosition;
use crate::duel::action::{self, DuelAction, Pile, Place, Under, Zone};
use crate::duel::state::{DuelState, PileKind, UNTIL_DUEL, ZoneKind};
use crate::duel::verbs;
use crate::duel::view::DuelSight;
use crate::duel::word::Word;
use crate::kotlin;

use super::card_script::{
    Area, Ban, CardAttribute, CardFrame, DeclareKind, Declared, Dest, Filter, FxMemo, FxTag, FxToken, Join,
    LevelChange, LinkRef, NegWhat, Negation, Op, Pick, Pos, Proc, ProcKind, Rel, Restriction, Spot, Step, op,
};
use super::fx_engine::{Cards, Chooser, Decision, FxSource, Landing, Purpose, StepKind};
use super::fx_filters::{self as filters, FxScope};
use super::fx_fold;
use super::fx_procs::{self, ProcOption};
use super::fx_rules;
use super::fx_scribe::{FactsCatalog, FxScribe, FxStop};
use super::fx_state::{Bound, Declarations, FxEvent, FxState, FxTable, bound_get, bound_put, declared_put};
use super::fx_summons;

/// `MOST_DEPTH`: how deep steps may nest for the engine to run them.
pub const MOST_DEPTH: i32 = 16;

/// `NOT_OFFERED`: why a card in a place an effect looked in is not offered.
pub const NOT_OFFERED: &str = "Not one this effect can choose";
/// `THIS_CARD`.
pub const THIS_CARD: &str = "The card using the effect";

/// `TYPES`: the monster Types a declaration offers.
pub const TYPES: &[&str] = &[
    "Aqua",
    "Beast",
    "Beast-Warrior",
    "Cyberse",
    "Dinosaur",
    "Divine-Beast",
    "Dragon",
    "Fairy",
    "Fiend",
    "Fish",
    "Illusion",
    "Insect",
    "Machine",
    "Plant",
    "Psychic",
    "Pyro",
    "Reptile",
    "Rock",
    "Sea Serpent",
    "Spellcaster",
    "Thunder",
    "Warrior",
    "Winged Beast",
    "Wyrm",
    "Zombie",
];

/// `FxAct`: who is running steps, for what.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct FxAct {
    pub seat: i32,
    pub uid: i32,
    pub card: i32,
    pub effect: Word,
    pub part: Word,
    pub link: Option<i32>,
    pub bound: Bound,
    pub script: Word,
    pub verified: bool,
    pub declared: Declarations,
}

impl FxAct {
    /// An act with no link, nothing bound, no script.
    #[must_use]
    pub fn new(seat: i32, uid: i32, card: i32, effect: impl Into<Word>, part: &'static str) -> Self {
        Self {
            seat,
            uid,
            card,
            effect: effect.into(),
            part: Word::Known(part),
            link: None,
            bound: Bound::default(),
            script: Word::default(),
            verified: false,
            declared: Declarations::default(),
        }
    }

    /// `scope(t)`: the eyes this act's filters and conditions are judged through.
    #[must_use]
    pub fn scope<'a>(&self, t: &'a FxTable) -> FxScope<'a> {
        FxScope { t, seat: self.seat, self_: Some(self.uid), bound: self.with_self(), declared: self.declared.clone() }
    }

    /// `withSelf()`: `bound` with [`Pick::SELF`] bound to this act's card.
    fn with_self(&self) -> Bound {
        let mut out = self.bound.clone();
        if bound_get(&out, Pick::SELF).is_none_or(|v| *v != [self.uid]) {
            bound_put(&mut out, &Word::Known(Pick::SELF), vec![self.uid]);
        }
        out
    }

    /// `tag()`.
    #[must_use]
    pub fn tag(&self) -> FxTag {
        FxTag {
            uid: self.uid,
            effect: self.effect.clone(),
            part: self.part.clone(),
            link: self.link,
            script: self.script.clone(),
            verified: self.verified,
            memo: None,
        }
    }
}

/// `FxRun`: what running steps came to.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // Kotlin's sealed result, made once a run: a box would buy nothing.
pub enum FxRun {
    /// `Done`.
    Done {
        /// `actions`.
        actions: Vec<DuelAction>,
        /// `tags`.
        tags: Vec<FxTag>,
        /// `state`.
        state: Rc<DuelState>,
        /// `fx`.
        fx: FxState,
        /// `events`.
        events: Vec<FxEvent>,
        /// `bound`.
        bound: Bound,
        /// `whole`: every step happened in full.
        whole: bool,
        /// `declared`.
        declared: Declarations,
    },
    /// `Refused`.
    Refused(String),
    /// `Cancelled`.
    Cancelled,
}

fn stopped(stop: FxStop) -> FxRun {
    match stop {
        FxStop::Cancel => FxRun::Cancelled,
        FxStop::Refuse(why) => FxRun::Refused(why),
    }
}

/// `run(t, act, steps, chooser)`.
pub fn run(t: &FxTable, act: &FxAct, steps: &[Step], chooser: &mut dyn Chooser) -> FxRun {
    if steps.is_empty() {
        return FxRun::Done {
            actions: Vec::new(),
            tags: Vec::new(),
            state: t.state.clone(),
            fx: FxState::clone(&t.fx),
            events: Vec::new(),
            bound: act.bound.clone(),
            whole: true,
            declared: act.declared.clone(),
        };
    }
    let mut sc = FxScribe::new(t.clone(), chooser, Some(act.seat));
    match exec(&mut sc, act, steps) {
        Ok(r) => FxRun::Done {
            actions: sc.actions.clone(),
            tags: sc.tags.clone(),
            state: sc.t.state.clone(),
            fx: FxState::clone(&sc.t.fx),
            events: sc.events.clone(),
            bound: r.bound,
            whole: r.whole,
            declared: r.declared,
        },
        Err(stop) => stopped(stop),
    }
}

/// `target(t, act, targets, chooser)`: targets chosen for `act` as it is activated.
pub fn target(t: &FxTable, act: &FxAct, targets: &[Pick], chooser: &mut dyn Chooser) -> FxRun {
    let empty = |bound: Bound, whole: bool, declared: Declarations, t: &FxTable| FxRun::Done {
        actions: Vec::new(),
        tags: Vec::new(),
        state: t.state.clone(),
        fx: FxState::clone(&t.fx),
        events: Vec::new(),
        bound,
        whole,
        declared,
    };
    if targets.is_empty() {
        return empty(act.bound.clone(), true, act.declared.clone(), t);
    }
    let mut sc = FxScribe::new(t.clone(), chooser, Some(act.seat));
    match targets_of(&mut sc, act, targets) {
        Ok(r) => {
            let now = sc.t.clone();
            empty(r.bound, r.whole, r.declared, &now)
        }
        Err(stop) => stopped(stop),
    }
}

/// `Result`: what a run of steps came to inside a move.
pub(crate) struct Ran {
    pub whole: bool,
    pub bound: Bound,
    pub declared: Declarations,
}

pub(crate) fn exec(sc: &mut FxScribe, act: &FxAct, steps: &[Step]) -> Result<Ran, FxStop> {
    let mut c = Ctx::new(sc, act);
    let whole = c.steps(steps)?;
    Ok(Ran { whole, bound: c.bound, declared: c.declared })
}

pub(crate) fn targets_of(sc: &mut FxScribe, act: &FxAct, picks: &[Pick]) -> Result<Ran, FxStop> {
    let mut c = Ctx::new(sc, act);
    c.targets(picks)?;
    Ok(Ran { whole: true, bound: c.bound, declared: c.declared })
}

/// `targetKey(i)`: the binding of target pick `i` alone.
#[must_use]
pub fn target_key(i: usize) -> String {
    format!("{}#{i}", Pick::TARGETS)
}

// ---- what could happen, without choosing ----------------------------------------------------------------------

/// `able(t, act, steps)`: whether every one of `steps` could happen now.
#[must_use]
pub fn able(t: &FxTable, act: &FxAct, steps: &[Step]) -> bool {
    steps.iter().all(|s| able_op(t, act, &s.op))
}

/// `andRun(steps, from)`: the last index of the run of steps joined by "and" that starts at `from`.
#[must_use]
pub fn and_run(steps: &[Step], from: usize) -> usize {
    let mut j = from;
    while j + 1 < steps.len() && steps[j + 1].link == Join::And {
        j += 1;
    }
    j
}

/// `firstPart(steps)`: the first step and the "and" run it starts.
#[must_use]
pub fn first_part(steps: &[Step]) -> &[Step] {
    if steps.is_empty() { steps } else { &steps[..=and_run(steps, 0)] }
}

fn count(n: usize) -> i32 {
    i32::try_from(n).expect("a count the size of an Int")
}

/// `ableTargets(t, act, targets)`: whether each pick has enough legal targets now, none chosen twice.
#[must_use]
pub fn able_targets(t: &FxTable, act: &FxAct, targets: &[Pick]) -> bool {
    let scope = act.scope(t);
    let mut used = 0_i32;
    for p in targets {
        let n = count(filters::candidates(p, &scope).len()) - used;
        let need = if p.up_to || p.all { 1 } else { p.n.clamp(1, Pick::MOST) };
        if n < need {
            return false;
        }
        used += need;
    }
    true
}

/// `able(t, act, op)`: whether `op` could happen now for `act`, at all.
#[must_use]
pub fn able_op(t: &FxTable, act: &FxAct, op: &Op) -> bool {
    let scope = act.scope(t);
    let seat = act.seat;
    let s = &t.state;
    let enough = |p: &Pick, keep: &dyn Fn(i32) -> bool| -> bool {
        if let Some(r) = &p.ref_
            && r != Pick::SELF
            && bound_get(&act.bound, r).is_none()
        {
            return true;
        }
        let n = count(filters::candidates(p, &scope).into_iter().filter(|u| keep(*u)).count());
        n >= if p.all || p.up_to || p.ref_.is_some() {
            1
        } else if p.top {
            p.n.max(1)
        } else {
            p.n.clamp(1, Pick::MOST)
        }
    };
    let any = |_: i32| true;
    match op {
        Op::Move(o) => enough(&o.pick, &any),
        Op::Add(o) => enough(&o.pick, &|u| !in_pile(s, u, PileKind::Hand)),
        Op::Send(o) => enough(&o.pick, &|u| !in_pile(s, u, PileKind::Gy)),
        Op::Discard(o) => enough(&hand_pick(&o.pick), &|u| in_pile(s, u, PileKind::Hand)),
        Op::Destroy(o) => enough(&o.pick, &|u| destructible(s, u)),
        Op::Banish(o) => enough(&o.pick, &|u| !in_pile(s, u, PileKind::Banished)),
        Op::Tribute(o) => enough(&tribute_pick(&o.pick), &any),
        Op::Return(o) => enough(&o.pick, &any),
        Op::Reveal(o) => enough(&o.pick, &any),
        Op::Draw(o) => scope.seats(o.rel).iter().all(|w| count(s.seat(*w).expect("a seat").deck.len()) >= o.n.max(1)),
        Op::SpecialSummon(o) => {
            enough(&o.pick, &|u| summonable(t, seat, u))
                && filters::candidates(&o.pick, &scope)
                    .into_iter()
                    .any(|u| summonable(t, seat, u) && !fx_rules::summon_zones(t, seat, u, &[]).is_empty())
        }
        Op::FusionSummon(o) => !fusions(t, act, o, true).is_empty(),
        Op::RitualSummon(o) => !rituals(t, act, o, true).is_empty(),
        Op::SynchroSummon(o) => !procedures(t, act, &o.f, ProcKind::Synchro).is_empty(),
        Op::XyzSummon(o) => !procedures(t, act, &o.f, ProcKind::Xyz).is_empty(),
        Op::LinkSummon(o) => !procedures(t, act, &o.f, ProcKind::Link).is_empty(),
        Op::Attach(o) => enough(&o.pick, &any) && host(t, &scope, &o.to).is_some(),
        Op::Detach(o) => match host(t, &scope, &o.from) {
            Some(h) => count(t.inst(h).map_or(0, |c| c.under.len())) >= o.n.max(1),
            None => bound_get(&act.bound, &o.from).is_none() && o.from != Pick::SELF,
        },
        Op::Token(o) => {
            scope.seats(o.rel).iter().any(|w| !fx_rules::free(s, *w, ZoneKind::Monster).is_empty())
                && !tokens_banned(t, seat)
        }
        Op::Negate(o) => negatable(t, act, o).is_some(),
        Op::ChangeLevel(o) => enough(&o.pick, &|u| t.level(u).is_some()),
        Op::NegateEffects(o) => enough(&o.pick, &|u| face_up_on_field(s, u)),
        Op::PayLp(o) => filters::value(&o.n, &scope).is_some_and(|v| s.seat(seat).expect("a seat").lp >= v),
        Op::Counter(o) => enough(&o.pick, &|u| matches!(s.place_of(u), Some(Place::Zone(_)))),
        Op::Choose(o) => o.options.iter().any(|opt| opt.first().is_none_or(|f| able_op(t, act, &f.op))),
        // Any card that exists may be named, on the table or not: a name declaration can always be made.
        Op::Declare(o) => o.kind == DeclareKind::Name || !declarable(t, act, o).is_empty(),
        Op::Shuffle(_) | Op::Lp(_) | Op::NormalSummonAgain(_) | Op::If(_) | Op::Restrict(_) => true,
        Op::Unknown(_) => false,
    }
}

// ---- shared look-ups ------------------------------------------------------------------------------------------

/// A face-up card in a zone.
fn face_up_on_field(s: &DuelState, uid: i32) -> bool {
    matches!(s.place_of(uid), Some(Place::Zone(_))) && s.card(uid).is_some_and(|c| c.face_up())
}

fn in_pile(s: &DuelState, uid: i32, kind: PileKind) -> bool {
    matches!(s.place_of(uid), Some(Place::Pile(p)) if p.kind == kind)
}

/// `destructible(s, uid)`: on the field, or in a hand, a Main Deck or an Extra Deck; never in the GY or banished.
pub(crate) fn destructible(s: &DuelState, uid: i32) -> bool {
    match s.place_of(uid) {
        Some(Place::Zone(_)) => true,
        Some(Place::Pile(p)) => matches!(p.kind, PileKind::Hand | PileKind::Deck | PileKind::Extra),
        _ => false,
    }
}

/// `graveFor(t, uid, owner)`: where `uid` goes when it would be sent to the GY: a Pendulum Monster leaving the field
/// face-up to its owner's Extra Deck; anything else to the GY.
pub(crate) fn grave_for(t: &FxTable, uid: i32, owner: i32) -> (Place, Option<CardPosition>) {
    let c = t.card(uid);
    let on_field = matches!(t.state.place_of(uid), Some(Place::Zone(_)));
    if on_field && c.is_some_and(|c| c.monster() && c.pendulum()) && t.inst(uid).is_none_or(|i| !i.token) {
        (Place::pile(owner, PileKind::Extra, None), Some(CardPosition::FaceUpAtk))
    } else {
        (Place::pile(owner, PileKind::Gy, None), None)
    }
}

/// `handPick(p)`: a discard is from the hand, your own unless it says.
pub(crate) fn hand_pick(p: &Pick) -> Pick {
    if p.from.is_empty() && p.ref_.is_none() {
        Pick { from: vec![Spot::new(Rel::You, Area::Hand)], ..p.clone() }
    } else {
        p.clone()
    }
}

/// `tributePick(p)`: a Tribute is of monsters you control unless it says.
pub(crate) fn tribute_pick(p: &Pick) -> Pick {
    if p.from.is_empty() && p.ref_.is_none() {
        Pick { from: vec![Spot::new(Rel::You, Area::Monsters)], ..p.clone() }
    } else {
        p.clone()
    }
}

/// `summonable(t, seat, uid)`: whether `seat` may Special Summon `uid` by an effect now, zones apart.
pub(crate) fn summonable(t: &FxTable, seat: i32, uid: i32) -> bool {
    t.card(uid).is_some_and(|c| c.monster())
        && t.inst(uid).is_none_or(|i| !i.token)
        && !fx_rules::special_barred(t, seat, uid, ProcKind::Special)
}

/// `host(t, scope, ref)`: the first card bound to `ref` that is on the field in a Monster Zone.
pub(crate) fn host(t: &FxTable, scope: &FxScope, r: &str) -> Option<i32> {
    scope.ref_(r).into_iter().find(
        |u| matches!(t.state.place_of(*u), Some(Place::Zone(z)) if matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz)),
    )
}

/// `tokensBanned(t, seat)`: a restriction with no exception bars `seat` from Special Summoning.
pub(crate) fn tokens_banned(t: &FxTable, seat: i32) -> bool {
    fx_rules::in_force(t)
        .iter()
        .any(|r| r.seat == seat && r.restriction.ban == Ban::SpecialSummon && r.restriction.except.is_none())
}

/// `negatable(t, act, op)`: the Chain Link `op` would negate, or none.
pub(crate) fn negatable(t: &FxTable, act: &FxAct, op: &op::Negate) -> Option<i32> {
    let chain = &t.state.chain;
    let size = count(chain.len());
    let mine = act.link.unwrap_or(size + 1);
    let n = match op.link {
        LinkRef::Answered => mine - 1,
        LinkRef::Newest => {
            if size >= mine {
                mine - 1
            } else {
                size
            }
        }
    };
    if !(1..=size).contains(&n) {
        return None;
    }
    let l = &chain[usize::try_from(n - 1).expect("a link")];
    if op.what == NegWhat::Activation && l.negated {
        return None;
    }
    if op.what == NegWhat::Effect && (l.negated || t.fx.links.iter().any(|x| x.link == n && x.effect_negated)) {
        return None;
    }
    Some(n)
}

/// `fusions(t, act, op, any)`: the Fusion Monsters `op` could summon now, with their material sets.
pub(crate) fn fusions(t: &FxTable, act: &FxAct, op: &op::FusionSummon, any: bool) -> Vec<(i32, Vec<Vec<i32>>)> {
    let seat = act.seat;
    let scope = act.scope(t);
    let pool = filters::cards(&op.materials_from, &scope);
    let mut out = Vec::new();
    for u in filters::area(Area::Extra, seat, &t.state) {
        let Some(c) = t.card(u) else { continue };
        if !c.frames.contains(&CardFrame::Fusion) || !filters::matches(&op.fusion, u, &scope) {
            continue;
        }
        if fx_rules::special_barred(t, seat, u, ProcKind::Fusion) {
            continue;
        }
        let Some(proc) = t.script(u).and_then(|s| s.summon.as_ref()).and_then(|r| {
            r.procs.iter().find_map(|p| match p {
                Proc::Fusion(f) => Some(f.clone()),
                _ => None,
            })
        }) else {
            continue;
        };
        let zoned = |set: &[i32]| !fx_rules::summon_zones(t, seat, u, set).is_empty();
        let sets: Vec<Vec<i32>> =
            fx_procs::fusion_sets(t, seat, u, &proc, &pool, if any { Some(&zoned) } else { None })
                .into_iter()
                .filter(|s| zoned(s))
                .collect();
        if !sets.is_empty() {
            out.push((u, sets));
        }
    }
    out
}

/// `rituals(t, act, op, any)`: the Ritual Monsters `op` could summon now, with their Tribute sets.
pub(crate) fn rituals(t: &FxTable, act: &FxAct, op: &op::RitualSummon, any: bool) -> Vec<(i32, Vec<Vec<i32>>)> {
    let seat = act.seat;
    let scope = act.scope(t);
    let pool = filters::cards(&op.tributes_from, &scope);
    let mut out = Vec::new();
    for u in filters::cards(&op.from, &scope) {
        let Some(c) = t.card(u) else { continue };
        if !c.monster() || !c.frames.contains(&CardFrame::Ritual) || !filters::matches(&op.ritual, u, &scope) {
            continue;
        }
        if fx_rules::special_barred(t, seat, u, ProcKind::Ritual) {
            continue;
        }
        let zoned = |set: &[i32]| !fx_rules::summon_zones(t, seat, u, set).is_empty();
        let sets: Vec<Vec<i32>> =
            fx_procs::ritual_sets(t, seat, u, &pool, op.levels, if any { Some(&zoned) } else { None })
                .into_iter()
                .filter(|s| zoned(s))
                .collect();
        if !sets.is_empty() {
            out.push((u, sets));
        }
    }
    out
}

/// `procedures(t, act, f, kind)`: the Extra Deck monsters `f` matches that could be summoned now by their own `kind`
/// procedure.
pub(crate) fn procedures(t: &FxTable, act: &FxAct, f: &Filter, kind: ProcKind) -> Vec<ProcOption> {
    let scope = act.scope(t);
    let mut out = Vec::new();
    for u in filters::area(Area::Extra, act.seat, &t.state) {
        if filters::matches(f, u, &scope) {
            out.extend(fx_procs::options(t, act.seat, u).into_iter().filter(|o| o.kind == kind));
        }
    }
    out
}

/// `nameable(t, act, op, code)`: whether the card `code` may be declared for `op`.
pub(crate) fn nameable(t: &FxTable, act: &FxAct, op: &op::Declare, code: i32) -> bool {
    let Some(c) = t.facts.get(code) else { return false };
    if c.frames.contains(&CardFrame::Token) {
        return false;
    }
    op.among.as_ref().is_none_or(|a| filters::printed(a, &c, t.book.script(code), &act.scope(t)))
}

/// `declarable(t, act, op)`: names to start a declaration from, or the fixed list.
#[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, the effect.
pub(crate) fn declarable(t: &FxTable, act: &FxAct, op: &op::Declare) -> Vec<Declared> {
    let d = |kind, value, word: String| Declared { kind, value, word };
    match op.kind {
        DeclareKind::Name => {
            let scope = act.scope(t);
            let s = &t.state;
            let mut named: Vec<(i32, String)> = Vec::new();
            for c in s.cards.values() {
                if c.token {
                    continue;
                }
                let seen = c.owner == act.seat || {
                    let p = s.place_of(c.uid);
                    c.face_up()
                        && (matches!(p, Some(Place::Zone(_)))
                            || matches!(p, Some(Place::Pile(x)) if matches!(x.kind, PileKind::Gy | PileKind::Banished)))
                };
                if !seen || op.among.as_ref().is_some_and(|a| !filters::matches(a, c.uid, &scope)) {
                    continue;
                }
                let (Some(code), Some(card)) = (t.code(c.uid), t.card(c.uid)) else { continue };
                if !named.iter().any(|(k, _)| *k == code) {
                    named.push((code, card.name.clone()));
                }
            }
            named.sort_by(|a, b| kotlin::compare(&a.1, &b.1).then(a.0.cmp(&b.0)));
            named.into_iter().map(|(code, name)| d(DeclareKind::Name, code, name)).collect()
        }
        DeclareKind::Type => TYPES.iter().map(|w| d(DeclareKind::Type, 0, (*w).to_string())).collect(),
        DeclareKind::Attribute => CardAttribute::ENTRIES
            .iter()
            .filter(|a| **a != CardAttribute::Unknown)
            .map(|a| d(DeclareKind::Attribute, 0, a.serial_name().to_string()))
            .collect(),
        DeclareKind::Level => (1..=12).map(|l| d(DeclareKind::Level, l, l.to_string())).collect(),
    }
}

/// `positions(pos, link)`: the positions a monster may be summoned in.
#[must_use]
pub fn positions(pos: Pos, link: bool) -> Vec<CardPosition> {
    if link {
        vec![CardPosition::FaceUpAtk]
    } else if pos == Pos::Either {
        vec![CardPosition::FaceUpAtk, CardPosition::FaceUpDef]
    } else {
        vec![fx_procs::position(pos, false)]
    }
}

/// `lockWords(r, source)`: a restriction as a lock's words.
#[must_use]
pub fn lock_words(r: &Restriction, source: &str) -> String {
    let what = match r.ban {
        Ban::SpecialSummon => "No Special Summons",
        Ban::SpecialSummonFromExtra => "No Special Summons from the Extra Deck",
        Ban::NormalSummon => "No Normal Summons or Sets",
        Ban::Activate => "No activations",
    };
    if r.except.is_some() { format!("{what}, except as {source} allows") } else { format!("{what} ({source})") }
}

fn mv(uid: i32, to: Place, pos: Option<CardPosition>, how: &'static str) -> DuelAction {
    DuelAction::Move(action::Move { uid, to, pos, how: Some(Word::Known(how)), over: false })
}

fn set_of(v: &[i32]) -> Vec<i32> {
    let mut s = v.to_vec();
    s.sort_unstable();
    s.dedup();
    s
}

/// One run of steps: the act, its bindings as they grow, and the batch it is in.
struct Ctx<'s, 'c> {
    sc: &'s mut FxScribe<'c>,
    act: FxAct,
    bound: Bound,
    declared: Declarations,
    batch: i32,
    seat: i32,
    source: FxSource,
    /// Whether the act's effect is one of the book's.
    written: bool,
    offset: i32,
    total: i32,
    at: i32,
    depth: i32,
}

type Keep<'k> = &'k dyn Fn(&FxTable, i32) -> bool;

impl<'s, 'c> Ctx<'s, 'c> {
    fn new(sc: &'s mut FxScribe<'c>, act: &FxAct) -> Self {
        let mut bound = act.bound.clone();
        bound_put(&mut bound, &Word::Known(Pick::SELF), vec![act.uid]);
        let effect = sc.t.book.effect(act.card, &act.effect);
        let offset = effect.map_or(0, |e| match act.part.as_str() {
            FxTag::ACTIVATE => count(e.cost.len()),
            FxTag::RESOLVE => count(e.cost.len() + e.targets.len()),
            _ => 0,
        });
        let total = effect.map_or(0, |e| count(e.cost.len() + e.targets.len() + e.does.len()));
        let source = FxSource {
            uid: act.uid,
            effect: act.effect.clone(),
            label: effect.map(|e| e.label.clone()).unwrap_or_default(),
        };
        let written = effect.is_some();
        Self {
            batch: sc.t.fx.batch.wrapping_add(1),
            sc,
            act: act.clone(),
            bound,
            declared: act.declared.clone(),
            seat: act.seat,
            source,
            written,
            offset,
            total,
            at: 0,
            depth: 0,
        }
    }

    fn t(&self) -> FxTable {
        self.sc.t.clone()
    }

    fn step_words(&self) -> Option<String> {
        if !self.written || self.total == 0 {
            None
        } else {
            Some(format!("{} of {}", (self.offset + self.at + 1).min(self.total), self.total))
        }
    }

    /// Whether some of `among` lie where only their owner may look: a Deck, or face-down in an Extra Deck.
    fn hidden(&self, among: &[i32]) -> bool {
        let t = &self.sc.t;
        among.iter().any(|u| match t.state.place_of(*u) {
            Some(Place::Pile(p)) => {
                p.kind == PileKind::Deck || (p.kind == PileKind::Extra && t.inst(*u).is_none_or(|c| !c.face_up()))
            }
            _ => false,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn cards(
        &mut self,
        verb: &str,
        among: &[i32],
        min: i32,
        max: i32,
        purpose: Purpose,
        to: Option<Landing>,
        who: Rel,
        looked: &[Spot],
    ) -> Result<Vec<i32>, FxStop> {
        let cost = self.act.part == FxTag::COST;
        let why = if cost && purpose != Purpose::Target { Purpose::Cost } else { purpose };
        let chooser = if who == Rel::Them { 1 - self.seat } else { self.seat };
        let kind = if purpose == Purpose::Target {
            StepKind::Target
        } else if cost {
            StepKind::Cost
        } else {
            StepKind::Does
        };
        let t = self.t();
        let words = self.sc.words();
        let d = Decision::Cards(Cards {
            why: if words { self.why(verb, who) } else { String::new() },
            among: among.to_vec(),
            min,
            max,
            purpose: why,
            to,
            from: if words { among.iter().map(|u| t.state.place_of(*u)).collect() } else { Vec::new() },
            effect: Some(self.source.clone()),
            step: if words { self.step_words() } else { None },
            hidden: words && self.hidden(among),
            looked: if words { looked.to_vec() } else { Vec::new() },
            by: if who == Rel::Them { Some(1 - self.seat) } else { None },
            refused: if words { self.refused_in(looked, among, chooser) } else { Vec::new() },
            step_kind: Some(kind),
        });
        let answer = self.sc.ask(&d)?;
        Ok(answer.into_iter().map(|i| among[usize::try_from(i).expect("a legal answer")]).collect())
    }

    /// The cards in `looked` that `among` leaves out, each with why: only cards `viewer` sees.
    fn refused_in(&self, looked: &[Spot], among: &[i32], viewer: i32) -> Vec<(i32, String)> {
        if looked.is_empty() {
            return Vec::new();
        }
        let t = self.t();
        let scope = self.scope(&t);
        filters::cards(looked, &scope)
            .into_iter()
            .filter(|u| !among.contains(u) && DuelSight::sees(&t.state, *u, Some(viewer)))
            .take(usize::try_from(Pick::MOST).expect("a few"))
            .map(|u| (u, if u == self.act.uid { THIS_CARD } else { NOT_OFFERED }.to_string()))
            .collect()
    }

    fn landing(&self, dest: Dest, positions: Vec<CardPosition>) -> Landing {
        Landing { dest, seat: self.seat, positions }
    }

    fn scope<'t>(&self, t: &'t FxTable) -> FxScope<'t> {
        FxScope {
            t,
            seat: self.seat,
            self_: Some(self.act.uid),
            bound: self.bound.clone(),
            declared: self.declared.clone(),
        }
    }

    fn emit(&mut self, a: DuelAction, memo: FxMemo) -> Result<(), FxStop> {
        let tag = FxTag { memo: Some(Arc::new(FxMemo { batch: Some(self.batch), ..memo })), ..self.act.tag() };
        self.sc.emit(a, tag)
    }

    fn name(&self, uid: i32) -> String {
        self.sc.t.card(uid).map_or_else(|| "a card".to_string(), |c| c.name.clone())
    }

    /// The words for a choice: what, and for which card's effect.
    fn why(&self, verb: &str, who: Rel) -> String {
        let label = self
            .sc
            .t
            .book
            .effect(self.act.card, &self.act.effect)
            .map(|e| e.label.clone())
            .filter(|l| !kotlin::is_blank(l));
        let whose = if who == Rel::Them { "Your opponent chooses: " } else { "" };
        format!(
            "{whose}{verb} \u{b7} {}{}",
            self.name(self.act.uid),
            label.map(|l| format!(" ({l})")).unwrap_or_default()
        )
    }

    // ---- steps and joins --------------------------------------------------------------------------------------

    fn steps(&mut self, list: &[Step]) -> Result<bool, FxStop> {
        let mut prev = true;
        let mut all = true;
        let mut run_end: Option<usize> = None;
        let mut run_failed = false;
        if self.depth >= MOST_DEPTH {
            return Err(FxStop::refuse(format!("This effect nests its steps deeper than {MOST_DEPTH}.")));
        }
        self.depth += 1;
        for (i, step) in list.iter().enumerate() {
            if self.depth == 1 {
                self.at = count(i);
            }
            if i > 0 && matches!(step.link, Join::Then | Join::Also) {
                self.batch = self.batch.wrapping_add(1);
            }
            if run_end.is_none_or(|e| i > e) {
                let end = and_run(list, i);
                run_end = Some(end);
                let t = self.t();
                let now = FxAct { bound: self.bound.clone(), declared: self.declared.clone(), ..self.act.clone() };
                run_failed = end > i && !able(&t, &now, &list[i..=end]);
            }
            let needs = matches!(step.link, Join::AndIfYouDo | Join::Then);
            let ok = if run_failed || (needs && !prev) { false } else { self.op(&step.op)? };
            if !ok && run_end.is_some_and(|e| i < e) {
                run_failed = true;
            }
            prev = ok;
            all = all && ok;
        }
        self.depth -= 1;
        Ok(all)
    }

    fn targets(&mut self, picks: &[Pick]) -> Result<(), FxStop> {
        let mut all: Vec<i32> = Vec::new();
        for (i, p) in picks.iter().enumerate() {
            let t = self.t();
            let c: Vec<i32> =
                filters::candidates(p, &self.scope(&t)).into_iter().filter(|u| !all.contains(u)).collect();
            let need = if p.up_to { 1 } else { p.n.clamp(1, Pick::MOST) };
            let size = count(c.len());
            if size < need {
                return Err(FxStop::refuse(format!("No legal target for {}.", self.name(self.act.uid))));
            }
            let max = if p.all { size } else { p.n.clamp(1, Pick::MOST).min(size) };
            let min = if p.all { size } else { need };
            self.at = count(i);
            let chosen = self.cards("Target", &c, min, max, Purpose::Target, None, p.who, &p.from)?;
            bound_put(&mut self.bound, &target_key(i).into(), chosen.clone());
            if let Some(b) = &p.bind {
                bound_put(&mut self.bound, b, chosen.clone());
            }
            all.extend(chosen);
        }
        bound_put(&mut self.bound, &Word::Known(Pick::TARGETS), all);
        Ok(())
    }

    // ---- picks ------------------------------------------------------------------------------------------------

    /// The cards `pick` takes, chosen when there is a choice; `keep` narrows its candidates for the op.
    fn choose(
        &mut self,
        pick: &Pick,
        verb: &str,
        purpose: Purpose,
        to: Option<Landing>,
        keep: Keep,
    ) -> Result<(Vec<i32>, bool), FxStop> {
        let t = self.t();
        let scope = self.scope(&t);
        let c: Vec<i32> = filters::candidates(pick, &scope).into_iter().filter(|u| keep(&t, *u)).collect();
        let size = count(c.len());
        let (chosen, whole) = if let Some(r) = &pick.ref_ {
            let whole = !c.is_empty() && size == count(scope.ref_(r).len());
            (c, whole)
        } else if pick.top {
            let whole = !c.is_empty() && size == pick.n;
            (c, whole)
        } else if pick.all {
            let whole = !c.is_empty();
            (c, whole)
        } else if c.is_empty() {
            (Vec::new(), false)
        } else {
            let need = pick.n.clamp(1, Pick::MOST);
            let max = need.min(size);
            let min = if pick.up_to { 1 } else { max };
            let chosen = self.cards(verb, &c, min, max, purpose, to, pick.who, &pick.from)?;
            let whole = count(chosen.len()) >= if pick.up_to { 1 } else { need };
            (chosen, whole)
        };
        if let Some(b) = &pick.bind {
            bound_put(&mut self.bound, b, chosen.clone());
        }
        Ok((chosen, whole))
    }

    // ---- the ops ----------------------------------------------------------------------------------------------

    fn op(&mut self, op: &Op) -> Result<bool, FxStop> {
        let none: Keep = &|_, _| true;
        match op {
            Op::Move(o) => self.move_op(o),
            Op::Add(o) => self.add(&o.pick),
            Op::Send(o) => {
                self.pile(&o.pick, "Send to the GY", Purpose::Send, PileKind::Gy, None, "send", None, &|t, u| {
                    !in_pile(&t.state, u, PileKind::Gy)
                })
            }
            Op::Discard(o) => self.pile(
                &hand_pick(&o.pick),
                "Discard",
                Purpose::Discard,
                PileKind::Gy,
                None,
                fx_fold::HOW_DISCARD,
                None,
                &|t, u| in_pile(&t.state, u, PileKind::Hand),
            ),
            Op::Destroy(o) => self.destroy(&o.pick),
            Op::Banish(o) => {
                let pos = if o.face_down { CardPosition::FaceDownDef } else { CardPosition::FaceUpAtk };
                self.pile(&o.pick, "Banish", Purpose::Banish, PileKind::Banished, Some(pos), "banish", None, &|t, u| {
                    !in_pile(&t.state, u, PileKind::Banished)
                })
            }
            Op::Tribute(o) => self.pile(
                &tribute_pick(&o.pick),
                "Tribute",
                Purpose::Tribute,
                PileKind::Gy,
                None,
                fx_summons::HOW_TRIBUTE,
                None,
                none,
            ),
            Op::Return(o) => self.back(&o.pick, o.to),
            Op::Draw(o) => self.draw(o),
            Op::Shuffle(o) => self.shuffle(o),
            Op::Reveal(o) => self.reveal(&o.pick),
            Op::SpecialSummon(o) => self.special(o),
            Op::FusionSummon(o) => self.fusion(o),
            Op::RitualSummon(o) => self.ritual(o),
            Op::SynchroSummon(o) => self.procedure(&o.f, ProcKind::Synchro),
            Op::XyzSummon(o) => self.procedure(&o.f, ProcKind::Xyz),
            Op::LinkSummon(o) => self.procedure(&o.f, ProcKind::Link),
            Op::Attach(o) => self.attach(o),
            Op::Detach(o) => self.detach(o),
            Op::Token(o) => self.token(o),
            Op::Negate(o) => self.negate(o),
            Op::ChangeLevel(o) => self.level(o),
            Op::NegateEffects(o) => self.negate_effects(o),
            Op::Lp(o) => {
                let t = self.t();
                let Some(v) = filters::value(&o.delta, &self.scope(&t)) else { return Ok(false) };
                for who in self.scope(&t).seats(o.rel) {
                    self.emit(DuelAction::Lp(action::Lp { seat: who, delta: v, set: None }), FxMemo::default())?;
                }
                Ok(true)
            }
            Op::PayLp(o) => {
                let t = self.t();
                let v = filters::value(&o.n, &self.scope(&t));
                let lp = t.state.seat(self.seat).expect("a seat").lp;
                match v {
                    Some(v) if v >= 0 && lp >= v => {
                        if v > 0 {
                            self.emit(
                                DuelAction::Lp(action::Lp { seat: self.seat, delta: v.wrapping_neg(), set: None }),
                                FxMemo::default(),
                            )?;
                        }
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
            Op::Counter(o) => self.counter(o),
            Op::NormalSummonAgain(o) => {
                let words = format!("{}: you may Normal Summon 1 more monster this turn.", self.name(self.act.uid));
                self.emit(note(&words, self.seat), FxMemo { grant: Some(o.filter.clone()), ..FxMemo::default() })?;
                Ok(true)
            }
            Op::Choose(o) => self.choose_op(o),
            Op::If(o) => {
                let t = self.t();
                if filters::holds(&o.cond, &self.scope(&t)) { self.steps(&o.then) } else { self.steps(&o.otherwise) }
            }
            Op::Restrict(o) => {
                self.restrict(&o.restriction)?;
                Ok(true)
            }
            Op::Declare(o) => self.declare(o),
            Op::Unknown(_) => Err(FxStop::refuse("This effect holds a step written in a newer build's words.")),
        }
    }

    fn move_op(&mut self, o: &op::Move) -> Result<bool, FxStop> {
        match o.to {
            Dest::MonsterZone | Dest::SpellZone | Dest::FieldZone => {
                let landing = self.landing(o.to, Vec::new());
                let (chosen, whole) = self.choose(&o.pick, "Move", Purpose::Other, Some(landing), &|_, _| true)?;
                let mut moved = 0;
                for u in &chosen {
                    let kind = match o.to {
                        Dest::MonsterZone => ZoneKind::Monster,
                        Dest::SpellZone => ZoneKind::Spell,
                        _ => ZoneKind::Field,
                    };
                    let zones = fx_rules::free(&self.sc.t.state, self.seat, kind);
                    if zones.is_empty() {
                        continue;
                    }
                    let pos = if !o.face_down {
                        CardPosition::FaceUpAtk
                    } else if o.to == Dest::MonsterZone {
                        CardPosition::FaceDownDef
                    } else {
                        CardPosition::FaceDownAtk
                    };
                    let Some(z) = self.zone(*u, &zones, vec![pos])? else { continue };
                    self.emit(mv(*u, Place::Zone(z), Some(pos), "place"), FxMemo::default())?;
                    moved += 1;
                }
                Ok(whole && moved == chosen.len())
            }
            Dest::Gy => {
                self.pile(&o.pick, "Send to the GY", Purpose::Send, PileKind::Gy, None, "send", None, &|t, u| {
                    !in_pile(&t.state, u, PileKind::Gy)
                })
            }
            Dest::Banished => {
                let pos = if o.face_down { CardPosition::FaceDownDef } else { CardPosition::FaceUpAtk };
                self.pile(&o.pick, "Banish", Purpose::Banish, PileKind::Banished, Some(pos), "banish", None, &|_, _| {
                    true
                })
            }
            other => self.back(&o.pick, other),
        }
    }

    /// Each card `pick` takes to its owner's `kind` pile, `how` the word.
    #[allow(clippy::too_many_arguments)]
    fn pile(
        &mut self,
        pick: &Pick,
        verb: &str,
        purpose: Purpose,
        kind: PileKind,
        pos: Option<CardPosition>,
        how: &'static str,
        at: Option<i32>,
        keep: Keep,
    ) -> Result<bool, FxStop> {
        let dest = match kind {
            PileKind::Hand => Dest::Hand,
            PileKind::Gy => Dest::Gy,
            PileKind::Banished => Dest::Banished,
            PileKind::Extra => Dest::Extra,
            PileKind::Deck if at == Some(Place::BOTTOM) => Dest::DeckBottom,
            PileKind::Deck => Dest::DeckTop,
        };
        let landing = self.landing(dest, Vec::new());
        let (chosen, whole) = self.choose(pick, verb, purpose, Some(landing), keep)?;
        if chosen.is_empty() {
            return Ok(false);
        }
        for u in chosen {
            if kind == PileKind::Gy {
                let t = self.t();
                let (to, p) = grave_for(&t, u, self.owner(u));
                self.emit(mv(u, to, p, how), FxMemo::default())?;
            } else {
                let to = self.redirect(u, Pile { seat: self.owner(u), kind, at });
                let p = self.pos(u, kind, pos);
                self.emit(mv(u, Place::Pile(to), p, how), FxMemo::default())?;
            }
        }
        Ok(whole)
    }

    fn owner(&self, u: i32) -> i32 {
        self.sc.t.inst(u).map_or(self.seat, |c| c.owner)
    }

    /// An Extra Deck monster sent to the hand or the Deck goes back to the Extra Deck.
    fn redirect(&self, u: i32, to: Pile) -> Pile {
        let t = &self.sc.t;
        let extra = t.inst(u).is_some_and(|c| c.extra_deck) || t.card(u).is_some_and(|c| c.extra_deck());
        if extra && matches!(to.kind, PileKind::Hand | PileKind::Deck) {
            Pile { seat: to.seat, kind: PileKind::Extra, at: None }
        } else {
            to
        }
    }

    /// The position a card lands in: a Main Deck card in the Extra Deck is face-up.
    fn pos(&self, u: i32, kind: PileKind, wanted: Option<CardPosition>) -> Option<CardPosition> {
        if kind == PileKind::Extra && self.sc.t.inst(u).is_none_or(|c| !c.extra_deck) {
            return Some(CardPosition::FaceUpAtk);
        }
        wanted
    }

    fn add(&mut self, pick: &Pick) -> Result<bool, FxStop> {
        let landing = self.landing(Dest::Hand, Vec::new());
        let (chosen, whole) = self.choose(pick, "Add to your hand", Purpose::Add, Some(landing), &|t, u| {
            !in_pile(&t.state, u, PileKind::Hand)
        })?;
        if chosen.is_empty() {
            return Ok(false);
        }
        let searched: Vec<i32> =
            chosen.iter().copied().filter(|u| in_pile(&self.sc.t.state, *u, PileKind::Deck)).collect();
        for u in &chosen {
            let how = if searched.contains(u) { "search" } else { "add" };
            let to = self.redirect(*u, Pile { seat: self.owner(*u), kind: PileKind::Hand, at: None });
            let p = self.pos(*u, to.kind, None);
            self.emit(mv(*u, Place::Pile(to), p, how), FxMemo::default())?;
        }
        if !searched.is_empty() {
            // A card added from the Deck is shown, and a Deck looked through is shuffled.
            self.emit(
                DuelAction::Reveal(action::Reveal { seat: self.seat, uids: searched.clone(), to: None }),
                FxMemo::default(),
            )?;
            if !pick.top {
                let mut owners: Vec<i32> = Vec::new();
                for u in &searched {
                    let o = self.owner(*u);
                    if !owners.contains(&o) {
                        owners.push(o);
                    }
                }
                for o in owners {
                    self.emit(
                        DuelAction::Shuffle(action::Shuffle { seat: o, pile: PileKind::Deck, salt: 0 }),
                        FxMemo::default(),
                    )?;
                }
            }
        }
        Ok(whole)
    }

    fn destroy(&mut self, pick: &Pick) -> Result<bool, FxStop> {
        let landing = self.landing(Dest::Gy, Vec::new());
        let (chosen, whole) =
            self.choose(pick, "Destroy", Purpose::Destroy, Some(landing), &|t, u| destructible(&t.state, u))?;
        if chosen.is_empty() {
            return Ok(false);
        }
        for u in chosen {
            let t = self.t();
            let (to, p) = grave_for(&t, u, self.owner(u));
            self.emit(mv(u, to, p, fx_fold::HOW_DESTROY), FxMemo::default())?;
        }
        Ok(whole)
    }

    fn back(&mut self, pick: &Pick, to: Dest) -> Result<bool, FxStop> {
        let none: Keep = &|_, _| true;
        match to {
            Dest::Hand => {
                self.pile(pick, "Return to the hand", Purpose::Return, PileKind::Hand, None, "return", None, &|t, u| {
                    !in_pile(&t.state, u, PileKind::Hand)
                })
            }
            Dest::DeckTop => self.pile(
                pick,
                "Return to the Deck",
                Purpose::Return,
                PileKind::Deck,
                None,
                "return",
                Some(Place::TOP),
                none,
            ),
            Dest::DeckBottom => self.pile(
                pick,
                "Return to the Deck",
                Purpose::Return,
                PileKind::Deck,
                None,
                "return",
                Some(Place::BOTTOM),
                none,
            ),
            Dest::DeckShuffled => {
                let landing = self.landing(Dest::DeckShuffled, Vec::new());
                let (chosen, whole) =
                    self.choose(pick, "Shuffle into the Deck", Purpose::Return, Some(landing), none)?;
                if chosen.is_empty() {
                    return Ok(false);
                }
                for u in &chosen {
                    let to =
                        self.redirect(*u, Pile { seat: self.owner(*u), kind: PileKind::Deck, at: Some(Place::TOP) });
                    self.emit(mv(*u, Place::Pile(to), None, "shuffle"), FxMemo::default())?;
                }
                let mut owners: Vec<i32> = Vec::new();
                for u in chosen.iter().filter(|u| in_pile(&self.sc.t.state, **u, PileKind::Deck)) {
                    let o = self.owner(*u);
                    if !owners.contains(&o) {
                        owners.push(o);
                    }
                }
                for o in owners {
                    self.emit(
                        DuelAction::Shuffle(action::Shuffle { seat: o, pile: PileKind::Deck, salt: 0 }),
                        FxMemo::default(),
                    )?;
                }
                Ok(whole)
            }
            Dest::Extra => self.pile(
                pick,
                "Return to the Extra Deck",
                Purpose::Return,
                PileKind::Extra,
                None,
                "return",
                None,
                &|t, u| t.card(u).is_some_and(|c| c.extra_deck() || c.pendulum()),
            ),
            Dest::Gy => self.pile(pick, "Send to the GY", Purpose::Send, PileKind::Gy, None, "send", None, none),
            Dest::Banished => self.pile(
                pick,
                "Banish",
                Purpose::Banish,
                PileKind::Banished,
                Some(CardPosition::FaceUpAtk),
                "banish",
                None,
                none,
            ),
            Dest::MonsterZone | Dest::SpellZone | Dest::FieldZone => {
                self.move_op(&op::Move { pick: pick.clone(), to, face_down: false })
            }
        }
    }

    fn draw(&mut self, o: &op::Draw) -> Result<bool, FxStop> {
        let mut whole = true;
        let t = self.t();
        for who in self.scope(&t).seats(o.rel) {
            let left = count(self.sc.t.state.seat(who).expect("a seat").deck.len());
            let n = o.n.max(1).min(left);
            if n < o.n.max(1) {
                whole = false;
            }
            if n > 0 {
                self.emit(DuelAction::Draw(action::Draw { seat: who, n }), FxMemo::default())?;
            }
        }
        Ok(whole)
    }

    fn shuffle(&mut self, o: &op::Shuffle) -> Result<bool, FxStop> {
        let kind = match o.pile {
            Area::Deck => PileKind::Deck,
            Area::Hand => PileKind::Hand,
            Area::Extra => PileKind::Extra,
            _ => return Ok(false),
        };
        let t = self.t();
        for who in self.scope(&t).seats(o.rel) {
            self.emit(DuelAction::Shuffle(action::Shuffle { seat: who, pile: kind, salt: 0 }), FxMemo::default())?;
        }
        Ok(true)
    }

    fn reveal(&mut self, pick: &Pick) -> Result<bool, FxStop> {
        let (chosen, whole) = self.choose(pick, "Reveal", Purpose::Reveal, None, &|_, _| true)?;
        if chosen.is_empty() {
            return Ok(false);
        }
        self.emit(
            DuelAction::Reveal(action::Reveal { seat: self.seat, uids: chosen, to: Some(1 - self.seat) }),
            FxMemo::default(),
        )?;
        Ok(whole)
    }

    /// The position `card` takes, among `allowed`: asked when there is more than one.
    fn position(&mut self, card: i32, allowed: &[CardPosition]) -> Result<CardPosition, FxStop> {
        let d = Decision::Position { card, among: allowed.to_vec(), effect: Some(self.source.clone()) };
        let a = self.sc.ask(&d)?;
        Ok(allowed[usize::try_from(a[0]).expect("a legal answer")])
    }

    /// Which of `zones` `card` goes to: asked when there is more than one.
    fn zone(&mut self, card: i32, zones: &[Zone], positions: Vec<CardPosition>) -> Result<Option<Zone>, FxStop> {
        if zones.is_empty() {
            return Ok(None);
        }
        let closed = if self.sc.words() { fx_rules::closed_zones(&self.sc.t, self.seat, zones) } else { Vec::new() };
        let d = Decision::Zone {
            among: zones.to_vec(),
            card: Some(card),
            positions,
            effect: Some(self.source.clone()),
            closed,
        };
        let a = self.sc.ask(&d)?;
        Ok(Some(zones[usize::try_from(a[0]).expect("a legal answer")]))
    }

    fn special(&mut self, o: &op::SpecialSummon) -> Result<bool, FxStop> {
        let seat = self.seat;
        let landing = self.landing(Dest::MonsterZone, positions(o.pos, false));
        let (chosen, whole) =
            self.choose(&o.pick, "Special Summon", Purpose::Summon, Some(landing), &|t, u| summonable(t, seat, u))?;
        if chosen.is_empty() {
            return Ok(false);
        }
        let mut done = 0;
        // One card at a time, each its own zone and position.
        for u in &chosen {
            let t = self.t();
            if !summonable(&t, seat, *u) {
                continue;
            }
            let allowed = positions(o.pos, t.card(*u).is_some_and(|c| c.link.is_some()));
            let zones = fx_rules::summon_zones(&t, seat, *u, &[]);
            let Some(z) = self.zone(*u, &zones, allowed.clone())? else { continue };
            let p = self.position(*u, &allowed)?;
            self.emit(mv(*u, Place::Zone(z), Some(p), fx_procs::HOW_SUMMON), FxMemo::default())?;
            done += 1;
        }
        Ok(whole && done == chosen.len())
    }

    /// Which of `sets` `uid`'s materials are: the only one, or the chooser's.
    fn materials(&mut self, uid: i32, sets: &[Vec<i32>], verb: &str) -> Result<Vec<i32>, FxStop> {
        if sets.len() == 1 {
            return Ok(sets[0].clone());
        }
        let mut among: Vec<i32> = Vec::new();
        for u in sets.iter().flatten() {
            if !among.contains(u) {
                among.push(*u);
            }
        }
        let purpose = if verb == "Ritual Summon" { Purpose::Tribute } else { Purpose::Material };
        let to = if verb == "Xyz Summon" { None } else { Some(self.landing(Dest::Gy, Vec::new())) };
        let least = sets.iter().map(|s| count(s.len())).min().expect("a set");
        let most = sets.iter().map(|s| count(s.len())).max().expect("a set");
        let words = format!("{verb} for {}", self.name(uid));
        let chosen = set_of(&self.cards(&words, &among, least, most, purpose, to, Rel::You, &[])?);
        sets.iter()
            .find(|s| set_of(s) == chosen)
            .cloned()
            .ok_or_else(|| FxStop::refuse(format!("Those materials do not make a {verb} of {}.", self.name(uid))))
    }

    fn fusion(&mut self, o: &op::FusionSummon) -> Result<bool, FxStop> {
        let t = self.t();
        let options = fusions(&t, &self.act, o, false);
        if options.is_empty() {
            return Ok(false);
        }
        let landing = self.landing(Dest::MonsterZone, positions(Pos::Either, false));
        let uids: Vec<i32> = options.iter().map(|(u, _)| *u).collect();
        let uid = self.cards("Fusion Summon", &uids, 1, 1, Purpose::Summon, Some(landing), Rel::You, &[])?[0];
        let sets = options.iter().find(|(u, _)| *u == uid).map(|(_, s)| s.clone()).expect("a chosen option");
        let set = self.materials(uid, &sets, "Fusion Summon")?;
        for m in set {
            let t = self.t();
            let (to, p) = grave_for(&t, m, self.owner(m));
            self.emit(
                mv(m, to, p, fx_procs::HOW_MATERIAL),
                FxMemo { summon: Some(ProcKind::Fusion), ..FxMemo::default() },
            )?;
        }
        let t = self.t();
        let zones = fx_rules::summon_zones(&t, self.seat, uid, &[]);
        let Some(z) = self.zone(uid, &zones, positions(Pos::Either, false))? else {
            return Err(FxStop::refuse(format!("No zone is free for {}.", self.name(uid))));
        };
        let p = self.position(uid, &positions(Pos::Either, false))?;
        self.emit(mv(uid, Place::Zone(z), Some(p), "fusion"), FxMemo::default())?;
        Ok(true)
    }

    fn ritual(&mut self, o: &op::RitualSummon) -> Result<bool, FxStop> {
        let t = self.t();
        let options = rituals(&t, &self.act, o, false);
        if options.is_empty() {
            return Ok(false);
        }
        let landing = self.landing(Dest::MonsterZone, positions(Pos::Either, false));
        let uids: Vec<i32> = options.iter().map(|(u, _)| *u).collect();
        let uid = self.cards("Ritual Summon", &uids, 1, 1, Purpose::Summon, Some(landing), Rel::You, &[])?[0];
        let sets = options.iter().find(|(u, _)| *u == uid).map(|(_, s)| s.clone()).expect("a chosen option");
        let set = self.materials(uid, &sets, "Ritual Summon")?;
        for m in set {
            let t = self.t();
            let (to, p) = grave_for(&t, m, self.owner(m));
            self.emit(
                mv(m, to, p, fx_summons::HOW_TRIBUTE),
                FxMemo { summon: Some(ProcKind::Ritual), ..FxMemo::default() },
            )?;
        }
        let t = self.t();
        let zones = fx_rules::summon_zones(&t, self.seat, uid, &[]);
        let Some(z) = self.zone(uid, &zones, positions(Pos::Either, false))? else {
            return Err(FxStop::refuse(format!("No zone is free for {}.", self.name(uid))));
        };
        let p = self.position(uid, &positions(Pos::Either, false))?;
        self.emit(mv(uid, Place::Zone(z), Some(p), "ritual"), FxMemo::default())?;
        Ok(true)
    }

    fn procedure(&mut self, f: &Filter, kind: ProcKind) -> Result<bool, FxStop> {
        let t = self.t();
        let options = procedures(&t, &self.act, f, kind);
        if options.is_empty() {
            return Ok(false);
        }
        let mut uids: Vec<i32> = Vec::new();
        for o in &options {
            if !uids.contains(&o.uid) {
                uids.push(o.uid);
            }
        }
        let allowed = positions(Pos::Either, kind == ProcKind::Link);
        let verb = format!("{} Summon", fx_rules::proc_word(kind));
        let landing = self.landing(Dest::MonsterZone, allowed.clone());
        let uid = self.cards(&verb, &uids, 1, 1, Purpose::Summon, Some(landing), Rel::You, &[])?[0];
        let mine: Vec<&ProcOption> = options.iter().filter(|o| o.uid == uid).collect();
        let sets: Vec<Vec<i32>> = mine.iter().flat_map(|o| o.sets.clone()).collect();
        let set = self.materials(uid, &sets, &verb)?;
        let option = mine.iter().find(|o| o.sets.contains(&set)).expect("a set of the options");
        let zones = option.zones[option.sets.iter().position(|s| *s == set).expect("held")].clone();
        let Some(z) = self.zone(uid, &zones, allowed.clone())? else { return Ok(false) };
        let word = Word::from(crate::kotlin::lowercase(kind.serial_name()));
        let pos = self.position(uid, &allowed)?;
        let t = self.t();
        for a in fx_procs::actions(&t, kind, uid, &set, z, pos) {
            match a {
                DuelAction::Move(m) if m.uid == uid => {
                    self.emit(DuelAction::Move(action::Move { how: Some(word.clone()), ..m }), FxMemo::default())?;
                }
                other => self.emit(other, FxMemo { summon: Some(kind), ..FxMemo::default() })?,
            }
        }
        Ok(true)
    }

    fn attach(&mut self, o: &op::Attach) -> Result<bool, FxStop> {
        let t = self.t();
        let Some(h) = host(&t, &self.scope(&t), &o.to) else { return Ok(false) };
        let (chosen, whole) = self.choose(&o.pick, "Attach", Purpose::Attach, None, &|t, u| {
            u != h && t.inst(h).is_none_or(|c| !c.under.contains(&u))
        })?;
        if chosen.is_empty() {
            return Ok(false);
        }
        for u in chosen {
            self.emit(mv(u, Place::Under(Under { host: h, index: -1 }), None, "attach"), FxMemo::default())?;
        }
        Ok(whole)
    }

    fn detach(&mut self, o: &op::Detach) -> Result<bool, FxStop> {
        let t = self.t();
        let Some(h) = host(&t, &self.scope(&t), &o.from) else { return Ok(false) };
        let under = t.inst(h).map(|c| c.under.clone()).unwrap_or_default();
        let n = o.n.max(1);
        if count(under.len()) < n {
            return Ok(false);
        }
        let landing = self.landing(Dest::Gy, Vec::new());
        let chosen = self.cards("Detach", &under, n, n, Purpose::Send, Some(landing), Rel::You, &[])?;
        for m in chosen {
            let owner = self.owner(m);
            self.emit(mv(m, Place::pile(owner, PileKind::Gy, None), None, fx_fold::HOW_DETACH), FxMemo::default())?;
        }
        Ok(true)
    }

    #[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, the effect.
    fn token(&mut self, o: &op::Token) -> Result<bool, FxStop> {
        let t = self.t();
        if tokens_banned(&t, self.seat) {
            return Ok(false);
        }
        let to = self.scope(&t).seats(o.rel)[0];
        let n = o.n.clamp(1, 5);
        let mut made = 0;
        let allowed = positions(o.pos, false);
        for _ in 0..n {
            // A token is no card yet: its zone and position name the table's next uid, the one it will take.
            let next = self.sc.t.state.next_uid;
            let zones = fx_rules::free(&self.sc.t.state, to, ZoneKind::Monster);
            let Some(z) = self.zone(next, &zones, allowed.clone())? else { continue };
            let p = self.position(next, &allowed)?;
            let token = action::Token {
                seat: self.seat,
                to: z,
                pos: p,
                code: 0,
                name: o.name.clone(),
                atk: Some(o.atk),
                def: Some(o.def),
                uid: None,
            };
            let memo = FxMemo {
                token: Some(FxToken { level: o.level, attribute: o.attribute, race: o.race.clone() }),
                ..FxMemo::default()
            };
            self.emit(DuelAction::Token(token), memo)?;
            made += 1;
        }
        Ok(made == n)
    }

    #[allow(clippy::many_single_char_names)] // Kotlin's own short names: the table, its state, the card, the effect.
    fn negate(&mut self, o: &op::Negate) -> Result<bool, FxStop> {
        let t = self.t();
        let Some(n) = negatable(&t, &self.act, o) else { return Ok(false) };
        let card = t.state.chain[usize::try_from(n - 1).expect("a link")].uid;
        if o.what == NegWhat::Activation {
            // The locks its "the turn you activate this" conditions set come off with it: as if never activated.
            let locks: Vec<i32> =
                t.fx.restrictions.iter().filter(|r| r.link == Some(n)).filter_map(|r| r.lock).collect();
            for a in verbs::negate(&t.state, self.seat, n, &FactsCatalog(&t.facts)).actions {
                match a {
                    // A negated Pendulum card leaves its zone for the Extra Deck, face-up, as any would-be GY trip.
                    DuelAction::Move(m) if matches!(m.to, Place::Pile(p) if p.kind == PileKind::Gy) => {
                        let now = self.t();
                        let (to, p) = grave_for(&now, m.uid, self.owner(m.uid));
                        self.emit(DuelAction::Move(action::Move { to, pos: p.or(m.pos), ..m }), FxMemo::default())?;
                    }
                    other => self.emit(other, FxMemo::default())?,
                }
            }
            for id in locks {
                self.emit(DuelAction::Unlock(action::Unlock { id }), FxMemo::default())?;
            }
        } else {
            self.emit(
                DuelAction::Negate(action::Negate { seat: self.seat, link: n }),
                FxMemo { effect_only: true, ..FxMemo::default() },
            )?;
        }
        if let Some(b) = &o.bind {
            bound_put(&mut self.bound, b, card.into_iter().collect());
        }
        Ok(true)
    }

    fn level(&mut self, o: &op::ChangeLevel) -> Result<bool, FxStop> {
        let (chosen, whole) =
            self.choose(&o.pick, "Change the Level", Purpose::Other, None, &|t, u| t.level(u).is_some())?;
        if chosen.is_empty() {
            return Ok(false);
        }
        let t = self.t();
        let to = o.to.as_ref().and_then(|n| filters::value(n, &self.scope(&t)));
        let by = o.by.as_ref().and_then(|n| filters::value(n, &self.scope(&t)));
        if to.is_none() && by.is_none() {
            return Ok(false);
        }
        for u in chosen {
            let t = self.t();
            let Some(now) = t.level(u) else { continue };
            let next =
                (i64::from(to.unwrap_or(now)) + i64::from(by.unwrap_or(0))).clamp(1, i64::from(FxTable::MOST_LEVEL));
            let next = i32::try_from(next).expect("clamped");
            let who = if DuelSight::sees(&t.state, u, Some(1 - self.seat)) {
                self.name(u)
            } else {
                "A card the other player cannot see".to_string()
            };
            let words = format!("{who} is Level {next}{}", if o.until == UNTIL_DUEL { "." } else { " this turn." });
            let memo = FxMemo {
                level: Some(LevelChange { uid: u, life: t.fx.life(u), to, by, until: o.until.clone() }),
                ..FxMemo::default()
            };
            self.emit(note(&words, self.seat), memo)?;
        }
        Ok(whole)
    }

    fn negate_effects(&mut self, o: &op::NegateEffects) -> Result<bool, FxStop> {
        let (chosen, whole) =
            self.choose(&o.pick, "Negate its effects", Purpose::Other, None, &|t, u| face_up_on_field(&t.state, u))?;
        if chosen.is_empty() {
            return Ok(false);
        }
        for u in chosen {
            let words = format!(
                "{}'s effects are negated{}",
                self.name(u),
                if o.until == UNTIL_DUEL { "." } else { " this turn." }
            );
            let life = self.sc.t.fx.life(u);
            let memo = FxMemo { negated: Some(Negation { uid: u, life, until: o.until.clone() }), ..FxMemo::default() };
            self.emit(note(&words, self.seat), memo)?;
        }
        Ok(whole)
    }

    fn counter(&mut self, o: &op::Counter) -> Result<bool, FxStop> {
        let (chosen, whole) = self.choose(&o.pick, "Counters", Purpose::Other, None, &|t, u| {
            matches!(t.state.place_of(u), Some(Place::Zone(_)))
        })?;
        if chosen.is_empty() {
            return Ok(false);
        }
        let mut ok = whole;
        for u in chosen {
            let has = self
                .sc
                .t
                .inst(u)
                .and_then(|c| c.counters.0.iter().find(|(k, _)| *k == o.kind).map(|(_, v)| *v))
                .unwrap_or(0);
            if has.wrapping_add(o.delta) < 0 {
                ok = false;
            } else {
                self.emit(
                    DuelAction::Counter(action::Counter { uid: u, delta: o.delta, kind: o.kind.clone() }),
                    FxMemo::default(),
                )?;
            }
        }
        Ok(ok)
    }

    fn choose_op(&mut self, o: &op::Choose) -> Result<bool, FxStop> {
        let t = self.t();
        let now = FxAct { bound: self.bound.clone(), declared: self.declared.clone(), ..self.act.clone() };
        let open: Vec<usize> =
            (0..o.options.len()).filter(|i| o.options[*i].first().is_none_or(|f| able_op(&t, &now, &f.op))).collect();
        if open.is_empty() {
            return Ok(false);
        }
        let labels: Vec<String> = open
            .iter()
            .map(|i| {
                o.labels
                    .get(*i)
                    .filter(|l| !kotlin::is_blank(l))
                    .cloned()
                    .unwrap_or_else(|| format!("Option {}", i + 1))
            })
            .collect();
        let by = (o.who == Rel::Them).then_some(1 - self.seat);
        let d = Decision::Option { among: labels, effect: Some(self.source.clone()), by };
        let a = self.sc.ask(&d)?;
        let pick = open[usize::try_from(a[0]).expect("a legal answer")];
        self.steps(&o.options[pick])
    }

    fn restrict(&mut self, r: &Restriction) -> Result<(), FxStop> {
        for who in fx_rules::seats_of(r.seat, self.seat) {
            let words = lock_words(r, &self.name(self.act.uid));
            let lock = action::Lock { seat: who, text: words, until: r.until.clone(), id: None };
            self.emit(DuelAction::Lock(lock), FxMemo { restriction: Some(r.clone()), ..FxMemo::default() })?;
        }
        Ok(())
    }

    fn declare(&mut self, o: &op::Declare) -> Result<bool, FxStop> {
        let t = self.t();
        let among = declarable(&t, &self.act, o);
        let open = o.kind == DeclareKind::Name;
        if among.is_empty() && !open {
            return Ok(false);
        }
        let ask = Decision::Declare {
            kind: o.kind,
            among: among.iter().map(|d| d.word.clone()).collect(),
            effect: Some(self.source.clone()),
            open,
        };
        // A name: any card that exists may be declared, on the table or not.
        let act = self.act.clone();
        let named = if open { self.sc.named(&ask, |code| nameable(&t, &act, o, code))? } else { None };
        let d = if let Some(named) = named {
            let code = t.book.canonical(named);
            let word =
                t.facts.get(named).or_else(|| t.facts.get(code)).map_or_else(|| code.to_string(), |c| c.name.clone());
            Declared { kind: DeclareKind::Name, value: code, word }
        } else {
            if among.is_empty() {
                return Err(FxStop::Cancel);
            }
            let a = self.sc.ask(&ask)?;
            among[usize::try_from(a[0]).expect("a legal answer")].clone()
        };
        declared_put(&mut self.declared, &o.bind, d.clone());
        let words = format!("{}: declared {}.", self.name(self.act.uid), d.word);
        let memo = FxMemo { declared: crate::kotlinx::Map(vec![(o.bind.clone(), d)]), ..FxMemo::default() };
        self.emit(note(&words, self.seat), memo)?;
        Ok(true)
    }
}

fn note(text: &str, seat: i32) -> DuelAction {
    DuelAction::Note(action::Note { text: text.to_string(), seat: Some(seat) })
}
