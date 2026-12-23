//! `core/duel/replay/Replays.kt`: a duel's record walked both ways, a gesture, a phase or a turn at a time, and edited: an
//! entry taken out, moves put in, a note, and a "what if" played on from any point. An entry that no longer fits the table
//! after an edit is struck through, never refused.
//!
//! Parity lane: `duel-replays`.

use crate::duel::Thrown;
use crate::duel::action::{self, DuelAction};
use crate::duel::ids::DuelIds;
use crate::duel::log::{DuelEntry, DuelGame, DuelRecord, DuelSetup, DuelTimeline};
use crate::duel::provenance::Provenance;
use crate::duel::state::index_of;

/// `ReplayUnit`: how far one step goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayUnit {
    /// `GROUP`: a gesture.
    Group,
    /// `PHASE`: to the next phase.
    Phase,
    /// `TURN`: to the next turn.
    Turn,
}

/// Whether an entry ends a phase or a turn, as `unit` steps.
fn boundary(e: &DuelEntry, unit: ReplayUnit) -> bool {
    e.action == DuelAction::EndTurn || (unit == ReplayUnit::Phase && matches!(e.action, DuelAction::Phase(_)))
}

/// `Replays.next(entries, at, unit)`: the next stop after `at` entries played.
#[must_use]
pub fn next(entries: &[DuelEntry], at: usize, unit: ReplayUnit) -> usize {
    let Some(later) = entries.get(at..) else { return entries.len() };
    let steps = match (unit, later) {
        (_, []) => 0,
        (ReplayUnit::Group, [first, ..]) => later.iter().take_while(|e| e.group == first.group).count(),
        _ => later.iter().position(|e| boundary(e, unit)).map_or(later.len(), |i| i + 1),
    };
    at + steps
}

/// `Replays.previous(entries, at, unit)`: the stop before `at`.
#[must_use]
pub fn previous(entries: &[DuelEntry], at: usize, unit: ReplayUnit) -> usize {
    let played = &entries[..at.min(entries.len())];
    let Some(last) = played.last() else { return 0 };
    if unit == ReplayUnit::Group {
        return played.iter().rposition(|e| e.group != last.group).map_or(0, |i| i + 1);
    }
    // Back past the boundary just behind, then to the one before it.
    let behind = if boundary(last, unit) { &played[..played.len() - 1] } else { played };
    behind.iter().rposition(|e| boundary(e, unit)).map_or(0, |i| i + 1)
}

/// `Replays.Mark`: a turn, a phase or a note on the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// `at`: the entries played there.
    pub at: usize,
    /// `kind`.
    pub kind: &'static str,
    /// `text`.
    pub text: String,
}

impl Mark {
    /// `TURN`.
    pub const TURN: &str = "turn";
    /// `PHASE`.
    pub const PHASE: &str = "phase";
    /// `NOTE`.
    pub const NOTE: &str = "note";
}

/// `Replays.marks(entries)`.
#[must_use]
pub fn marks(entries: &[DuelEntry]) -> Vec<Mark> {
    let mark = |(i, e): (usize, &DuelEntry)| {
        let (kind, text) = match &e.action {
            DuelAction::EndTurn => (Mark::TURN, String::new()),
            DuelAction::Phase(p) => (Mark::PHASE, p.phase.label().to_string()),
            DuelAction::Note(n) => (Mark::NOTE, n.text.clone()),
            _ => return None,
        };
        Some(Mark { at: i + 1, kind, text })
    };
    entries.iter().enumerate().filter_map(mark).collect()
}

fn renumbered(entries: impl IntoIterator<Item = DuelEntry>) -> Vec<DuelEntry> {
    entries.into_iter().enumerate().map(|(i, e)| DuelEntry { i: index_of(i), ..e }).collect()
}

/// The record with these entries, played to its end.
fn with(r: &DuelRecord, entries: Vec<DuelEntry>) -> DuelRecord {
    DuelRecord { cursor: index_of(entries.len()), entries, ..r.clone() }
}

