//! `core/shootout/teach/Agreement.kt`: whether two judges agree on a hand, the range counted from it, and which pairs
//! count.

use super::example_bank::Situation;
use crate::shootout::at_least;
use crate::shootout::math::logistic::Normal;
use crate::shootout::model::trial::Answer;
use crate::shootout::store::shootout_log::{AI, AiVerdict, COMPARE, PERSON, StoredTrial};

/// `TeachModes.CALIBRATION`.
pub const CALIBRATION: &str = "calibration";
/// `TeachModes.EXAM`.
pub const EXAM: &str = "exam";
/// `TeachModes.APPRENTICE`.
pub const APPRENTICE: &str = "apprentice";
/// `TeachModes.SUPERVISED`.
pub const SUPERVISED: &str = "supervised";
/// `TeachModes.SOLO`.
pub const SOLO: &str = "solo";
/// `TeachModes.AUDIT`.
pub const AUDIT: &str = "audit";

/// `Range`: of a share, lower to upper.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    /// Lower.
    pub lower: f64,
    /// Upper.
    pub upper: f64,
}

/// `Agreement.agrees(a, b)`: within one band of each other.
#[must_use]
pub fn agrees(a: Answer, b: Answer) -> bool {
    a.ordinal().abs_diff(b.ordinal()) <= 1
}

/// The five-point answer of that name.
pub(crate) fn answer_named(name: Option<&str>) -> Option<Answer> {
    name.and_then(|n| Answer::ENTRIES.into_iter().find(|a| a.name() == n))
}

/// `Agreement.agrees(person, answer, prefer)`: none when either said nothing of the trial's kind.
#[must_use]
pub fn agrees_with(person: &StoredTrial, answer: Option<&str>, prefer: Option<&str>) -> Option<bool> {
    if person.kind == COMPARE {
        return person.prefer.as_deref().zip(prefer).map(|(mine, theirs)| mine == theirs);
    }
    let mine = answer_named(person.answer.as_deref())?;
    answer_named(answer).map(|theirs| agrees(mine, theirs))
}

/// `Agreement.wilson(k, n, z)`: of `k` agreements in `n`, either a fraction; the whole of 0 to 1 with none. Kotlin's
/// default is the 80 % range.
#[must_use]
pub fn wilson(k: f64, n: f64, z: f64) -> Range {
    if n <= 0.0 {
        return Range { lower: 0.0, upper: 1.0 };
    }
    let p = (k / n).clamp(0.0, 1.0);
    let z2 = z * z;
    let denominator = 1.0 + z2 / n;
    let centre = (p + z2 / (2.0 * n)) / denominator;
    let half = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt() / denominator;
    let upper = centre + half;
    Range { lower: at_least(centre - half, 0.0), upper: if upper > 1.0 { 1.0 } else { upper } }
}

/// [`wilson`] at 80 %, whose bottom is a one-sided 90 % bound.
#[must_use]
pub fn wilson80(k: f64, n: f64) -> Range {
    wilson(k, n, Normal::Z80)
}

/// `JudgedPair`: one hand both the person and Ai answered.
#[derive(Debug, Clone, PartialEq)]
pub struct JudgedPair {
    /// The person's trial.
    pub person: StoredTrial,
    /// Ai's own, or none for a verdict an old log kept on the person's.
    pub ai_trial: Option<StoredTrial>,
    /// What Ai said, and what it had been shown.
    pub verdict: AiVerdict,
    /// Within one step.
    pub agrees: bool,
    /// Ai was never shown the person's answer to this hand, nor anything said after it.
    pub held_out: bool,
    /// The kind of hand.
    pub kind: Option<String>,
}

impl JudgedPair {
    /// `seen`: the person had seen Ai's answer first.
    #[must_use]
    pub fn seen(&self) -> bool {
        self.person.saw_ai
    }

    /// `sure`.
    #[must_use]
    pub fn sure(&self) -> Option<f64> {
        self.verdict.sure
    }

    /// `at`: when the person answered.
    #[must_use]
    pub fn at(&self) -> i64 {
        self.person.at
    }

    /// `counts`: toward the confidence score.
    #[must_use]
    pub fn counts(&self) -> bool {
        self.held_out && !self.seen()
    }

    /// `same`: both gave exactly the same answer.
    #[must_use]
    pub fn same(&self) -> bool {
        let own = self.ai_trial.as_ref();
        if self.person.kind == COMPARE {
            self.person.prefer.as_ref() == own.and_then(|t| t.prefer.as_ref()).or(self.verdict.prefer.as_ref())
        } else {
            self.person.answer.as_ref() == own.and_then(|t| t.answer.as_ref()).or(self.verdict.answer.as_ref())
        }
    }

    /// `all(trials, kindOf)`: every pair, in the order the person answered.
    #[must_use]
    pub fn all(trials: &[StoredTrial], kind_of: &dyn Fn(&StoredTrial) -> Option<String>) -> Vec<Self> {
        let mut out = Vec::new();
        for t in trials {
            if t.judge == AI {
                let Some(person) = t.of.as_deref().and_then(|id| by_id(trials, id)).filter(|p| p.judge == PERSON)
                else {
                    continue;
                };
                let verdict = t.ai.clone().unwrap_or_else(|| AiVerdict {
                    answer: t.answer.clone(),
                    prefer: t.prefer.clone(),
                    ..AiVerdict::default()
                });
                let answer = t.answer.as_deref().or(verdict.answer.as_deref());
                let prefer = t.prefer.as_deref().or(verdict.prefer.as_deref());
                let Some(agrees) = agrees_with(person, answer, prefer) else { continue };
                out.push(Self {
                    agrees,
                    held_out: held_out(person, &verdict, trials),
                    kind: verdict.kind.clone().or_else(|| kind_of(person)),
                    person: person.clone(),
                    ai_trial: Some(t.clone()),
                    verdict,
                });
            } else if let Some(verdict) = &t.ai
                && let Some(agrees) = agrees_with(t, verdict.answer.as_deref(), verdict.prefer.as_deref())
            {
                out.push(Self {
                    person: t.clone(),
                    ai_trial: None,
                    verdict: verdict.clone(),
                    agrees,
                    held_out: false,
                    kind: verdict.kind.clone().or_else(|| kind_of(t)),
                });
            }
        }
        out.sort_by_key(Self::at);
        out
    }
}

/// `associateBy { it.id }`'s trial: the last with that id.
fn by_id<'t>(trials: &'t [StoredTrial], id: &str) -> Option<&'t StoredTrial> {
    trials.iter().rev().find(|t| t.id == id)
}

/// `JudgedPair.heldOut(person, verdict, byId)`: Ai answered from what it had before the person did, was not shown this
/// hand's answer nor an earlier one to the very same hand, and its rubric had last changed before.
#[must_use]
pub fn held_out(person: &StoredTrial, verdict: &AiVerdict, trials: &[StoredTrial]) -> bool {
    if verdict.asked.is_none() || verdict.examples.contains(&person.id) {
        return false;
    }
    if verdict.rubric.is_some() && verdict.rubric_at.is_some_and(|at| at >= person.at) {
        return false;
    }
    let shown: Vec<&StoredTrial> = verdict.examples.iter().filter_map(|id| by_id(trials, id)).collect();
    if shown.iter().any(|t| t.at >= person.at) {
        return false;
    }
    let Some(here) = Situation::of(person) else { return true };
    !shown.iter().any(|t| Situation::of(t).is_some_and(|s| here.same(&s)))
}
