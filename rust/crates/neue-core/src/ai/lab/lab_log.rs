//! `core/ai/lab/LabLog.kt`: the lab's log ([`LabEvent`]), which variant the shipped harness should become
//! ([`VariantDecision`]), and a trial's chapter kept in the guide ([`LabKept`]): a line each, append-only, a line that does
//! not read skipped.
//!
//! Parity lane: `harness-lab`.

use super::lab_reading::Reading;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `line(…)` of each of the three.
///
/// # Errors
///
/// None in practice: nothing in a line is a number JSON cannot hold.
pub fn line<T: Typed>(one: &T) -> Result<String, Failure> {
    kotlinx::encode(one, &JSON)
}

/// `read(text)` of each of the three: every line that reads.
#[must_use]
pub fn read<T: Typed>(text: Option<&str>) -> Vec<T> {
    let lines = kotlin::lines(text.unwrap_or_default());
    lines.into_iter().filter(|l| !kotlin::is_blank(l)).filter_map(|l| kotlinx::decode(l, &JSON).ok()).collect()
}

kotlinx_class! {
    /// `LabEvent`: a line of `lab/log.jsonl`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LabEvent {
        /// When.
        "at" => pub at: i64,
        /// made, started, ended, refused, judged, picked, decided, void.
        "kind" => pub kind: String,
        /// The trial.
        "trial" => pub trial: String = String::new(),
        /// The run.
        "run" => pub run: String = String::new(),
        /// What happened.
        "words" => pub words: String = String::new(),
    }
}

kotlinx_class! {
    /// `VariantDecision`: a line of `lab/decisions.jsonl`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct VariantDecision {
        /// When.
        "at" => pub at: i64,
        /// The variant.
        "variant" => pub variant: String,
        /// adopt, reject, revert.
        "decision" => pub decision: String,
        /// The trial whose numbers it rests on.
        "trial" => pub trial: String,
        /// What it rests on, in a line.
        "evidence" => pub evidence: String,
        /// Who wrote it down.
        "by" => pub by: String,
        /// kai chose this variant's books in the trial.
        "kaiPicked" => pub kai_picked: bool = false,
    }
}

/// `VariantDecision.ADOPT`.
pub const ADOPT: &str = "adopt";
/// `VariantDecision.REJECT`.
pub const REJECT: &str = "reject";
/// `VariantDecision.REVERT`.
pub const REVERT: &str = "revert";
const THIRTY_DAYS: i64 = 30 * 24 * 3600 * 1000;

/// `VariantDecision.refusal(d, log, reading, trialMade)`: why `d` may not be written after `log`, or none.
#[must_use]
pub fn refusal(
    d: &VariantDecision,
    log: &[VariantDecision],
    reading: Option<&Reading>,
    trial_made: Option<i64>,
) -> Option<String> {
    if ![ADOPT, REJECT, REVERT].contains(&d.decision.as_str()) {
        return Some("decision: adopt, reject or revert.".to_string());
    }
    if kotlin::is_blank(&d.evidence) {
        return Some("evidence: the reading's numbers and the owner's pick, in a line.".to_string());
    }
    let Some(r) = reading else {
        return Some(format!("The trial {} has no reading yet: a decision rests on a named trial's numbers.", d.trial));
    };
    if d.variant != r.arm_a && d.variant != r.arm_b {
        return Some(format!("{} is not an arm of {}.", d.variant, d.trial));
    }
    if d.decision == ADOPT {
        let (mine, theirs) = if d.variant == r.arm_b { (r.kai_b, r.kai_a) } else { (r.kai_a, r.kai_b) };
        if !d.kai_picked || mine <= theirs {
            return Some(format!(
                "Adopting needs the owner's own pick: the owner chose {}'s book {mine} times and the other's {theirs}.",
                d.variant
            ));
        }
    }
    let of_variant = || log.iter().rev().filter(|x| x.variant == d.variant);
    let last = of_variant().find(|x| x.decision != REJECT);
    if d.decision == REVERT {
        let Some(adopted) = of_variant().find(|x| x.decision == ADOPT) else {
            return Some(format!("{} was never adopted.", d.variant));
        };
        if trial_made.is_none_or(|made| made <= adopted.at) {
            return Some("A revert needs new evidence: a trial made after the adoption it undoes (A3).".to_string());
        }
    }
    let twice = of_variant().any(|x| x.decision == d.decision && d.at.wrapping_sub(x.at) < THIRTY_DAYS);
    if twice && d.by != "kai" {
        return Some(format!("The same decision on {} within thirty days goes to the owner (A3).", d.variant));
    }
    (d.decision == ADOPT && last.is_some_and(|l| l.decision == ADOPT))
        .then(|| format!("{} is already adopted.", d.variant))
}

kotlinx_class! {
    /// `LabKept`: a line of `lab/kept.jsonl`: the guide's chapter as it was and as kept, both as the book's own JSON.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LabKept {
        /// The trial.
        "trial" => pub trial: String,
        /// The run.
        "run" => pub run: String,
        /// The chapter's title.
        "title" => pub title: String,
        /// The chapter in the guide.
        "chapterId" => pub chapter_id: String,
        /// The chapter as it was; none for a new one.
        "before" => pub before: Option<String> = None,
        /// The chapter as kept.
        "after" => pub after: String,
        /// When.
        "at" => pub at: i64,
        /// When it was undone; 0 when it was not.
        "undone" => pub undone: i64 = 0,
    }
}

/// `LabKept.standing(all, trial, run, title)`: the last word on a chapter of a run: kept and not undone, or none.
#[must_use]
pub fn standing<'a>(all: &'a [LabKept], trial: &str, run: &str, title: &str) -> Option<&'a LabKept> {
    all.iter().rev().find(|k| k.trial == trial && k.run == run && k.title == title).filter(|k| k.undone == 0)
}
