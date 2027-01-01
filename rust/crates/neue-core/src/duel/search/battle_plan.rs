//! `core/duel/search/BattlePlan.kt`: a Battle Phase planned, every order of attacks the rules allow, each worked out by
//! the printed numbers (`DuelBattle`), and the best of them by a value the caller gives.
//!
//! Kotlin remembers each position it has planned from in a `HashMap` keyed by the table and the monsters that have
//! attacked, so a table is one position by Kotlin's `equals`. Here the key is held by [`DuelState`]'s own equality
//! (`same`), looked up within a bucket of a hash over fields that equality reads, so two positions are one exactly
//! where Kotlin's are; the map is only looked up, never walked.
//!
//! Parity lanes: `search-battle`, `search-turn`.

use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{self, DuelAction, Place};
use crate::duel::battle::DuelBattle;
use crate::duel::quick::{Quick, QuickMap};
use crate::duel::rules;
use crate::duel::state::{Attack, DuelState, PileKind, ZoneKind};
use crate::duel::verbs::{self, DuelCatalog};
use crate::kotlinx::Typed;

use super::turn_search::Stop;

/// `BattlePlan.Step`: what was declared, and every action it came to (the flip, the attack, damage and destruction).
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// `attack`: the `DuelAction.Attack` declared.
    pub attack: action::Attack,
    /// `actions`.
    pub actions: Vec<DuelAction>,
}

/// `BattlePlan.Plan`: the attacks in order, what they leave, and its value.
#[derive(Debug, Clone)]
pub struct Plan<N> {
    /// `steps`.
    pub steps: Vec<Step>,
    /// `end`.
    pub end: N,
    /// `value`.
    pub value: f64,
}

/// Steps in order, a step put before others leaving them as they are: Kotlin's `listOf(step) + steps`, which copies
/// them. A search keeps the best way on from every table it reaches, and each is one step and the way on from the next.
pub(crate) struct Steps<T>(Option<Rc<(T, Steps<T>)>>);

impl<T> Steps<T> {
    /// None.
    pub(crate) fn none() -> Self {
        Self(None)
    }

    /// `listOf(step) + self`.
    pub(crate) fn after(self, step: T) -> Self {
        Self(Some(Rc::new((step, self))))
    }
}

impl<T: Clone> Steps<T> {
    /// As a list.
    pub(crate) fn to_vec(&self) -> Vec<T> {
        let mut out = Vec::new();
        let mut at = self;
        while let Some(link) = &at.0 {
            out.push(link.0.clone());
            at = &link.1;
        }
        out
    }
}

impl<T> Clone for Steps<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

/// `MOST_POSITIONS`: positions one plan may visit.
pub const MOST_POSITIONS: i32 = 50_000;

/// A hash over what [`DuelState`]'s equality reads, so equal tables hash alike and tables that differ seldom do. The
/// maps and sets it reads are equal in any order (`AbstractMap.equals`), so their entries are hashed apart and summed.
pub(crate) fn state_hash(s: &DuelState) -> u64 {
    fn apart(f: impl FnOnce(&mut Quick)) -> u64 {
        let mut h = Quick::default();
        f(&mut h);
        h.finish()
    }
    let mut h = Quick::default();
    (s.turn, s.active, s.phase, s.conceded, s.next_uid, s.last_lock).hash(&mut h);
    let cards = s.cards.values().map(|c| {
        apart(|h| {
            (c.uid, c.code, c.controller, c.pos).hash(h);
            c.under.hash(h);
            c.counters.0.len().hash(h);
        })
    });
    cards.fold(0_u64, u64::wrapping_add).hash(&mut h);
    for seat in s.seats.iter() {
        (seat.lp, seat.field).hash(&mut h);
        for pile in PileKind::ENTRIES {
            seat.pile(*pile).hash(&mut h);
        }
        seat.monsters.hash(&mut h);
        seat.spells.hash(&mut h);
    }
    s.emz.hash(&mut h);
    let seen =
        s.seen.0.iter().map(|(u, seats)| apart(|h| (u, seats.0.iter().fold(0_i32, |a, x| a.wrapping_add(*x))).hash(h)));
    seen.fold(0_u64, u64::wrapping_add).hash(&mut h);
    let epoch = s.epoch.0.iter().map(|e| apart(|h| e.hash(h)));
    epoch.fold(0_u64, u64::wrapping_add).hash(&mut h);
    (s.chain.len(), s.arrows.len(), s.locks.len()).hash(&mut h);
    s.resolved.hash(&mut h);
    for a in s.attacks.iter() {
        (a.seat, a.attacker, a.target).hash(&mut h);
    }
    h.finish()
}

