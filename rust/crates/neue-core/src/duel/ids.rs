//! `core/duel/DuelIds.kt`: the numbers a fold would otherwise hand out, a token's uid and a lock's id, written into the
//! log on commit instead, so a move put into the past never renumbers a later one.
//!
//! Parity lane: `duel-log`.

use std::collections::HashMap;
use std::rc::Rc;

use super::Thrown;
use super::action::{self, DuelAction, Place};
use super::log::{DuelEntry, DuelHeader, DuelSetup};
use super::rules::{self, Outcome};
use super::state::DuelState;

/// `LAST`: the highest number a file may write in. The rules refuse one past it, so there is always room for the next.
pub(crate) const LAST: i32 = 1_000_000_000;

/// `DuelIds.Next`: the first token uid and lock id used nowhere in a log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Next {
    /// `uid`.
    pub uid: i32,
    /// `lock`.
    pub lock: i32,
}

/// `DuelIds.Settled`: the log with its numbers written in, and the table after `at` of its entries and after all.
#[derive(Debug, Clone)]
pub struct Settled {
    /// `entries`.
    pub entries: Vec<DuelEntry>,
    /// `before`.
    pub before: Rc<DuelState>,
    /// `end`.
    pub end: Rc<DuelState>,
}

/// `DuelIds`.
pub struct DuelIds;

impl DuelIds {
    /// `next(end, entries)`: the first free numbers for a log whose fold is `end`.
    #[must_use]
    pub fn next(end: &DuelState, entries: &[DuelEntry]) -> Next {
        let mut uid = end.next_uid;
        let mut lock = end.last_lock.max(end.locks.iter().map(|l| l.id).max().unwrap_or(0)).wrapping_add(1);
        for e in entries {
            match &e.action {
                DuelAction::Token(t) => {
                    if let Some(u) = t.uid.filter(|u| *u <= LAST) {
                        uid = uid.max(u.wrapping_add(1));
                    }
                }
                DuelAction::Lock(l) => {
                    if let Some(id) = l.id.filter(|id| *id <= LAST) {
                        lock = lock.max(id.wrapping_add(1));
                    }
                }
                _ => {}
            }
        }
        Next { uid, lock }
    }

