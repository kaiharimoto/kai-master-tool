//! `core/duel/effects/FxProcs.kt`: the summoning procedures as pure functions, the legal material sets and zones and
//! the actions a choice of them makes.
//!
//! Kotlin lists material sets as lazy sequences that share one budget of sets looked at ([`MOST_TRIED`]), and a
//! Fusion's search walks them recursively. The port pulls its subsets one at a time from a generator that spends the
//! same budget as it is pulled ([`Subsets`]), so the same sets are looked at, in the same order, whichever search runs
//! out first.
//!
//! Parity lanes: `fx-rules`, `fx-moves`.

use std::cell::Cell;
use std::rc::Rc;

use crate::board::board_card::CardPosition;
use crate::duel::action::{self, DuelAction, Place, Under, Zone};
use crate::duel::state::{PileKind, ZoneKind};
use crate::duel::word::Word;

use super::card_script::{Area, CardFrame, Cause, Event, FxTag, LevelRule, Pos, Proc, ProcKind, Where, proc_};
use super::fx_filters::{self as filters, FxScope};
use super::fx_rules;
use super::fx_state::{FxEvent, FxTable};
use super::fx_steps;

/// `MOST`: the most material sets listed for one procedure.
pub const MOST: usize = 256;

/// `MOST_TRIED`: the most candidate sets one search looks at.
pub const MOST_TRIED: i32 = 20_000;

/// `HOW_SUMMON`.
pub const HOW_SUMMON: &str = "special";
/// `HOW_MATERIAL`.
pub const HOW_MATERIAL: &str = "material";

/// `ProcOption`: one way to summon `uid` now by a procedure.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct ProcOption {
    pub uid: i32,
    pub index: i32,
    pub proc: Proc,
    pub kind: ProcKind,
    pub sets: Vec<Vec<i32>>,
    pub zones: Vec<Vec<Zone>>,
}

/// `Budget`: how many more candidate sets a search may look at, shared by every generator of one search.
type Budget = Rc<Cell<i32>>;

fn budget() -> Budget {
    Rc::new(Cell::new(MOST_TRIED))
}

/// `subsets(pool, sizes, budget)`: every subset of `pool` of a size in `lo..=hi`, in table order, smallest first, no
/// more than the budget allows, pulled one at a time.
struct Subsets {
    pool: Vec<i32>,
    k: usize,
    last: usize,
    idx: Vec<usize>,
    started: bool,
    done: bool,
    budget: Budget,
}

fn subsets(pool: Vec<i32>, lo: i32, hi: i32, budget: Budget) -> Subsets {
    let n = pool.len();
    let first = usize::try_from(lo.max(0)).expect("not below 0");
    let last = if hi < 0 { None } else { Some(usize::try_from(hi).expect("not below 0").min(n)) };
    Subsets {
        pool,
        k: first,
        done: last.is_none_or(|l| first > l),
        last: last.unwrap_or(0),
        idx: Vec::new(),
        started: false,
        budget,
    }
}

impl Iterator for Subsets {
    type Item = Vec<i32>;

    fn next(&mut self) -> Option<Vec<i32>> {
        if self.done {
            return None;
        }
        if !self.started {
            if self.k > self.last {
                self.done = true;
                return None;
            }
            if self.k == 0 {
                self.k += 1;
                return Some(Vec::new());
            }
            self.idx = (0..self.k).collect();
            self.started = true;
        }
        // The budget is spent as a set is pulled, as Kotlin's sequence spends it as it yields.
        let left = self.budget.get();
        self.budget.set(left - 1);
        if left <= 0 {
            self.done = true;
            return None;
        }
        let out: Vec<i32> = self.idx.iter().map(|i| self.pool[*i]).collect();
        let (n, k) = (self.pool.len(), self.k);
        match (0..k).rev().find(|i| self.idx[*i] != n - k + *i) {
            None => {
                self.k += 1;
                self.started = false;
            }
            Some(i) => {
                self.idx[i] += 1;
                for j in i + 1..k {
                    self.idx[j] = self.idx[j - 1] + 1;
                }
            }
        }
        Some(out)
    }
}

