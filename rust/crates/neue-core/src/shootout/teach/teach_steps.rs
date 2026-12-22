//! `core/shootout/teach/TeachSteps.kt`: when the teaching controls appear, and teaching as four numbered steps, each
//! read from the trials and the gate's state alone.

use super::agreement::{APPRENTICE, CALIBRATION, EXAM, SUPERVISED, agrees_with};
use super::calibration_set;
use super::trust::{self, TrustState};
use crate::shootout::bench::deck_bench::Bench;
use crate::shootout::bench::{shootout_trust_words, shootout_words};
use crate::shootout::store::shootout_log::{AI, COMPARE, PERSON, ShootoutLog, StoredTrial};

/// `TeachGate.HANDS`: judged for a deck before teaching Ai is offered.
pub const HANDS: usize = 30;

/// `TeachGate.Tally`: what a deck's store says about teaching.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    /// The person's hands judged.
    pub hands: usize,
    /// Ai has been taught at all.
    pub taught: bool,
}

impl Tally {
    /// `+`.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self { hands: self.hands + other.hands, taught: self.taught || other.taught }
    }
}

/// `TeachGate.tally(log)`.
#[must_use]
pub fn tally(log: &ShootoutLog) -> Tally {
    Tally { hands: log.trials.iter().filter(|t| t.judge == PERSON).count(), taught: taught(log) }
}

/// `TeachGate.taught(log)`.
#[must_use]
pub fn taught(log: &ShootoutLog) -> bool {
    log.trust.is_some() || log.trials.iter().any(|t| t.judge == AI || t.mode.is_some() || t.ai.is_some())
}

/// `TeachGate.shown(tally, rubric)`.
#[must_use]
pub fn shown(tally: Tally, rubric: bool) -> bool {
    tally.taught || rubric || tally.hands >= HANDS
}

/// `TeachGate.toGo(tally)`.
#[must_use]
pub fn to_go(tally: Tally) -> usize {
    HANDS.saturating_sub(tally.hands)
}

/// `TeachGate.line(tally, ai)`: the one line while the controls are hidden.
#[must_use]
pub fn line(tally: Tally, ai: &str) -> String {
    if tally.hands == 0 {
        format!("After your first session you can teach {ai} to judge with you.")
    } else {
        format!("{} more and you can teach {ai} to judge with you.", shootout_words::hands(to_go(tally)))
    }
}

/// `StepState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepState {
    /// Not started.
    NotStarted,
    /// In progress.
    InProgress,
    /// Done.
    Done,
}

impl StepState {
    /// `TeachSteps.status(state)`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::NotStarted => "Not started",
            Self::InProgress => "In progress",
            Self::Done => "Done",
        }
    }
}

/// `TeachAction`: what moving a step on does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeachAction {
    /// A calibration set.
    Calibration,
    /// Ai's exam on it.
    Exam,
    /// An apprentice session.
    Apprentice,
    /// A supervised one.
    Supervised,
    /// The trust panel.
    Trust,
}

impl TeachAction {
    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Calibration => "CALIBRATION",
            Self::Exam => "EXAM",
            Self::Apprentice => "APPRENTICE",
            Self::Supervised => "SUPERVISED",
            Self::Trust => "TRUST",
        }
    }
}

/// `TeachStep`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeachStep {
    /// 1 to 4.
    pub number: i32,
    /// Its name.
    pub name: String,
    /// Where it stands.
    pub state: StepState,
    /// That in a word.
    pub status: String,
    /// The counts behind it.
    pub words: String,
    /// What moves it on.
    pub action: TeachAction,
    /// That in words, for its button.
    pub label: String,
}

/// `TeachProgress`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeachProgress {
    /// The four steps, in order.
    pub steps: Vec<TeachStep>,
}

impl TeachProgress {
    /// `next`: the first not done.
    #[must_use]
    pub fn next(&self) -> Option<&TeachStep> {
        self.steps.iter().find(|s| s.state != StepState::Done)
    }
}

/// `TeachSteps.APPRENTICE_HANDS`.
pub const APPRENTICE_HANDS: usize = 40;
/// `TeachSteps.SUPERVISED_HANDS`.
pub const SUPERVISED_HANDS: usize = 20;

/// `TeachSteps.of(bench, log, ai)`.
#[must_use]
pub fn of(bench: &Bench<'_>, log: &ShootoutLog, ai: &str) -> TeachProgress {
    let kind_of = |t: &StoredTrial| bench.kind_of_trial(t).map(super::hand_kinds::HandKind::key);
    let state = trust::read(&log.trials, log.trusted(), bench.alone(), Some(&bench.print), &kind_of);
    read(log, &state, Some(&bench.print), ai)
}