/// A map keyed by a table as Kotlin's `HashMap` keys it, by equality, with what else the key holds.
pub(crate) struct StateMap<K, V> {
    buckets: QuickMap<u64, Vec<(Rc<DuelState>, K, V)>>,
}

impl<K: PartialEq, V: Clone> StateMap<K, V> {
    pub(crate) fn new() -> Self {
        Self { buckets: QuickMap::default() }
    }

    /// What is kept for the table and `k`, `hash` the table's [`state_hash`].
    pub(crate) fn get(&self, hash: u64, s: &DuelState, k: &K) -> Option<V> {
        let bucket = self.buckets.get(&hash)?;
        bucket.iter().find(|(t, key, _)| key == k && Typed::same(&**t, s)).map(|(_, _, v)| v.clone())
    }

    /// `v` kept for the table and `k`, `hash` the table's [`state_hash`].
    pub(crate) fn put(&mut self, hash: u64, s: &Rc<DuelState>, k: K, v: V) {
        let bucket = self.buckets.entry(hash).or_default();
        match bucket.iter_mut().find(|(t, key, _)| *key == k && Typed::same(&**t, &**s)) {
            Some(entry) => entry.2 = v,
            None => bucket.push((s.clone(), k, v)),
        }
    }
}

/// What a plan is made on: a table it reads ([`Field::state`]), a step made on it ([`Field::apply`]) and its value
/// ([`Field::value`]); either may stop the plan with `E` (a search out of its budget).
pub trait Field<N, E> {
    /// `state(n)`.
    fn state(&self, n: &N) -> Rc<DuelState>;
    /// `apply(n, step)`: null when the table refuses it.
    fn apply(&mut self, n: &N, step: &Step) -> Result<Option<N>, E>;
    /// `value(n)`.
    fn value(&mut self, n: &N) -> Result<f64, E>;
    /// What `n` comes to, its best way on coming to `best`, with what the other player may do there before the turn goes on.
    fn answered(&mut self, _n: &N, best: f64) -> Result<f64, E> {
        Ok(best)
    }
}

/// `best(s, seat, catalog, value, most)`: the best Battle Phase for `seat` from `s`, by `value` of the table it leaves.
#[must_use]
pub fn best(
    s: &Rc<DuelState>,
    seat: i32,
    catalog: &dyn DuelCatalog,
    value: &dyn Fn(&DuelState) -> f64,
    most: i32,
) -> Plan<Rc<DuelState>> {
    struct Plain<'a> {
        seat: i32,
        value: &'a dyn Fn(&DuelState) -> f64,
    }
    impl Field<Rc<DuelState>, Stop> for Plain<'_> {
        fn state(&self, n: &Rc<DuelState>) -> Rc<DuelState> {
            n.clone()
        }
        fn apply(&mut self, n: &Rc<DuelState>, step: &Step) -> Result<Option<Rc<DuelState>>, Stop> {
            Ok(rules::apply_all(n, &step.actions, Some(self.seat)).expect("actions the physics reads").ok())
        }
        fn value(&mut self, n: &Rc<DuelState>) -> Result<f64, Stop> {
            Ok((self.value)(n))
        }
    }
    best_on(s.clone(), &mut Plain { seat, value }, seat, catalog, most).expect("a plain plan never stops")
}