/// `fieldMaterials(t, seat)`: the face-up monsters `seat` controls.
#[must_use]
pub fn field_materials(t: &FxTable, seat: i32) -> Vec<i32> {
    filters::area(Area::Monsters, seat, &t.state)
        .into_iter()
        .filter(|u| t.inst(*u).is_some_and(|c| c.face_up()))
        .collect()
}

fn in_extra(t: &FxTable, seat: i32, uid: i32) -> bool {
    matches!(t.state.place_of(uid), Some(Place::Pile(p)) if p.kind == PileKind::Extra && p.seat == seat)
}

/// `options(t, seat, uid)`: every procedure `seat` may use on `uid` where it is now.
#[must_use]
pub fn options(t: &FxTable, seat: i32, uid: i32) -> Vec<ProcOption> {
    let Some(script) = t.script(uid) else { return Vec::new() };
    let Some(c) = t.card(uid) else { return Vec::new() };
    let extra = in_extra(t, seat, uid);
    let procs = script.summon.as_ref().map(|r| r.procs.as_slice()).unwrap_or_default();
    // Nearly every card has one.
    let mut out = Vec::with_capacity(1);
    for (i, proc) in procs.iter().enumerate() {
        if t.book.unread_proc(script.card, i) {
            continue;
        }
        let index = i32::try_from(i).expect("a few procedures");
        let made = match proc {
            Proc::Link(l) if extra && c.link.is_some() => {
                build(t, seat, uid, index, proc, ProcKind::Link, link_sets(t, seat, uid, l))
            }
            Proc::Synchro(s) if extra && c.frames.contains(&CardFrame::Synchro) => {
                build(t, seat, uid, index, proc, ProcKind::Synchro, synchro_sets(t, seat, uid, s))
            }
            Proc::Xyz(x) if extra && c.rank.is_some() => {
                build(t, seat, uid, index, proc, ProcKind::Xyz, xyz_sets(t, seat, uid, x))
            }
            Proc::Inherent(p) => inherent(t, seat, uid, index, p),
            _ => None,
        };
        out.extend(made);
    }
    out
}

/// `open(t, seat, uid)`: the indexes of the procedures `seat` may use on `uid` now, each search stopping at the first
/// set that leaves the monster a zone.
#[must_use]
pub fn open(t: &FxTable, seat: i32, uid: i32) -> Vec<i32> {
    let Some(script) = t.script(uid) else { return Vec::new() };
    let Some(c) = t.card(uid) else { return Vec::new() };
    let extra = in_extra(t, seat, uid);
    let any = |kind: ProcKind, each: Search| -> bool {
        if fx_rules::special_barred(t, seat, uid, kind) {
            return false;
        }
        let (mut seen, mut found) = (0, false);
        each(&mut |set: &[i32]| {
            seen += 1;
            found = !fx_rules::summon_zones(t, seat, uid, set).is_empty();
            found || seen >= MOST
        });
        found
    };
    let procs = script.summon.as_ref().map(|r| r.procs.as_slice()).unwrap_or_default();
    let mut out = Vec::new();
    for (i, proc) in procs.iter().enumerate() {
        if t.book.unread_proc(script.card, i) {
            continue;
        }
        let index = i32::try_from(i).expect("a few procedures");
        let ok = match proc {
            Proc::Link(l) => extra && c.link.is_some() && any(ProcKind::Link, &|f| link_seq(t, seat, uid, l, f)),
            Proc::Synchro(s) => {
                extra
                    && c.frames.contains(&CardFrame::Synchro)
                    && any(ProcKind::Synchro, &|f| synchro_seq(t, seat, uid, s, f))
            }
            Proc::Xyz(x) => extra && c.rank.is_some() && any(ProcKind::Xyz, &|f| xyz_seq(t, seat, uid, x, f)),
            Proc::Inherent(p) => inherent(t, seat, uid, index, p).is_some(),
            _ => false,
        };
        if ok {
            out.push(index);
        }
    }
    out
}