/// `TeachSteps.read(log, state, print, ai)`.
#[must_use]
pub fn read(log: &ShootoutLog, state: &TrustState, print: Option<&str>, ai: &str) -> TeachProgress {
    let steps =
        vec![calibration(&log.trials, print, ai), apprentice(log, ai), supervised(&log.trials, ai), alone(state, ai)];
    TeachProgress { steps }
}

/// `TeachSteps.CalibrationRun`: one calibration set, and Ai's exam on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationRun {
    /// Its session.
    pub session: String,
    /// The person's hands in it.
    pub judged: usize,
    /// Ai's answers to them.
    pub examined: usize,
    /// The agreements.
    pub agreed: usize,
    /// When its last hand was judged.
    pub at: i64,
    /// The decks Ai answered on.
    pub print: Option<String>,
}

impl CalibrationRun {
    /// `examinedWhole`.
    #[must_use]
    pub fn examined_whole(&self) -> bool {
        self.judged > 0 && self.examined >= self.judged
    }
}

/// What Ai said to a trial: its own answer, else its verdict's.
fn said(a: &StoredTrial) -> (Option<&str>, Option<&str>) {
    let verdict = a.ai.as_ref();
    (
        a.answer.as_deref().or_else(|| verdict.and_then(|v| v.answer.as_deref())),
        a.prefer.as_deref().or_else(|| verdict.and_then(|v| v.prefer.as_deref())),
    )
}

/// `TeachSteps.calibrationRuns(trials)`: every set kept, oldest first.
#[must_use]
pub fn calibration_runs(trials: &[StoredTrial]) -> Vec<CalibrationRun> {
    let exam_of = |id: &str| {
        trials.iter().rev().find(|t| t.judge == AI && t.mode.as_deref() == Some(EXAM) && t.of.as_deref() == Some(id))
    };
    let mut sets: Vec<(&str, Vec<&StoredTrial>)> = Vec::new();
    for t in trials.iter().filter(|t| t.judge == PERSON && t.mode.as_deref() == Some(CALIBRATION)) {
        let session = t.session.as_deref().unwrap_or_default();
        match sets.iter_mut().find(|(s, _)| *s == session) {
            Some((_, set)) => set.push(t),
            None => sets.push((session, vec![t])),
        }
    }
    let mut out: Vec<CalibrationRun> = sets
        .into_iter()
        .map(|(session, set)| {
            let answers: Vec<(&StoredTrial, &StoredTrial)> =
                set.iter().filter_map(|p| exam_of(&p.id).map(|a| (*p, a))).collect();
            let agreed = answers.iter().filter(|(p, a)| {
                let (answer, prefer) = said(a);
                agrees_with(p, answer, prefer) == Some(true)
            });
            CalibrationRun {
                session: session.to_string(),
                judged: set.len(),
                examined: answers.len(),
                agreed: agreed.count(),
                at: set.iter().map(|t| t.at).max().unwrap_or(0),
                print: answers.iter().find_map(|(_, a)| a.ai.as_ref().and_then(|v| v.print.clone())),
            }
        })
        .collect();
    out.sort_by_key(|r| r.at);
    out
}

fn step(number: i32, name: &str, state: StepState, words: String, action: TeachAction, label: String) -> TeachStep {
    TeachStep { number, name: name.to_string(), state, status: state.words().to_string(), words, action, label }
}

/// A count of hands that begins a sentence.
fn hands(n: usize) -> String {
    shootout_words::hands(n)
}

fn calibration(trials: &[StoredTrial], print: Option<&str>, ai: &str) -> TeachStep {
    let runs = calibration_runs(trials);
    let done = runs.iter().rev().find(|r| r.examined_whole());
    let waiting = runs.iter().rev().find(|r| !r.examined_whole()).filter(|w| done.is_none_or(|done| w.at > done.at));
    let step = |state, words, action| step(1, "Calibration set", state, words, action, label(action, ai, waiting));
    if let Some(w) = waiting {
        let exam = if w.examined > 0 {
            format!("{ai}'s exam: {} of {}", w.examined, w.judged)
        } else {
            format!("{ai} has not sat its exam")
        };
        return step(StepState::InProgress, format!("{} judged · {exam}", hands(w.judged)), TeachAction::Exam);
    }
    let Some(done) = done else {
        let words = format!("{} hands you judge blind, then {ai} sits an exam on them", calibration_set::SIZE);
        return step(StepState::NotStarted, words, TeachAction::Calibration);
    };
    if print.is_some() && done.print.is_some() && done.print.as_deref() != print {
        let words = "The decks changed since the exam · a short set earns the kinds back".to_string();
        return step(StepState::InProgress, words, TeachAction::Calibration);
    }
    let words = format!("{ai} agreed {} of {} in its exam", done.agreed, done.examined);
    step(StepState::Done, words, TeachAction::Calibration)
}

