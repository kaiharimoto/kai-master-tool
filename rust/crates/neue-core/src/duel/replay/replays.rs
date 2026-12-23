//! `core/duel/replay/Replays.kt`, as far as the table needs it: a move put into the log where it stands
//! ([`insert`]). The rest, a replay stepped and cut, is R7.3e's.
//!
//! Parity lane: `duel-past`.

use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::ids::DuelIds;
use crate::duel::log::{DuelEntry, DuelRecord};
use crate::duel::provenance::Provenance;
use crate::duel::state::index_of;

/// `Replays.insert(r, at, actions, seat, time, by)`: `actions` put in after `at` entries as one group; put in the middle of a
/// gesture, the gesture's tail becomes a group of its own.
pub fn insert(
    r: &DuelRecord,
    at: i32,
    actions: &[DuelAction],
    seat: Option<i32>,
    time: i64,
    by: Option<&Provenance>,
) -> Result<DuelRecord, Thrown> {
    let k = usize::try_from(at.max(0)).expect("not below 0").min(r.entries.len());
    let settled = DuelIds::settle(&r.header, &r.entries, index_of(k))?;
    let stamped = DuelIds::stamp(&settled.before, actions, DuelIds::next(&settled.end, &settled.entries))?;
    let last = k.checked_sub(1).map(|p| settled.entries[p].group);
    let group = last.unwrap_or(-1).wrapping_add(1);
    // Who put it in, stamped on the table it was put into.
    let sealed = Provenance::seal(by, &settled.before, &r.header, &settled.entries[..k])?;
    let added = stamped.into_iter().map(|action| DuelEntry {
        i: 0,
        at: time,
        seat,
        group,
        action,
        by: sealed.clone(),
        fx: None,
    });
    let splits = last.is_some() && settled.entries.get(k).map(|e| e.group) == last;
    let mut entries = settled.entries[..k].to_vec();
    entries.extend(added);
    let shift = if splits { 2 } else { 1 };
    entries.extend(settled.entries[k..].iter().map(|e| DuelEntry { group: e.group.wrapping_add(shift), ..e.clone() }));
    for (i, e) in entries.iter_mut().enumerate() {
        e.i = index_of(i);
    }
    Ok(DuelRecord { cursor: index_of(entries.len()), entries, ..r.clone() })
}