fn build(
    t: &FxTable,
    seat: i32,
    uid: i32,
    index: i32,
    proc: &Proc,
    kind: ProcKind,
    sets: Vec<Vec<i32>>,
) -> Option<ProcOption> {
    if fx_rules::special_barred(t, seat, uid, kind) {
        return None;
    }
    let kept: Vec<(Vec<i32>, Vec<Zone>)> = sets
        .into_iter()
        .map(|s| {
            let z = fx_rules::summon_zones(t, seat, uid, &s);
            (s, z)
        })
        .filter(|(_, z)| !z.is_empty())
        .collect();
    if kept.is_empty() {
        return None;
    }
    let (sets, zones) = kept.into_iter().unzip();
    Some(ProcOption { uid, index, proc: proc.clone(), kind, sets, zones })
}

fn inherent(t: &FxTable, seat: i32, uid: i32, index: i32, proc: &proc_::Inherent) -> Option<ProcOption> {
    if !at(t.state.place_of(uid).as_ref(), proc.from, seat) {
        return None;
    }
    let scope = FxScope::new(t, seat, Some(uid));
    if proc.condition.as_ref().is_some_and(|c| !filters::holds(c, &scope)) {
        return None;
    }
    if fx_rules::opt_refusal(t, seat, uid, FxTag::PROC, proc.opt.as_ref()).is_some() {
        return None;
    }
    if fx_rules::special_barred(t, seat, uid, ProcKind::Inherent) {
        return None;
    }
    let zones = fx_rules::summon_zones(t, seat, uid, &[]);
    if zones.is_empty() {
        return None;
    }
    Some(ProcOption {
        uid,
        index,
        proc: Proc::Inherent(proc.clone()),
        kind: ProcKind::Inherent,
        sets: vec![Vec::new()],
        zones: vec![zones],
    })
}

/// `at(p, where, seat)`: whether the place `p` is `where`, on `seat`'s side.
#[must_use]
pub fn at(p: Option<&Place>, w: Where, seat: i32) -> bool {
    match p {
        Some(Place::Pile(p)) => {
            p.seat == seat
                && match w {
                    Where::Hand => p.kind == PileKind::Hand,
                    Where::Deck => p.kind == PileKind::Deck,
                    Where::Extra => p.kind == PileKind::Extra,
                    Where::Gy => p.kind == PileKind::Gy,
                    Where::Banished => p.kind == PileKind::Banished,
                    _ => false,
                }
        }
        Some(Place::Zone(z)) => {
            z.seat == seat
                && match w {
                    Where::MonsterZone => matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz),
                    Where::SpellZone => z.kind == ZoneKind::Spell,
                    Where::FieldZone => z.kind == ZoneKind::Field,
                    _ => false,
                }
        }
        _ => false,
    }
}

// ---- material sets ------------------------------------------------------------------------------------------------

/// Each set a search finds, handed to `each` as found until it says stop.
type Each<'a> = &'a mut dyn FnMut(&[i32]) -> bool;

/// A search of sets, run with what to do with each.
type Search<'a> = &'a dyn Fn(Each);

/// A Fusion's or a Ritual's search ended at the first set this holds.
pub type Stop<'a> = Option<&'a dyn Fn(&[i32]) -> bool>;

/// `linkSets(t, seat, uid, proc)`.
#[must_use]
pub fn link_sets(t: &FxTable, seat: i32, uid: i32, proc: &proc_::Link) -> Vec<Vec<i32>> {
    take_most(|f| link_seq(t, seat, uid, proc, f))
}

fn take_most(seq: impl FnOnce(Each)) -> Vec<Vec<i32>> {
    let mut out: Vec<Vec<i32>> = Vec::new();
    seq(&mut |set: &[i32]| {
        out.push(set.to_vec());
        out.len() >= MOST
    });
    out
}