fn apprentice(log: &ShootoutLog, ai: &str) -> TeachStep {
    let judged = log.trials.iter().filter(|t| t.judge == PERSON && t.mode.as_deref() == Some(APPRENTICE) && !t.saw_ai);
    let n = judged.count();
    let questions = match log.notes.iter().filter(|n| n.question.is_some()).count() {
        0 => "no questions yet".to_string(),
        1 => "1 question asked".to_string(),
        asked => format!("{asked} questions asked"),
    };
    let (state, words) = match n {
        0 => (StepState::NotStarted, format!("You judge; {ai} predicts silently and asks now and then")),
        n if n < APPRENTICE_HANDS => (StepState::InProgress, format!("{n} of {APPRENTICE_HANDS} hands · {questions}")),
        n => (StepState::Done, format!("{} · {questions}", hands(n))),
    };
    let action = TeachAction::Apprentice;
    step(2, "Apprentice", state, words, action, label(action, ai, None))
}

fn supervised(trials: &[StoredTrial], ai: &str) -> TeachStep {
    let mine: Vec<&StoredTrial> =
        trials.iter().filter(|t| t.judge == PERSON && t.mode.as_deref() == Some(SUPERVISED)).collect();
    let answer_to = |id: &str| trials.iter().rev().find(|t| t.judge == AI && t.of.as_deref() == Some(id));
    let took = mine
        .iter()
        .filter(|p| {
            let Some(a) = answer_to(&p.id) else { return false };
            let (answer, prefer) = said(a);
            let (own, theirs) =
                if p.kind == COMPARE { (p.prefer.as_deref(), prefer) } else { (p.answer.as_deref(), answer) };
            own.is_some() && own == theirs
        })
        .count();
    let (state, words) = match mine.len() {
        0 => (StepState::NotStarted, format!("{ai} judges first; you take its answer or correct it")),
        n if n < SUPERVISED_HANDS => {
            (StepState::InProgress, format!("{n} of {SUPERVISED_HANDS} hands · you took its answer on {took}"))
        }
        n => (StepState::Done, format!("{} · you took its answer on {took}", hands(n))),
    };
    let action = TeachAction::Supervised;
    step(3, "Supervised", state, words, action, label(action, ai, None))
}

fn alone(state: &TrustState, ai: &str) -> TeachStep {
    let total = state.kinds.len();
    let open = state.kinds.iter().filter(|k| k.open).count();
    let name = format!("{ai} judges alone");
    let step = |at, status: &str, words, action| TeachStep {
        status: status.to_string(),
        ..step(4, &name, at, words, action, label(action, ai, None))
    };
    if open > 0 && state.settings.solo {
        let judged = if state.solo > 0 { format!(" · {} judged alone", hands(state.solo)) } else { String::new() };
        return step(StepState::Done, "On", format!("{open} of {total} kinds of hand{judged}"), TeachAction::Trust);
    }
    if open > 0 {
        let words = format!("{open} of {total} kinds of hand earned · judging alone is off");
        return step(StepState::InProgress, "Off", words, TeachAction::Trust);
    }
    let need: i32 = state.kinds.iter().map(shootout_trust_words::sure_needed).sum();
    let why = if need > 0 {
        format!("needs at least {need} more hands it is sure of")
    } else {
        "its agreement is not yet over your bar".to_string()
    };
    if state.settings.solo {
        let words = format!("No kind of hand is earned now · {why}");
        step(StepState::InProgress, "Allowed", words, TeachAction::Apprentice)
    } else {
        let words = format!("No kind of hand earned yet · {why}");
        step(StepState::NotStarted, "Not yet", words, TeachAction::Apprentice)
    }
}

/// `TeachSteps.label(action, ai, waiting)`: `waiting` is a calibration set not yet examined whole.
#[must_use]
pub fn label(action: TeachAction, ai: &str, waiting: Option<&CalibrationRun>) -> String {
    match action {
        TeachAction::Calibration => "Begin the calibration set".to_string(),
        TeachAction::Exam if waiting.is_some_and(|w| w.examined > 0) => "Finish the exam".to_string(),
        TeachAction::Exam => "Start the exam".to_string(),
        TeachAction::Apprentice => "Begin an apprentice session".to_string(),
        TeachAction::Supervised => "Begin a supervised session".to_string(),
        TeachAction::Trust => format!("Let {ai} judge alone"),
    }
}
