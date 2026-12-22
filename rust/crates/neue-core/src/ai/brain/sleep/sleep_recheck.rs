//! `core/ai/brain/sleep/SleepRecheck.kt`: Sleep's first part: every stale item run again on the deck as it is, cheapest
//! first, and each item's new records proposed as a restate. The runs themselves are the harness's.
//!
//! Parity lane: `ai-sleep`.

use crate::ai::brain::brain_checks::BrainCheck;
use crate::ai::brain::brain_items::BrainState;
use crate::ai::playbook::playbook::{Kind, Play};
use crate::kotlinx::Map;

use super::sleep::{BrainView, RESTATE, SleepOp, rev};
use super::sleep_find::item;
use super::sleep_ops::raw;

/// `SleepRecheck.LINES`: lines run again in one sleep; the rest wait for the next.
pub const LINES: usize = 8;

const ORDER: [Kind; 3] = [Kind::Card, Kind::Matchup, Kind::Line];

/// `SleepRecheck.plan(view)`: the stale entries to run again, cheapest first, and how many lines wait for the next sleep.
#[must_use]
pub fn plan(view: &BrainView) -> (Vec<&Play>, i32) {
    let states = view.by_id();
    let stale = |kind: Kind| {
        view.book.entries.iter().filter(move |p| p.kind == kind).filter(|p| {
            let id = item(p);
            states.get(id.as_str()) == Some(&BrainState::Stale) && !view.marks.pinned.0.contains(&id)
        })
    };
    let lines = stale(Kind::Line).count();
    let kept = ORDER.iter().flat_map(|k| stale(*k).take(if *k == Kind::Line { LINES } else { usize::MAX })).collect();
    (kept, i32::try_from(lines.saturating_sub(LINES)).unwrap_or(i32::MAX))
}

/// `SleepRecheck.ops(view, records, from)`: one restate an item, with the records it takes the place of; none for a run that
/// found what the brain already holds.
#[must_use]
pub fn ops(view: &BrainView, records: &[BrainCheck], from: i32) -> Vec<SleepOp> {
    let mut by_item: Vec<(&str, Vec<&BrainCheck>)> = Vec::new();
    for r in records {
        match by_item.iter_mut().find(|(id, _)| *id == r.item) {
            Some((_, made)) => made.push(r),
            None => by_item.push((&r.item, vec![r])),
        }
    }
    let mut out: Vec<SleepOp> = Vec::new();
    for (id, made) in by_item {
        let Some(p) = view.book.entry(raw(id)) else { continue };
        let replaced: Vec<&BrainCheck> =
            view.checks.iter().filter(|c| c.item == id && made.iter().any(|m| m.kind == c.kind)).collect();
        let same = |m: &&BrainCheck| replaced.iter().any(|c| c.kind == m.kind && c.state == m.state && c.why == m.why);
        if made.iter().all(same) {
            continue;
        }
        let n = from.wrapping_add(i32::try_from(out.len()).unwrap_or(i32::MAX));
        out.push(SleepOp {
            why: made.iter().map(|m| format!("{} {}: {}", m.kind, m.state, m.why)).collect::<Vec<_>>().join("; "),
            revs: Map(vec![(id.to_string(), rev(p))]),
            before: vec![p.clone()],
            records: made.into_iter().cloned().collect(),
            records_before: replaced.into_iter().cloned().collect(),
            ..SleepOp::new(n, RESTATE, vec![id.to_string()])
        });
    }
    out
}