fn link_seq(t: &FxTable, seat: i32, uid: i32, proc: &proc_::Link, each: Each) {
    let Some(rating) = t.card(uid).and_then(|c| c.link) else { return };
    let scope = FxScope::new(t, seat, Some(uid));
    let mats: Vec<i32> = field_materials(t, seat).into_iter().filter(|u| *u != uid).collect();
    let pool = filters::among(&proc.each, &mats, &scope);
    let min = proc.min.max(1);
    let max = proc.max.min(rating).max(min);
    for set in subsets(pool, min, max, budget()) {
        let also = proc.also.as_ref().is_none_or(|a| set.iter().any(|u| filters::matches(a, *u, &scope)));
        if also && reaches(&set.iter().map(|u| link_worth(t, *u)).collect::<Vec<_>>(), rating) && each(&set) {
            return;
        }
    }
}

/// What a Link material may count for: 1, or its rating as well when it is a Link Monster.
fn link_worth(t: &FxTable, uid: i32) -> Vec<i32> {
    let mut out = vec![1];
    if let Some(l) = t.card(uid).and_then(|c| c.link)
        && l != 1
    {
        out.push(l);
    }
    out
}

/// Whether choosing one of each of `worths` can sum to `target`.
fn reaches(worths: &[Vec<i32>], target: i32) -> bool {
    let mut sums: Vec<i32> = vec![0];
    for w in worths {
        let mut next: Vec<i32> = Vec::new();
        for s in &sums {
            for v in w {
                let x = s.wrapping_add(*v);
                if x <= target && !next.contains(&x) {
                    next.push(x);
                }
            }
        }
        sums = next;
    }
    sums.contains(&target)
}

/// `synchroSets(t, seat, uid, proc)`: Tuners first, then the rest, each set in table order.
#[must_use]
pub fn synchro_sets(t: &FxTable, seat: i32, uid: i32, proc: &proc_::Synchro) -> Vec<Vec<i32>> {
    take_most(|f| synchro_seq(t, seat, uid, proc, f))
}

fn synchro_seq(t: &FxTable, seat: i32, uid: i32, proc: &proc_::Synchro, each: Each) {
    let Some(level) = t.card(uid).and_then(|c| c.level) else { return };
    let scope = FxScope::new(t, seat, Some(uid));
    let pool: Vec<i32> = field_materials(t, seat).into_iter().filter(|u| *u != uid && t.level(*u).is_some()).collect();
    let tuners: Vec<i32> = pool
        .iter()
        .copied()
        .filter(|u| t.card(*u).is_some_and(|c| c.tuner()) && filters::matches(&proc.tuner.where_, *u, &scope))
        .collect();
    let mut seen: Vec<Vec<i32>> = Vec::new();
    for tu in subsets(tuners, proc.tuner.least(), proc.tuner.most(), budget()) {
        if tu.is_empty() {
            continue;
        }
        let left: Vec<i32> = pool.iter().copied().filter(|u| !tu.contains(u)).collect();
        let rest = filters::among(&proc.others.where_, &left, &scope);
        for others in subsets(rest, proc.others.least(), proc.others.most(), budget()) {
            if others.is_empty() && proc.others.least() > 0 {
                continue;
            }
            let both: Vec<i32> = tu.iter().chain(&others).copied().collect();
            let sum = both.iter().fold(0_i32, |s, u| s.wrapping_add(t.level(*u).unwrap_or(0)));
            if sum == level {
                let ordered: Vec<i32> = pool.iter().copied().filter(|u| both.contains(u)).collect();
                if !seen.contains(&ordered) {
                    seen.push(ordered.clone());
                    if each(&ordered) {
                        return;
                    }
                }
            }
        }
    }
}

/// `xyzSets(t, seat, uid, proc)`.
#[must_use]
pub fn xyz_sets(t: &FxTable, seat: i32, uid: i32, proc: &proc_::Xyz) -> Vec<Vec<i32>> {
    take_most(|f| xyz_seq(t, seat, uid, proc, f))
}

