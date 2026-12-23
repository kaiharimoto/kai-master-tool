//! `core/ai/swarm/keep/Conflicts.kt`: the person's own items a draft may contradict, offered to the advisor, who must answer for
//! each: code cannot read meaning, so this is half a gate.
//!
//! Parity lane: `swarm-keep`.

use std::cmp::Reverse;

use super::draft::Draft;
use crate::ai::brain::brain_items::{PERSON, source_of};
use crate::ai::playbook::playbook::{Play, Playbook};
use crate::ai::{count, distinct};
use crate::kotlin;

/// `Conflicts.ALIKE`: the share of their cards two entries have in common to be offered.
pub const ALIKE: f64 = 0.5;
/// `Conflicts.CORRECTION`: what a WRONG mark's entry has in its source's note.
pub const CORRECTION: &str = "steer:";
/// `Conflicts.MOST`.
pub const MOST: usize = 8;

fn all<'a>(draft: &Draft, stored: &'a Playbook) -> Vec<&'a Play> {
    let after = draft.after();
    let own: Vec<&Play> = stored.entries.iter().filter(|p| source_of(p) == PERSON).collect();
    let (corrections, others): (Vec<&Play>, Vec<&Play>) = own.into_iter().partition(|p| is_correction(p));
    // The person's own corrections always, the newest first: a principle with no cards shares none with a line.
    let mut out: Vec<&Play> = corrections.into_iter().filter(|p| !after.iter().any(|d| d.id == p.id)).collect();
    out.sort_by_key(|p| Reverse(p.updated_at));
    let alike =
        |p: &&Play| after.iter().any(|d| d.kind == p.kind && d.id != p.id && jaccard(&cards(d), &cards(p)) >= ALIKE);
    out.extend(others.into_iter().filter(alike));
    out
}

/// `Conflicts.candidates(draft, stored)`: at most [`MOST`].
#[must_use]
pub fn candidates<'a>(draft: &Draft, stored: &'a Playbook) -> Vec<&'a Play> {
    let mut out = all(draft, stored);
    out.truncate(MOST);
    out
}

/// `Conflicts.omitted(draft, stored)`: how many that leaves out, which the brief says.
#[must_use]
pub fn omitted(draft: &Draft, stored: &Playbook) -> usize {
    all(draft, stored).len().saturating_sub(MOST)
}

/// `Conflicts.isCorrection(p)`: a WRONG mark's words kept as the person's own entry.
#[must_use]
pub fn is_correction(p: &Play) -> bool {
    p.sources.iter().any(|s| s.note.starts_with(CORRECTION))
}

fn cards(p: &Play) -> Vec<String> {
    distinct(p.all_cards().iter().map(|c| kotlin::lowercase(c)))
}

/// `Conflicts.jaccard(a, b)`, of two sets.
#[must_use]
pub fn jaccard(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 0.0;
    }
    let both = a.iter().filter(|c| b.contains(c)).count();
    count(both) / count(a.len() + b.len() - both)
}