/// `best(start, state, apply, seat, catalog, value, most)`: the same over any `start` that carries a table.
///
/// # Errors
///
/// What `field` stops with.
pub fn best_on<N: Clone, E>(
    start: N,
    field: &mut dyn Field<N, E>,
    seat: i32,
    catalog: &dyn DuelCatalog,
    most: i32,
) -> Result<Plan<N>, E> {
    #[derive(Clone)]
    struct Got<N> {
        value: f64,
        steps: Steps<Step>,
        end: N,
    }
    struct Walk<'f, 'c, N, E> {
        field: &'f mut dyn Field<N, E>,
        memo: StateMap<Vec<i32>, Got<N>>,
        visited: i32,
        seat: i32,
        catalog: &'c dyn DuelCatalog,
        most: i32,
    }
    impl<N: Clone, E> Walk<'_, '_, N, E> {
        fn go(&mut self, at: &N, attacked: &[i32]) -> Result<Got<N>, E> {
            let s = self.field.state(at);
            let key = set_of(attacked);
            let hash = state_hash(&s);
            if let Some(got) = self.memo.get(hash, &s, &key) {
                return Ok(got);
            }
            let mut best = Got { value: self.field.value(at)?, steps: Steps::none(), end: at.clone() };
            self.visited = self.visited.wrapping_add(1);
            if self.visited <= self.most {
                for step in attacks(&s, self.seat, self.catalog, &key) {
                    let Some(after) = self.field.apply(at, &step)? else { continue };
                    let mut next = key.clone();
                    next.push(step.attack.attacker);
                    let got = self.go(&after, &next)?;
                    if got.value > best.value {
                        best = Got { value: got.value, steps: got.steps.after(step), end: got.end };
                    }
                }
            }
            best.value = self.field.answered(at, best.value)?;
            self.memo.put(hash, &s, key, best.clone());
            Ok(best)
        }
    }
    let attacked: Vec<i32> = field.state(&start).attacks.iter().map(|a| a.attacker).collect();
    let mut walk = Walk { field, memo: StateMap::new(), visited: 0, seat, catalog, most };
    let got = walk.go(&start, &attacked)?;
    Ok(Plan { steps: got.steps.to_vec(), end: got.end, value: got.value })
}

/// A set of uids as Kotlin's `Set<Int>` equality reads it: sorted, each once.
fn set_of(uids: &[i32]) -> Vec<i32> {
    let mut v = uids.to_vec();
    v.sort_unstable();
    v.dedup();
    v
}

/// `attacks(s, seat, catalog, attacked)`: every attack `seat` may declare on `s`, each with what it comes to; none
/// outside the Battle Phase. `attacked` the monsters that have attacked this turn.
#[must_use]
pub fn attacks(s: &Rc<DuelState>, seat: i32, catalog: &dyn DuelCatalog, attacked: &[i32]) -> Vec<Step> {
    if s.phase != DuelPhase::Battle {
        return Vec::new();
    }
    let attackers: Vec<i32> =
        monsters(s, seat).into_iter().filter(|a| !attacked.contains(a) && verbs::can_attack(s, seat, *a)).collect();
    let targets = monsters(s, 1 - seat);
    let mut out = Vec::new();
    for a in attackers {
        let aims: Vec<Option<i32>> =
            if targets.is_empty() { vec![None] } else { targets.iter().map(|t| Some(*t)).collect() };
        for t in aims {
            if let Some(st) = step(s, seat, a, t, catalog) {
                out.push(st);
            }
        }
    }
    out
}

/// `attacks(s, seat, catalog)`: with the monsters that attacked as the table remembers them.
#[must_use]
pub fn attacks_now(s: &Rc<DuelState>, seat: i32, catalog: &dyn DuelCatalog) -> Vec<Step> {
    let attacked: Vec<i32> = s.attacks.iter().map(|a| a.attacker).collect();
    attacks(s, seat, catalog, &attacked)
}

/// `step(s, seat, attacker, target, catalog)`: `attacker` declared at `target` (none: directly), and what battle makes
/// of it; none when the numbers cannot be read.
#[must_use]
pub fn step(
    s: &Rc<DuelState>,
    seat: i32,
    attacker: i32,
    target: Option<i32>,
    catalog: &dyn DuelCatalog,
) -> Option<Step> {
    let mut actions: Vec<DuelAction> = Vec::new();
    if let Some(t) = target
        && s.card(t).is_some_and(|c| !c.face_up())
    {
        actions.push(DuelAction::Position(action::Position { uid: t, pos: CardPosition::FaceUpDef }));
    }
    let declare = action::Attack { seat, attacker, target };
    actions.push(DuelAction::Attack(declare.clone()));
    let declared = rules::apply_all(s, &actions, Some(seat)).expect("actions the physics reads").ok()?;
    let outcome = DuelBattle::outcome(&declared, &Attack { seat, attacker, target }, catalog)?;
    actions.extend(DuelBattle::actions(&declared, &outcome));
    Some(Step { attack: declare, actions })
}

/// `monsters(s, seat)`: `seat`'s monsters on the field, the Extra Monster Zones it controls counted in, by uid.
#[must_use]
pub fn monsters(s: &DuelState, seat: i32) -> Vec<i32> {
    let mut out: Vec<i32> = s
        .cards
        .values()
        .filter(|c| {
            c.controller == seat
                && matches!(s.place_of(c.uid), Some(Place::Zone(z)) if z.kind == ZoneKind::Monster || z.kind == ZoneKind::Emz)
        })
        .map(|c| c.uid)
        .collect();
    out.sort_unstable();
    out
}