fn xyz_seq(t: &FxTable, seat: i32, uid: i32, proc: &proc_::Xyz, each: Each) {
    let Some(rank) = t.card(uid).and_then(|c| c.rank) else { return };
    let scope = FxScope::new(t, seat, Some(uid));
    let pool: Vec<i32> = filters::among(&proc.each, &field_materials(t, seat), &scope)
        .into_iter()
        .filter(|u| *u != uid && t.inst(*u).is_none_or(|c| !c.token) && t.level(*u) == Some(rank))
        .collect();
    let n = proc.n.max(1);
    for set in subsets(pool, n, proc.max.unwrap_or(n).max(n), budget()) {
        if each(&set) {
            return;
        }
    }
}

/// `fusionSets(t, seat, fusion, proc, from, stop)`: each material its own cards, none used twice, each set in
/// `from`'s order. With `stop`, the search ends at the first set it holds, which alone is returned.
#[must_use]
pub fn fusion_sets(
    t: &FxTable,
    seat: i32,
    fusion: i32,
    proc: &proc_::Fusion,
    from: &[i32],
    stop: Stop,
) -> Vec<Vec<i32>> {
    struct Search<'a, 'b> {
        t: &'a FxTable,
        scope: FxScope<'a>,
        pool: Vec<i32>,
        proc: &'b proc_::Fusion,
        out: Vec<Vec<i32>>,
        budget: Budget,
        found: Option<Vec<i32>>,
        stop: Stop<'b>,
    }
    impl Search<'_, '_> {
        fn assign(&mut self, i: usize, used: &[i32]) {
            if self.found.is_some() || self.out.len() >= MOST || self.budget.get() <= 0 {
                return;
            }
            if i == self.proc.materials.len() {
                let set: Vec<i32> = self.pool.iter().copied().filter(|u| used.contains(u)).collect();
                if !self.out.contains(&set) {
                    self.out.push(set.clone());
                    if self.stop.is_some_and(|s| s(&set)) {
                        self.found = Some(set);
                    }
                }
                return;
            }
            let m = &self.proc.materials[i];
            let left: Vec<i32> = self.pool.iter().copied().filter(|u| !used.contains(u)).collect();
            let fit = filters::among(&m.where_, &left, &self.scope);
            let size = i32::try_from(fit.len()).expect("a few");
            for pick in subsets(fit, m.least(), m.most().min(size), self.budget.clone()) {
                if self.found.is_some() || self.out.len() >= MOST {
                    return;
                }
                if !pick.is_empty() || m.least() == 0 {
                    let more: Vec<i32> = used.iter().chain(&pick).copied().collect();
                    self.assign(i + 1, &more);
                }
            }
        }
    }
    let pool: Vec<i32> =
        from.iter().copied().filter(|u| *u != fusion && t.card(*u).is_some_and(|c| c.monster())).collect();
    let mut search = Search {
        t,
        scope: FxScope::new(t, seat, Some(fusion)),
        pool,
        proc,
        out: Vec::new(),
        budget: budget(),
        found: None,
        stop,
    };
    let _ = search.t;
    search.assign(0, &[]);
    match search.found {
        Some(first) => vec![first],
        None => search.out,
    }
}

/// `ritualSets(t, seat, ritual, from, rule, stop)`: monsters with a Level whose Levels equal the Ritual Monster's own,
/// or reach it with none to spare.
#[must_use]
pub fn ritual_sets(t: &FxTable, seat: i32, ritual: i32, from: &[i32], rule: LevelRule, stop: Stop) -> Vec<Vec<i32>> {
    let _ = seat;
    let Some(level) = t.card(ritual).and_then(|c| c.level) else { return Vec::new() };
    let pool: Vec<i32> = from
        .iter()
        .copied()
        .filter(|u| *u != ritual && t.card(*u).is_some_and(|c| c.monster()) && t.level(*u).is_some())
        .collect();
    let most = i32::try_from(pool.len().min(12)).expect("a few");
    let mut out: Vec<Vec<i32>> = Vec::new();
    for set in subsets(pool, 1, most, budget()) {
        let levels: Vec<i32> = set.iter().map(|u| t.level(*u).unwrap_or(0)).collect();
        let sum = levels.iter().fold(0_i32, |s, l| s.wrapping_add(*l));
        let ok = match rule {
            LevelRule::Equal => sum == level,
            LevelRule::AtLeast => sum >= level && levels.iter().all(|l| sum.wrapping_sub(*l) < level),
        };
        if ok {
            out.push(set.clone());
            if stop.is_some_and(|s| s(&set)) {
                return vec![set];
            }
        }
        if out.len() >= MOST {
            break;
        }
    }
    out
}

