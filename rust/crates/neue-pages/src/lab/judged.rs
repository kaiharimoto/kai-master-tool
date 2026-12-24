//! Who reads a trial's books, and what they say: the blind judge, Claude at the desk, and the person's own pick.

use neue_core::ai::lab::guide_measures::{Deck, GuideMeasures};
use neue_core::ai::lab::lab_desk::SEEN;
use neue_core::ai::lab::lab_judge::{self, API, OPERATOR, OperatorVerdict, Pick, WHY_MAX};
use neue_core::ai::lab::lab_log::{self, VariantDecision};
use neue_core::ai::lab::lab_reading::{self, ByPair, JudgeInput, Reading, Said};
use neue_core::ai::lab::lab_trial::{LabPaths, RunRecord, TrialPlan};

use super::Labs;
use super::files::{Files, run_name, verdicts_path};
use super::run::{own_of, write_reading};
use crate::tools::units;

type Measured = Vec<(RunRecord, GuideMeasures)>;

/// `armOf(runs, run)`: the arm of the run whose folder is `run` ("03-arm").
fn arm_of(runs: &Measured, run: &str) -> String {
    let made = runs.iter().find(|(r, _)| run_name(r) == run).map(|(r, _)| r.arm.clone());
    made.unwrap_or_else(|| run.split_once('-').map_or(run, |(_, arm)| arm).to_string())
}

/// `judgeInputs(…)`: the API judge's readings, weak on the writer's own connection, and Claude's at the desk.
fn judges(files: &Files, trial: &str, runs: &Measured) -> Vec<JudgeInput> {
    let mut out = Vec::new();
    let api: Vec<_> = files.judged(trial).into_iter().filter(|j| j.judge == API).collect();
    if !api.is_empty() {
        let mut said = JudgeInput {
            judge: API.into(),
            weak: api.iter().any(|j| j.weak),
            teaches: ByPair::new(),
            reads: ByPair::new(),
        };
        for j in api {
            put(&mut said.teaches, j.pair, (j.first, j.second));
            if !j.reads_first.is_empty() {
                put(&mut said.reads, j.pair, (j.reads_first, j.reads_second));
            }
        }
        out.push(said);
    }
    let desk = files.verdicts(trial);
    if !desk.is_empty() {
        let arm = |run: &str| arm_of(runs, run);
        out.push(JudgeInput {
            judge: OPERATOR.into(),
            weak: false,
            teaches: lab_judge::operator_read(&desk, &arm, &|v| v.teaches.clone()),
            reads: lab_judge::operator_read(&desk, &arm, &|v| v.reads.clone()),
        });
    }
    out
}

/// A map's put: the last said of a pair counts, in the first one's place.
fn put<T>(all: &mut Vec<(i32, T)>, pair: i32, said: T) {
    match all.iter_mut().find(|(k, _)| *k == pair) {
        Some((_, had)) => *had = said,
        None => all.push((pair, said)),
    }
}

/// `reading(trial)`.
pub(super) fn reading_of(files: &Files, plan: &TrialPlan) -> Option<Reading> {
    let [a, b] = &plan.arms[..] else { return None };
    let runs: Measured = files.runs(&plan.id).into_iter().filter_map(|(r, m)| Some((r, m?))).collect();
    let mut said = Said { judges: judges(files, &plan.id, &runs), ..Said::default() };
    for p in files.picks(&plan.id) {
        if let Some(run) = &p.chosen {
            put(&mut said.picks, p.pair, arm_of(&runs, run));
        }
        if let Some(run) = &p.reads {
            put(&mut said.reads, p.pair, arm_of(&runs, run));
        }
    }
    Some(lab_reading::read(&plan.id, a, b, &runs, &said))
}

/// A pair whose runs both count: its number, and the two in the arms' order.
type Pair = (i32, RunRecord, RunRecord);