fn settled(r: &DuelRecord) -> Result<Vec<DuelEntry>, Thrown> {
    Ok(DuelIds::settle(&r.header, &r.entries, 0)?.entries)
}

/// `Replays.delete(r, i)`: entry `i` taken out; tokens and locks after it keep their numbers.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn delete(r: &DuelRecord, i: usize) -> Result<DuelRecord, Thrown> {
    if i >= r.entries.len() {
        return Ok(r.clone());
    }
    let mut all = settled(r)?;
    all.remove(i);
    Ok(with(r, renumbered(all)))
}

/// `Replays.deleteGroup(r, i)`: the whole gesture of entry `i` taken out.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn delete_group(r: &DuelRecord, i: usize) -> Result<DuelRecord, Thrown> {
    let Some(group) = r.entries.get(i).map(|e| e.group) else { return Ok(r.clone()) };
    Ok(with(r, renumbered(settled(r)?.into_iter().filter(|e| e.group != group))))
}

/// `Replays.insert(r, at, actions, seat, time, by)`: moves put in at a place in the log as one new group.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn insert(
    r: &DuelRecord,
    at: i32,
    actions: &[DuelAction],
    seat: Option<i32>,
    time: i64,
    by: Option<&Provenance>,
) -> Result<DuelRecord, Thrown> {
    let k = usize::try_from(at).unwrap_or(0).min(r.entries.len());
    let was = DuelIds::settle(&r.header, &r.entries, index_of(k))?;
    let stamped = DuelIds::stamp(&was.before, actions, DuelIds::next(&was.end, &was.entries))?;
    let (before, after) = was.entries.split_at(k);
    let group = before.last().map_or(-1, |e| e.group).wrapping_add(1);
    // Who put it in, stamped on the table it was put into.
    let sealed = Provenance::seal(by, &was.before, &r.header, before)?;
    let added = stamped.into_iter().map(|action| DuelEntry {
        i: 0,
        at: time,
        seat,
        group,
        action,
        by: sealed.clone(),
        fx: None,
    });
    // Put in the middle of a gesture, the gesture's tail becomes a group of its own.
    let splits = matches!((before.last(), after.first()), (Some(a), Some(b)) if a.group == b.group);
    let up = if splits { 2 } else { 1 };
    let moved = after.iter().map(|e| DuelEntry { group: e.group.wrapping_add(up), ..e.clone() });
    Ok(with(r, renumbered(before.iter().cloned().chain(added).chain(moved))))
}

/// `Replays.alter(r, i, action)`: entry `i`'s action replaced.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn alter(r: &DuelRecord, i: usize, action: &DuelAction) -> Result<DuelRecord, Thrown> {
    if i >= r.entries.len() {
        return Ok(r.clone());
    }
    let mut entries = settled(r)?;
    entries[i].action = action.clone();
    Ok(DuelRecord { entries, ..r.clone() })
}

/// `Replays.annotate(r, at, text, seat)`: a line in the log that changes nothing.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn annotate(r: &DuelRecord, at: i32, text: &str, seat: Option<i32>) -> Result<DuelRecord, Thrown> {
    insert(r, at, &[DuelAction::Note(action::Note { text: text.to_string(), seat })], seat, 0, None)
}

/// `Replays.branch(r, at)`: the duel as it stood after `at` entries, to play on from.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn branch(r: &DuelRecord, at: i32) -> Result<DuelGame, Thrown> {
    let k = usize::try_from(at).unwrap_or(0).min(r.entries.len());
    DuelGame::of(&with(r, renumbered(r.entries[..k].iter().cloned())))
}

/// `Replays.refused(r)`: the entries a fold skipped, to strike through.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn refused(r: &DuelRecord) -> Result<Vec<i32>, Thrown> {
    Ok(DuelSetup::fold_dealt(&r.header, &r.entries)?.1)
}

/// `Replays.timeline(r)`.
#[must_use]
pub fn timeline(r: &DuelRecord) -> DuelTimeline {
    DuelTimeline::new(r.header.clone(), r.entries.clone())
}