// ---- the actions --------------------------------------------------------------------------------------------------

/// `position(pos, defense)`.
#[must_use]
pub fn position(pos: Pos, defense: bool) -> CardPosition {
    match pos {
        Pos::Attack => CardPosition::FaceUpAtk,
        Pos::Defense => CardPosition::FaceUpDef,
        Pos::Set => CardPosition::FaceDownDef,
        Pos::Either => {
            if defense {
                CardPosition::FaceUpDef
            } else {
                CardPosition::FaceUpAtk
            }
        }
    }
}

fn mv(uid: i32, to: Place, pos: Option<CardPosition>, how: &'static str) -> action::Move {
    action::Move { uid, to, pos, how: Some(Word::Known(how)), over: false }
}

/// `actions(t, kind, uid, materials, zone, pos)`: the ordinary actions of a procedure.
#[must_use]
pub fn actions(
    t: &FxTable,
    kind: ProcKind,
    uid: i32,
    materials: &[i32],
    zone: Zone,
    pos: CardPosition,
) -> Vec<DuelAction> {
    let summon = mv(uid, Place::Zone(zone), Some(pos), HOW_SUMMON);
    match kind {
        ProcKind::Xyz => {
            let there = fx_rules::at(&t.state, &zone).filter(|u| materials.contains(u));
            let mut out = vec![DuelAction::Move(action::Move { over: there.is_some(), ..summon })];
            for m in materials.iter().copied().filter(|m| Some(*m) != there) {
                out.push(DuelAction::Move(mv(m, Place::Under(Under { host: uid, index: -1 }), None, HOW_MATERIAL)));
            }
            out
        }
        ProcKind::Link | ProcKind::Synchro | ProcKind::Fusion => {
            let mut out: Vec<DuelAction> = materials
                .iter()
                .map(|m| {
                    let (to, p) = fx_steps::grave_for(t, *m, t.inst(*m).map_or(0, |c| c.owner));
                    DuelAction::Move(mv(*m, to, p, HOW_MATERIAL))
                })
                .collect();
            out.push(DuelAction::Move(summon));
            out
        }
        _ => vec![DuelAction::Move(summon)],
    }
}

/// `events(t, seat, kind, uid, materials, zone)`: each material's events, then the summon's.
#[must_use]
pub fn events(t: &FxTable, seat: i32, kind: ProcKind, uid: i32, materials: &[i32], zone: Zone) -> Vec<FxEvent> {
    let ev = |event, u, s, from, to, cause| FxEvent {
        event,
        uid: u,
        seat: s,
        from,
        to,
        cause,
        summon: Some(kind),
        source: Some(uid),
        batch: 0,
    };
    let mut out = Vec::new();
    for m in materials {
        let from = t.state.place_of(*m);
        let owner = filters::controller(*m, &t.state).unwrap_or(seat);
        out.push(ev(Event::Material, *m, owner, from, None, Some(Cause::Material)));
        if kind != ProcKind::Xyz {
            let gy = Place::pile(t.inst(*m).map_or(owner, |c| c.owner), PileKind::Gy, None);
            out.push(ev(Event::SentToGy, *m, owner, from, Some(gy), Some(Cause::Material)));
        }
        out.push(ev(Event::LeftField, *m, owner, from, None, Some(Cause::Material)));
    }
    let from = t.state.place_of(uid);
    out.push(ev(Event::Summoned, uid, seat, from, Some(Place::Zone(zone)), None));
    out.push(ev(Event::SpecialSummoned, uid, seat, from, Some(Place::Zone(zone)), None));
    out
}
