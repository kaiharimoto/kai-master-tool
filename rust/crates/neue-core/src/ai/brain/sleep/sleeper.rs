//! `core/ai/brain/sleep/Sleeper.kt`: a light sleep, start to end, by code alone, and the person's Keep of one change.
//! Nothing is applied by a sleep: its changeset waits.
//!
//! Parity lane: `ai-sleep`.

use crate::ai::brain::brain_checks::BrainCheck;
use crate::ai::brain::brain_items::BrainItem;
use crate::ai::distinct;

use super::sleep::{BrainView, PROPOSED, Probes, SleepOp, SleepRecord, UNDONE};
use super::sleep_gate::{Reads, hold, judge};
use super::{sleep_find, sleep_ops, sleep_probes, sleep_recheck};

/// What a light sleep is of.
#[derive(Debug, Clone, Copy)]
pub struct Light<'a> {
    /// The sleep's number.
    pub n: i32,
    /// The deck.
    pub deck: &'a str,
    /// The clock.
    pub now: i64,
    /// The deck's print.
    pub deck_print: &'a str,
    /// The records its first part's runs made.
    pub rechecked: &'a [BrainCheck],
    /// What that part left for the next sleep.
    pub recheck_left: i32,
}

/// `Sleeper.light(…)`: the probes frozen and scored, what it finds held to the gate, and the scores as if every op that
/// passed were kept.
///
/// # Errors
///
/// The ops that passed together do not apply together, which the gate has already tried.
pub fn light(
    of: &Light<'_>,
    before: &BrainView,
    items_before: &[BrainItem],
    read: Reads<'_>,
) -> Result<SleepRecord, String> {
    let probes = sleep_probes::draw(before, items_before);
    let scores = sleep_probes::score(before, items_before, &probes);
    let mut found = sleep_recheck::ops(before, of.rechecked, 1);
    let next = i32::try_from(found.len()).unwrap_or(i32::MAX).wrapping_add(1);
    found.extend(sleep_find::propose(before, of.now, next));
    let judged = judge(before, &found, &probes, of.n, read);
    let passing = judged.iter().filter(|op| op.status == PROPOSED);
    let kept = passing
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .try_fold(before.clone(), |v, op| sleep_ops::apply(&v, op, of.n, of.now))?;
    let (after, items_after) = read(&kept);
    Ok(SleepRecord {
        deck_print: of.deck_print.to_string(),
        before: scores,
        after: sleep_probes::score(&after, &items_after, &probes),
        probes,
        ops: judged,
        rechecked: distinct(of.rechecked.iter().map(|c| c.item.clone())),
        recheck_left: of.recheck_left,
        ..SleepRecord::new(of.n, of.deck, of.now)
    })
}

/// `Sleeper.keep(current, itemsNow, op, probes, sleep, now, read)`: the person's Keep, against the brain as it is now:
/// applied only if every entry it touches is as it was, and the gate holds on the frozen probes that still pass.
///
/// # Errors
///
/// Why it is not kept, in words.
pub fn keep(
    current: &BrainView,
    items_now: &[BrainItem],
    op: &SleepOp,
    probes: &Probes,
    (sleep, now): (i32, i64),
    read: Reads<'_>,
) -> Result<BrainView, String> {
    if op.status != PROPOSED && op.status != UNDONE {
        return Err("only a proposed or undone change can be kept".to_string());
    }
    let live = Probes {
        table: probes.table.iter().filter(|p| sleep_probes::table(current, p)).cloned().collect(),
        chat: probes.chat.iter().filter(|p| sleep_probes::chat(current, items_now, p)).cloned().collect(),
    };
    let (after, items) = read(&sleep_ops::apply(current, op, sleep, now)?);
    match hold(current, &after, &live, &items).first() {
        Some(breach) => Err(breach.to_string()),
        None => Ok(after),
    }
}