    /// `stamp(before, actions, next)`: one group, made against `before`, with every token and lock numbered from
    /// `next`; a later action that names one by the number the table would have given it pointed at the stamped one.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn stamp(before: &Rc<DuelState>, actions: &[DuelAction], next: Next) -> Result<Vec<DuelAction>, Thrown> {
        let unstamped = |a: &DuelAction| {
            matches!(a, DuelAction::Token(t) if t.uid.is_none()) || matches!(a, DuelAction::Lock(l) if l.id.is_none())
        };
        if !actions.iter().any(unstamped) {
            return Ok(actions.to_vec());
        }
        let mut raw = before.clone();
        let (mut uid, mut lock) = (next.uid, next.lock);
        let mut uids: HashMap<i32, i32> = HashMap::new();
        let mut locks: HashMap<i32, i32> = HashMap::new();
        let mut out = Vec::with_capacity(actions.len());
        for a in actions {
            let mut written = Self::remap(a, &uids, &locks);
            match (a, &mut written) {
                (DuelAction::Token(t), DuelAction::Token(w)) if t.uid.is_none() => {
                    let given = uid;
                    uid = uid.wrapping_add(1);
                    if raw.next_uid != given {
                        uids.insert(raw.next_uid, given);
                    }
                    w.uid = Some(given);
                }
                (DuelAction::Lock(l), DuelAction::Lock(w)) if l.id.is_none() => {
                    let predicted = raw.locks.iter().map(|k| k.id).max().unwrap_or(0).wrapping_add(1);
                    let given = lock;
                    lock = lock.wrapping_add(1);
                    if predicted != given {
                        locks.insert(predicted, given);
                    }
                    w.id = Some(given);
                }
                _ => {}
            }
            // The table as the group's maker saw it, to know which number each would have been given.
            if let Outcome::Ok(next) = rules::apply(&raw, a, None)? {
                raw = next;
            }
            out.push(written);
        }
        Ok(out)
    }

    /// `settle(header, entries, at)`: every token and lock that folds with the number the fold gave it written in.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn settle(header: &DuelHeader, entries: &[DuelEntry], at: i32) -> Result<Settled, Thrown> {
        let mut s = Rc::new(DuelSetup::initial(header));
        let k = usize::try_from(at.max(0)).expect("not below 0").min(entries.len());
        let mut before = s.clone();
        let mut out = Vec::with_capacity(entries.len());
        for (i, e) in entries.iter().enumerate() {
            if i == k {
                before = s.clone();
            }
            match rules::apply(&s, &e.action, e.seat)? {
                Outcome::Ok(next) => {
                    let written = match &e.action {
                        DuelAction::Token(t) if t.uid.is_none() => {
                            Some(DuelAction::Token(action::Token { uid: Some(s.next_uid), ..t.clone() }))
                        }
                        DuelAction::Lock(l) if l.id.is_none() => {
                            Some(DuelAction::Lock(action::Lock { id: next.locks.last().map(|k| k.id), ..l.clone() }))
                        }
                        _ => None,
                    };
                    out.push(match written {
                        Some(action) => DuelEntry { action, ..e.clone() },
                        None => e.clone(),
                    });
                    s = next;
                }
                Outcome::Refused(_) => out.push(e.clone()),
            }
        }
        if k == entries.len() {
            before = s.clone();
        }
        Ok(Settled { entries: out, before, end: s })
    }

    /// `remap(a, uids, locks)`: `a` with the token uids and lock ids it names moved.
    #[must_use]
    pub fn remap(a: &DuelAction, uids: &HashMap<i32, i32>, locks: &HashMap<i32, i32>) -> DuelAction {
        if uids.is_empty() && locks.is_empty() {
            return a.clone();
        }
        let u = |x: i32| uids.get(&x).copied().unwrap_or(x);
        let p = |place: Place| match place {
            Place::Under(under) => Place::Under(action::Under { host: u(under.host), ..under }),
            other => other,
        };
        match a {
            DuelAction::Move(m) => DuelAction::Move(action::Move { uid: u(m.uid), to: p(m.to), ..m.clone() }),
            DuelAction::Position(m) => DuelAction::Position(action::Position { uid: u(m.uid), ..m.clone() }),
            DuelAction::Counter(m) => DuelAction::Counter(action::Counter { uid: u(m.uid), ..m.clone() }),
            DuelAction::ChainAdd(m) => DuelAction::ChainAdd(action::ChainAdd {
                uid: m.uid.map(u),
                targets: m.targets.iter().map(|t| u(*t)).collect(),
                ..m.clone()
            }),
            DuelAction::Attack(m) => {
                DuelAction::Attack(action::Attack { attacker: u(m.attacker), target: m.target.map(u), ..m.clone() })
            }
            DuelAction::Keep(m) => DuelAction::Keep(action::Keep { uid: u(m.uid) }),
            DuelAction::Target(m) => DuelAction::Target(action::Target {
                from: m.from.map(u),
                to: m.to.iter().map(|t| u(*t)).collect(),
                ..m.clone()
            }),
            DuelAction::Reveal(m) => {
                DuelAction::Reveal(action::Reveal { uids: m.uids.iter().map(|t| u(*t)).collect(), ..m.clone() })
            }
            DuelAction::Ping(m) => {
                DuelAction::Ping(action::Ping { uid: m.uid.map(u), place: m.place.map(p), ..m.clone() })
            }
            DuelAction::Unlock(m) => {
                DuelAction::Unlock(action::Unlock { id: locks.get(&m.id).copied().unwrap_or(m.id) })
            }
            other => other.clone(),
        }
    }
}