/// The pairs of `plan` that can be read, in order.
fn pairs(files: &Files, plan: &TrialPlan) -> Vec<Pair> {
    let [one, two] = &plan.arms[..] else { return Vec::new() };
    let runs: Vec<RunRecord> = files.runs(&plan.id).into_iter().map(|(r, _)| r).filter(RunRecord::counts).collect();
    let mut all: Vec<i32> = runs.iter().map(|r| r.pair).collect();
    all.sort_unstable();
    all.dedup();
    let of = |pair: i32, arm: &str| runs.iter().find(|r| r.pair == pair && r.arm == arm).cloned();
    all.into_iter().filter_map(|k| Some((k, of(k, one)?, of(k, two)?))).collect()
}

/// `toPick(trial)`.
pub(super) fn to_pick(files: &Files, plan: &TrialPlan) -> Vec<Pick> {
    let picked: Vec<i32> = files.picks(&plan.id).iter().filter(|p| p.chosen.is_some()).map(|p| p.pair).collect();
    let pick = |(pair, a, b): Pair| {
        let first = lab_judge::first_of(plan.seed.wrapping_add(1), pair, &plan.arms) == a.arm;
        let (left, right) = if first { (a, b) } else { (b, a) };
        let (left, right) = (run_name(&left), run_name(&right));
        Pick { pair, left, right, chosen: None, why: String::new(), at: 0, reads: None }
    };
    pairs(files, plan).into_iter().filter(|(k, ..)| !picked.contains(k)).map(pick).collect()
}

/// `Labs.OperatorAsk`: a pair's two books as words, Left and Right, which arm is which withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorAsk {
    /// The pair.
    pub pair: i32,
    /// Its first reading or its second, the sides changed.
    pub ask: i32,
    /// The one book.
    pub left: String,
    /// The other.
    pub right: String,
    /// The deck they are about.
    pub deck: Deck,
}

impl Labs {
    /// `seen(trial)`: Claude at the desk has read its measures: its blind judging of it is over.
    pub fn seen(&self, trial: &str) {
        let Some(bench) = &self.bench else { return };
        if !bench.files.events().iter().any(|e| e.kind == SEEN && e.trial == trial) {
            bench.log(SEEN, trial, "", "Claude at the desk read the measures");
        }
    }

    /// `operatorNext(trial)`: the next reading owed by Claude at the desk; none when every counted pair has both.
    #[must_use]
    pub fn operator_next(&self, trial: &str) -> Option<OperatorAsk> {
        let files = &self.bench.as_ref()?.files;
        let (plan, snap) = (files.trial(trial)?, files.snapshot(trial)?);
        let done: Vec<(i32, i32)> = files.verdicts(trial).iter().map(|v| (v.pair, v.ask)).collect();
        let said = |run: &str| files.book(trial, run).map(|book| lab_judge::text(&own_of(&snap, &book)));
        for (pair, a, b) in pairs(files, &plan) {
            for ask in [1, 2].into_iter().filter(|ask| !done.contains(&(pair, *ask))) {
                let (left, right) = lab_judge::operator_sides(plan.seed, pair, ask, &run_name(&a), &run_name(&b));
                if let (Some(left), Some(right)) = (said(&left), said(&right)) {
                    return Some(OperatorAsk { pair, ask, left, right, deck: snap.deck() });
                }
            }
        }
        None
    }

