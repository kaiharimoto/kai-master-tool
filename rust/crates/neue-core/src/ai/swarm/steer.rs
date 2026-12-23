//! `core/ai/swarm/Steer.kt`: the person's steer marks, signed on the phone and applied by the desk: a mark moves where work
//! goes, never a rating. Its pull halves each cycle; ENOUGH holds until lifted; a WRONG's words are the person's own entry.
//!
//! Parity lane: `swarm-campaign`.

use super::campaign_log::{CampaignEntry, kinds};
use crate::ai::playbook::playbook::{Confidence, Kind, Source};
use crate::ai::playbook::playbook_edits::Draft;
use crate::ai::{distinct, take};
use crate::kotlin;

/// `Steer.PRIORITY`.
pub const PRIORITY: &str = "PRIORITY";
/// `Steer.DEEPER`.
pub const DEEPER: &str = "DEEPER";
/// `Steer.QUESTION`.
pub const QUESTION: &str = "QUESTION";
/// `Steer.WRONG`.
pub const WRONG: &str = "WRONG";
/// `Steer.ENOUGH`.
pub const ENOUGH: &str = "ENOUGH";
/// `Steer.LIFT`.
pub const LIFT: &str = "LIFT";

/// `Steer.Mark`: one mark as the log keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// Its number in the log.
    pub n: i32,
    /// What it is on.
    pub target: String,
    /// Which.
    pub mark: String,
    /// The person's words.
    pub words: String,
    /// The cycle it was made in.
    pub cycle: i32,
    /// When.
    pub at: i64,
}

/// `Steer.gain(mark)`: what a fresh mark multiplies its target's gain by.
#[must_use]
pub fn gain(mark: &str) -> f64 {
    match mark {
        PRIORITY => 4.0,
        DEEPER => 3.0,
        QUESTION => 2.0,
        ENOUGH => 0.0,
        _ => 1.0,
    }
}

/// `Steer.marks(log)`: each target's latest mark, a lifted one none.
#[must_use]
pub fn marks(log: &[CampaignEntry]) -> Vec<Mark> {
    let mut steers: Vec<&CampaignEntry> = log.iter().filter(|e| e.kind == kinds::STEER).collect();
    steers.sort_by_key(|e| e.n);
    let mut latest: Vec<&CampaignEntry> = Vec::new();
    for e in steers {
        match latest.iter_mut().find(|m| m.target == e.target) {
            Some(was) => *was = e,
            None => latest.push(e),
        }
    }
    let mark = |e: &CampaignEntry| Mark {
        n: e.n,
        target: e.target.clone(),
        mark: e.part.clone(),
        words: e.why.clone(),
        cycle: e.cycle,
        at: e.at,
    };
    latest.into_iter().map(mark).filter(|m| m.mark != LIFT).collect()
}

/// `Steer.multiplier(marks, target, cycle)`.
#[must_use]
pub fn multiplier(marks: &[Mark], target: &str, cycle: i32) -> f64 {
    let Some(m) = marks.iter().rev().find(|m| m.target == target) else { return 1.0 };
    if m.mark == ENOUGH {
        return 0.0;
    }
    let mut pull = gain(&m.mark) - 1.0;
    let mut age = cycle.wrapping_sub(m.cycle);
    // Halved to nothing long before a stored cycle's distance is counted down.
    while age > 0 && pull > 0.0 {
        pull /= 2.0;
        age -= 1;
    }
    1.0 + pull
}

/// `Steer.recheckFirst(marks)`: the targets checked again first.
#[must_use]
pub fn recheck_first(marks: &[Mark]) -> Vec<String> {
    marks.iter().filter(|m| m.mark == WRONG).map(|m| m.target.clone()).collect()
}

/// `Steer.wrongLines(marks, linesOf)`: each WRONG's lines not checked since it was made; `lines_of` names a target's lines
/// with when each was last checked.
#[must_use]
pub fn wrong_lines(marks: &[Mark], lines_of: &dyn Fn(&str) -> Vec<(String, i64)>) -> Vec<String> {
    let wrong = marks.iter().filter(|m| m.mark == WRONG);
    distinct(wrong.flat_map(|m| lines_of(&m.target).into_iter().filter(|(_, at)| *at < m.at).map(|(line, _)| line)))
}

/// `Steer.correction(words, target, steer, day)`: a WRONG's words as the person's own entry, never reworded.
#[must_use]
pub fn correction(words: &str, target: &str, steer: i32, day: &str) -> Draft {
    Draft {
        kind: Some(Kind::Principle),
        title: Some(format!("Your correction on {}, {day} (mark {steer})", take(target, 80))),
        body: Some(kotlin::trim(words).to_string()),
        sources: Some(vec![Source { ref_: format!("the person, {day}"), note: format!("steer:{steer}") }]),
        confidence: Some(Confidence::Stated),
        ..Draft::default()
    }
}
