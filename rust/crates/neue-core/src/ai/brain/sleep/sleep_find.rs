//! `core/ai/brain/sleep/SleepFind.kt`: what Sleep finds by code alone: entries that say the same word for word proposed
//! as one, and those that matter least proposed cold.
//!
//! Parity lane: `ai-sleep`.

use std::collections::HashMap;

use crate::ai::brain::brain_items::{BrainState, PERSON};
use crate::ai::first_max;
use crate::ai::playbook::playbook::{Confidence, Play};
use crate::kotlin;
use crate::kotlinx::{self, Config, Map};

use super::sleep::{BrainView, COOL, MERGE, SleepOp, rev};

/// `SleepFind.COLD_AFTER_DAYS`.
pub const COLD_AFTER_DAYS: i64 = 60;
/// `SleepFind.DAY`.
pub const DAY: i64 = 86_400_000;
const COOL_BELOW: i32 = 3;

/// `p:<id>`.
pub(super) fn item(p: &Play) -> String {
    format!("p:{}", p.id)
}

/// `SleepFind.propose(view, now, from)`: merges, then cools, numbered on.
#[must_use]
pub fn propose(view: &BrainView, now: i64, from: i32) -> Vec<SleepOp> {
    let mut out = merges(view, from);
    let away: Vec<String> = out.iter().flat_map(|m| m.ids.iter().filter(|id| **id != m.into).cloned()).collect();
    let next = from.wrapping_add(count(out.len()));
    out.extend(cools(view, now, next, &away));
    out
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// `SleepFind.content(p)`: what an entry says: its id, sources, date, confidence and check aside.
#[must_use]
pub fn content(p: &Play) -> String {
    let bare = Play {
        id: String::new(),
        sources: Vec::new(),
        updated_at: 0,
        confidence: Confidence::Stated,
        check: None,
        ..p.clone()
    };
    kotlinx::encode(&bare, &Config { encode_defaults: true, ..Config::DEFAULT }).unwrap_or_default()
}

fn merges(view: &BrainView, from: i32) -> Vec<SleepOp> {
    let states = view.by_id();
    let state = |p: &Play| states.get(item(p).as_str()).copied();
    let order: HashMap<&str, usize> = view.book.entries.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect();
    let mut groups: Vec<(String, Vec<&Play>)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for p in &view.book.entries {
        if view.marks.pinned.0.contains(&item(p)) || state(p) == Some(BrainState::Contradicted) {
            continue;
        }
        let says = content(p);
        let i = *at.entry(says.clone()).or_insert_with(|| {
            groups.push((says, Vec::new()));
            groups.len() - 1
        });
        groups[i].1.push(p);
    }
    let same = groups.into_iter().map(|(_, g)| g).filter(|g| g.len() > 1);
    same.enumerate()
        .filter_map(|(i, group)| {
            // The successor: the best known of them, then the oldest.
            let known =
                |p: &&Play| (weight(state(p)), p.checked(), std::cmp::Reverse(order.get(p.id.as_str()).copied()));
            let into = first_max(group.iter().copied(), known)?;
            Some(SleepOp {
                into: item(into),
                why: format!(
                    "{} entries say the same, word for word: kept as {}, every source carried",
                    group.len(),
                    into.id
                ),
                revs: Map(crate::ai::distinct_by(group.iter().map(|p| (item(p), rev(p))), |(id, _)| id.clone())),
                before: group.iter().map(|p| (*p).clone()).collect(),
                ..SleepOp::new(from.wrapping_add(count(i)), MERGE, group.iter().map(|p| item(p)).collect())
            })
        })
        .collect()
}

fn cools(view: &BrainView, now: i64, from: i32, away: &[String]) -> Vec<SleepOp> {
    let states = view.by_id();
    let sources: HashMap<&str, &'static str> = view.sources.iter().map(|(id, s)| (id.as_str(), *s)).collect();
    let mut warm: Vec<&Play> = view
        .book
        .entries
        .iter()
        .filter(|p| !view.marks.cold.0.contains(&item(p)) && !away.contains(&item(p)))
        .collect();
    let may = |p: &&Play| {
        let id = item(p);
        let state = states.get(id.as_str()).copied();
        !view.marks.pinned.0.contains(&id)
            && matches!(state, Some(BrainState::Said | BrainState::Stale | BrainState::Uncheckable))
            && p.updated_at > 0
            && now.wrapping_sub(p.updated_at) >= COLD_AFTER_DAYS * DAY
            && importance(p, state, sources.get(id.as_str()).copied(), now) < COOL_BELOW
    };
    let mut candidates: Vec<&Play> = warm.iter().copied().filter(may).collect();
    candidates.sort_by_key(|p| p.updated_at);
    let mut out: Vec<SleepOp> = Vec::new();
    for p in candidates {
        let rest: Vec<&Play> = warm.iter().copied().filter(|o| o.id != p.id).collect();
        if last_covering(p, &rest).is_some() {
            continue;
        }
        warm = rest;
        out.push(SleepOp {
            why: format!(
                "said, untouched since {} days, and others cover its cards",
                now.wrapping_sub(p.updated_at) / DAY
            ),
            revs: Map(vec![(item(p), rev(p))]),
            before: vec![p.clone()],
            ..SleepOp::new(from.wrapping_add(count(out.len())), COOL, vec![item(p)])
        });
    }
    out
}

/// Whom an entry is against: the deck by its id, else by its name.
fn opponent(o: &Play) -> &str {
    kotlin::trim(if kotlin::is_blank(&o.against_id) { &o.against } else { &o.against_id })
}

/// `SleepFind.lastCovering(p, warm)`: what `p` alone covers among `warm`: a card, its matchup or its kind; none when others
/// cover all of it.
#[must_use]
pub fn last_covering(p: &Play, warm: &[&Play]) -> Option<String> {
    let covered: Vec<Vec<String>> = warm.iter().map(|o| o.all_cards()).collect();
    let about = |c: &String| covered.iter().flatten().any(|x| kotlin::equals_ignore_case(x, c));
    if let Some(card) = p.all_cards().iter().find(|c| !about(c)) {
        return Some(format!("the only entry about {card}"));
    }
    let against = opponent(p);
    if !against.is_empty() && !warm.iter().any(|o| kotlin::equals_ignore_case(opponent(o), against)) {
        return Some(format!("the only entry against {against}"));
    }
    (!warm.iter().any(|o| o.kind == p.kind)).then(|| format!("the only {}", p.kind.word()))
}

/// `SleepFind.importance(p, state, source, now)`: low is cool.
#[must_use]
pub fn importance(p: &Play, state: Option<BrainState>, source: Option<&str>, now: i64) -> i32 {
    let fresh = p.updated_at > 0 && now.wrapping_sub(p.updated_at) < COLD_AFTER_DAYS * DAY;
    weight(state) + if source == Some(PERSON) { 2 } else { 0 } + if fresh { 3 } else { 0 }
}

/// `SleepFind.weight(s)`.
#[must_use]
pub fn weight(s: Option<BrainState>) -> i32 {
    match s {
        Some(BrainState::Checked) => 5,
        Some(BrainState::Measured) => 4,
        Some(BrainState::Shown) => 3,
        Some(BrainState::Stale | BrainState::Uncheckable) => 2,
        Some(BrainState::Said) | None => 1,
        Some(BrainState::Contradicted) => 0,
    }
}