    /// `operatorVerdict(…)`: Claude's verdict on `pair`'s `ask`: which teaches and which reads better, "left", "right" or
    /// "tie". Kept once and never changed; then, and never before, the arms that wrote the Left and the Right.
    ///
    /// # Errors
    ///
    /// Why it is not kept.
    pub fn operator_verdict(
        &self,
        trial: &str,
        (pair, ask): (i32, i32),
        (teaches, reads): (&str, &str),
        why: &str,
    ) -> Result<(String, String), String> {
        let bench = self.bench()?;
        let files = &bench.files;
        let plan = files.trial(trial).ok_or_else(|| format!("No trial {trial}."))?;
        if ![1, 2].contains(&ask) {
            return Err("ask is 1 or 2.".into());
        }
        if [teaches, reads].iter().any(|said| !["left", "right", "tie"].contains(said)) {
            return Err("teaches and reads are each left, right or tie.".into());
        }
        let mut all = files.verdicts(trial);
        if all.iter().any(|v| v.pair == pair && v.ask == ask) {
            return Err(format!("Pair {pair}'s reading {ask} is kept already: a verdict never changes."));
        }
        let runs = files.runs(trial);
        let of = |arm: &str| {
            let run = runs.iter().map(|(r, _)| r).find(|r| r.counts() && r.pair == pair && r.arm == arm);
            run.map(run_name).ok_or_else(|| format!("Pair {pair} has no counted run of {arm}."))
        };
        let [one, two] = &plan.arms[..] else { return Err(format!("No trial {trial}.")) };
        let (left, right) = lab_judge::operator_sides(plan.seed, pair, ask, &of(one)?, &of(two)?);
        let arm = |run: &String| run.split_once('-').map_or(run.as_str(), |(_, arm)| arm).to_string();
        let arms = (arm(&left), arm(&right));
        all.push(OperatorVerdict {
            pair,
            ask,
            left,
            right,
            teaches: teaches.into(),
            reads: reads.into(),
            why: units(why, WHY_MAX),
            at: bench.now(),
        });
        files.keep(&verdicts_path(trial), &all)?;
        bench.log("judged", trial, &format!("pair {pair}"), &format!("Claude at the desk, reading {ask}"));
        write_reading(&bench, &plan);
        Ok(arms)
    }

    /// `toPick(trial)`: the pairs the person has to pick, each with its two runs on the sides the trial's seed gives.
    #[must_use]
    pub fn to_pick(&self, trial: &str) -> Vec<Pick> {
        let Some(files) = self.bench.as_ref().map(|b| &b.files) else { return Vec::new() };
        files.trial(trial).map(|plan| to_pick(files, &plan)).unwrap_or_default()
    }

    /// `pick(trial, p)`: the person's choice on a pair: the run chosen, or none for "not now", and a word why. From their own
    /// tap alone: never Claude's, never Ai's.
    ///
    /// # Errors
    ///
    /// Why it could not be written.
    pub fn pick(&self, trial: &str, p: &Pick) -> Result<(), String> {
        let bench = self.bench()?;
        let mut all = bench.files.picks_to_change(trial).ok_or("What was picked before does not read.")?;
        all.retain(|had| had.pair != p.pair);
        all.push(Pick { at: bench.now(), ..p.clone() });
        all.sort_by_key(|p| p.pair);
        bench.files.keep(&LabPaths::picks(trial), &all)?;
        let words = if p.chosen.is_none() { "not now" } else { "a book chosen" };
        bench.log("picked", trial, &format!("pair {}", p.pair), words);
        if let Some(plan) = bench.files.trial(trial) {
            write_reading(&bench, &plan);
        }
        Ok(())
    }

    /// `decide(d)`: a decision on a variant written down: on a trial with a reading, the person's pick counted from their
    /// picks and never typed.
    ///
    /// # Errors
    ///
    /// Why it is not.
    pub fn decide(&self, d: &VariantDecision) -> Result<(), String> {
        let bench = self.bench()?;
        let reading = self.reading(&d.trial);
        let picked =
            reading.as_ref().is_some_and(|r| if d.variant == r.arm_b { r.kai_b > r.kai_a } else { r.kai_a > r.kai_b });
        let made = VariantDecision { at: bench.now(), kai_picked: picked, ..d.clone() };
        let trial = bench.files.trial(&d.trial).map(|t| t.created);
        if let Some(why) = lab_log::refusal(&made, &bench.files.decisions(), reading.as_ref(), trial) {
            return Err(why);
        }
        bench.files.append(LabPaths::DECISIONS, &lab_log::line(&made).map_err(|why| why.what)?)?;
        bench.log("decided", &d.trial, "", &format!("{} {}: {}", d.decision, d.variant, d.evidence));
        Ok(())
    }
}
