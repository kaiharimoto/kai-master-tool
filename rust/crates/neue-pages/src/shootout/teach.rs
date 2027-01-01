//! Teaching Ai on Shootout, as far as it needs no model (`shootout/ShootoutTeaching.kt`): the calibration set a person judges
//! blind, the notes on a hand, the four steps read off the hands kept, how far Ai is trusted by the answers of its that are
//! kept, and the rubric. Its exam is asked by [`super::asks`],
//! and its judging beside the person and alone by [`super::judging`].

use neue_core::ai::providers::providers::{self, Wire};
use neue_core::kotlin::random::Random;
use neue_core::shootout::Thrown;
use neue_core::shootout::bench::deck_bench::Bench;
use neue_core::shootout::bench::shootout_run::ShootoutRun;
use neue_core::shootout::bench::shootout_trust::{self, TrustReport};
use neue_core::shootout::select::proposal::Proposal;
use neue_core::shootout::store::shootout_log::{AiVerdict, PERSON, StoredTrial, TrialNote, TrustSettings};
use neue_core::shootout::teach::agreement::{APPRENTICE, CALIBRATION, EXAM, JudgedPair, SUPERVISED};
use neue_core::shootout::teach::calibration_set::{self, SIZE};
use neue_core::shootout::teach::hand_kinds::HandKind;
use neue_core::shootout::teach::teach_steps::{self, TeachAction, TeachProgress};
use neue_core::shootout::teach::trust::{self, TrustState};

use super::{Shootouts, View, judging};
use crate::shell::{App, UNREACHED};

/// `ShootoutTeach.Mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Just the person.
    #[default]
    Judge,
    /// A fixed set of hands covering every kind, judged blind.
    Calibration,
    /// Ai predicts each hand silently, and may ask one question after the person's answer.
    Apprentice,
    /// Ai's answer is shown first, to be taken or corrected.
    Supervised,
}

impl Mode {
    /// What an answer given in it is kept with.
    pub(super) fn word(self) -> Option<&'static str> {
        match self {
            Mode::Judge => None,
            Mode::Calibration => Some(CALIBRATION),
            Mode::Apprentice => Some(APPRENTICE),
            Mode::Supervised => Some(SUPERVISED),
        }
    }
}

/// Ai's one question about the hand just answered, or a note of the person's own being written on it (`Ask`).
#[derive(Debug, Clone, PartialEq)]
pub struct NoteOn {
    /// The hand's id.
    pub trial: String,
    /// What Ai asks; none for a note of the person's own.
    pub question: Option<String>,
    /// What Ai said of the hand.
    pub ai_said: Option<String>,
    /// What the person did.
    pub you_said: Option<String>,
    /// The hand, as it was kept.
    pub shown: Option<StoredTrial>,
    /// The words.
    pub draft: String,
}

/// Ai's exam on a calibration set, as its kept answers have it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Exam {
    /// Hands of the set Ai answered.
    pub of: usize,
    /// Those it agreed with the person on, within a step.
    pub agreed: usize,
    /// The same for each kind of hand, the commonest first.
    pub by_kind: Vec<(String, usize, usize)>,
    /// Why there is none.
    pub problem: Option<String>,
    /// Ai is sitting it now: `done` of the `of` hands are answered, and `failed` could not be judged.
    pub running: bool,
    /// Hands asked about.
    pub done: usize,
    /// Those it gave no answer to.
    pub failed: usize,
    /// About how long the rest will take, in milliseconds, by the pace so far.
    pub left_ms: Option<i64>,
}

/// `ShootoutTeach`.
#[derive(Debug, Clone, Default)]
pub struct Teach {
    /// How the next session goes.
    pub mode: Mode,
    /// The calibration set, and which of its hands is on screen.
    set: Option<(Vec<Proposal>, usize)>,
    /// The hand last answered, for a note.
    pub last_answered: Option<String>,
    /// The note being written.
    pub note: Option<NoteOn>,
    /// The note just written is kept: said until the next answer.
    pub noted: bool,
    /// The four steps.
    pub progress: Option<TeachProgress>,
    /// The exam on show.
    pub exam: Option<Exam>,
    /// Why Ai could not judge the last hand, in words.
    pub trouble: Option<String>,
    /// Ai's answer to the hand on screen, in a supervised session.
    pub verdict: Option<AiVerdict>,
    /// Ai is judging the hand on screen, in a supervised session.
    pub judging: bool,
    /// Ai is judging a hand of a kind it has earned, before the person is shown one.
    pub routing: bool,
    /// The hands Ai took alone this session, and those it judged that went back to the person blind.
    pub solo: usize,
    /// The second of them.
    pub audits: usize,
    /// Hands since Ai's last question; none while it has asked none.
    pub(super) since_question: Option<i32>,
    /// What the gate stands at, as it was last read.
    pub(super) state: Option<TrustState>,
    /// How far Ai is trusted, once read.
    pub trust: Option<TrustReport>,
    /// The rubric, as its file has it.
    pub rubric: Option<String>,
}

/// The set a calibration session goes through, in the situations it deals: a short one where the deck changed since the last.
pub(super) fn set(run: &ShootoutRun<'_, '_>, now: i64) -> Result<Vec<Proposal>, Thrown> {
    let bench = run.bench;
    let trials = &run.log().trials;
    let kind = |t: &StoredTrial| bench.kind_of_trial(t).map(HandKind::key);
    let state = trust::read(trials, run.log().trusted(), bench.alone(), Some(&bench.print), &kind);
    let mut random = Random::new(now);
    let doubt = |p: &neue_core::shootout::select::proposal::Rate| run.predict(&Proposal::Rate(p.clone()), 0.0).sd;
    let strata = run.strata_in_play();
    let set = if state.kinds.iter().any(|k| k.stale) {
        calibration_set::short(bench, &mut random, &doubt, &strata)?
    } else {
        calibration_set::pick(bench, SIZE, &mut random, &doubt, &strata)?
    };
    Ok(set.into_iter().map(Proposal::Rate).collect())
}

/// What Ai's exam on the set answered in `session` came to (`examResult`).
pub(super) fn exam(bench: &Bench<'_>, trials: &[StoredTrial], session: &str) -> Exam {
    let kind = |t: &StoredTrial| bench.kind_of_trial(t).map(HandKind::key);
    let of_set = |p: &JudgedPair| p.person.session.as_deref() == Some(session) && p.person.judge == PERSON;
    let sat = |p: &JudgedPair| p.ai_trial.as_ref().is_some_and(|ai| ai.mode.as_deref() == Some(EXAM));
    let pairs: Vec<JudgedPair> = JudgedPair::all(trials, &kind).into_iter().filter(|p| of_set(p) && sat(p)).collect();
    let mut by_kind: Vec<(String, usize, usize)> = Vec::new();
    for pair in &pairs {
        let kind = pair.kind.clone().unwrap_or_else(|| "?".to_string());
        let at = by_kind.iter().position(|(k, ..)| *k == kind).unwrap_or_else(|| {
            by_kind.push((kind, 0, 0));
            by_kind.len() - 1
        });
        by_kind[at].1 += usize::from(pair.agrees);
        by_kind[at].2 += 1;
    }
    by_kind.sort_by_key(|(.., n)| std::cmp::Reverse(*n));
    Exam { of: pairs.len(), agreed: pairs.iter().filter(|p| p.agrees).count(), by_kind, ..Exam::default() }
}

/// What comes after a hand.
pub(super) enum After {
    /// The one that would teach the most.
    Chosen,
    /// The set's next.
    Set(Box<Proposal>),
    /// Nothing: it was the set's last.
    Done,
}

impl Teach {
    /// Whether Ai is sitting its exam, when nothing else begins.
    pub fn exam_running(&self) -> bool {
        self.exam.as_ref().is_some_and(|exam| exam.running)
    }

    /// The calibration set put away: it is judged, or its exam begins.
    pub(super) fn let_go_of_set(&mut self) {
        self.set = None;
    }

    /// The set's hand on screen, from 1, and how many it has.
    pub fn place(&self) -> Option<(usize, usize)> {
        self.set.as_ref().map(|(set, at)| ((at + 1).min(set.len()), set.len()))
    }

    /// The set as it stands with `at` of its hands judged, for a picture.
    pub fn stage(&mut self, set: Vec<Proposal>, at: usize) {
        self.set = Some((set, at));
    }

    pub(super) fn begin(&mut self, set: Option<Vec<Proposal>>) {
        self.set = set.map(|set| (set, 0));
        (self.last_answered, self.note, self.trouble, self.since_question) = (None, None, None, None);
        (self.solo, self.audits, self.noted) = (0, 0, false);
    }

    /// What comes after the hand on screen.
    pub(super) fn after(&self) -> After {
        self.set.as_ref().map_or(After::Chosen, |(set, at)| {
            set.get(at + 1).map_or(After::Done, |next| After::Set(Box::new(next.clone())))
        })
    }

    pub(super) fn answered(&mut self, kept: &StoredTrial) {
        (self.last_answered, self.noted) = (Some(kept.id.clone()), false);
        if let Some((_, at)) = &mut self.set {
            *at += 1;
        }
    }

    /// Another deck or target: what was read of the last one goes, but for the rubric, which was just read.
    pub(super) fn forget(&mut self) {
        // An exam under way goes on, on whichever deck.
        let exam = self.exam.take().filter(|exam| exam.running);
        *self = Teach { mode: self.mode, rubric: self.rubric.take(), exam, ..Teach::default() };
    }
}

/// Why Ai cannot judge hands now, in words; none when it could.
pub fn judge_problem(app: &App) -> Option<String> {
    problem(app, "judges hands")
}

/// Why Ai cannot read a deck now, in words; none when it could.
pub fn read_problem(app: &App) -> Option<String> {
    problem(app, "reads the deck")
}

/// `shootoutProblem`: off, then no connection, then a plan's command-line app on a device that runs none.
fn problem(app: &App, what: &str) -> Option<String> {
    let ai = &app.settings().ai;
    if !ai.enabled {
        return Some("Ai is off.".to_string());
    }
    if let Some(why) = app.unreached() {
        return Some(why);
    }
    let Some(connection) = ai.connection() else {
        return Some(format!("Connect Ai first: Ai {what} on a connection of yours."));
    };
    let runs = providers::by_id(Some(&connection.provider)).map(|provider| provider.wire);
    let runs = matches!(runs, Some(Wire::ClaudeCli | Wire::CodexCli));
    (runs && app.android).then(|| "A plan's command-line app runs on the desktop app only.".to_string())
}

impl Shootouts {
    /// The gate's settings for this matchup.
    pub fn trusts(&self) -> TrustSettings {
        self.log.as_ref().map(neue_core::shootout::store::shootout_log::ShootoutLog::trusted).unwrap_or_default()
    }

    /// `begin(mode)`: a session begun, in `mode` while Ai is on.
    pub fn begin(&mut self, app: &App, mode: Mode) {
        if self.running() || self.teach.exam_running() {
            return;
        }
        self.teach.mode = if app.settings().ai.enabled { mode } else { Mode::Judge };
        if self.view == View::Exam {
            self.view = View::Setup;
        }
        self.start();
    }

    /// A step of teaching moved on (`act`). The calibration set and the trust panel need no Ai; what does says so where nobody
    /// can reach a model.
    pub fn act(&mut self, app: &mut App, action: TeachAction) {
        match action {
            TeachAction::Calibration => self.begin(app, Mode::Calibration),
            TeachAction::Exam => self.sit_exam(app, None),
            TeachAction::Apprentice | TeachAction::Supervised if app.models.is_none() => app.note(UNREACHED),
            TeachAction::Apprentice => self.begin(app, Mode::Apprentice),
            TeachAction::Supervised => self.begin(app, Mode::Supervised),
            TeachAction::Trust => self.read_trust(),
        }
    }

    /// A calibration set done: every answer is kept, and Ai sits its exam on it.
    pub(super) fn set_done(&mut self, app: &mut App) {
        self.ask(Box::new(|t| {
            t.end();
            super::then(|_, _| ())
        }));
        let session = self.session.as_ref().map(|session| session.id.clone());
        self.sit_exam(app, session);
        self.read_progress(app);
    }

    /// The exam Ai sat on the set answered in `session`, shown from its kept answers.
    pub fn show_exam(&mut self, session: &str) {
        let session = session.to_string();
        self.ask(Box::new(move |t| {
            let read = exam(t.bench, &t.kept().trials, &session);
            super::then(move |s, _| {
                s.end();
                s.teach.exam = Some(read);
                s.view = View::Exam;
            })
        }));
    }

    /// The four steps read afresh from the hands kept (`readProgress`).
    pub(super) fn read_progress(&mut self, app: &App) {
        let name = app.assistant().to_string();
        self.ask(Box::new(move |t| {
            let read = teach_steps::of(t.bench, t.kept(), &name);
            super::then(move |s, _| s.teach.progress = Some(read))
        }));
    }

    /// How far Ai is trusted, read from every answer kept (`openTrust`, `refreshTrust`).
    pub fn read_trust(&mut self) {
        self.ask(Box::new(|t| {
            let read = t.read(shootout_trust::read);
            super::then(move |s, app| match read {
                Ok(report) => s.teach.trust = Some(report),
                Err(thrown) => app.failed(format!("The trust panel could not be read: {}", super::why(&thrown))),
            })
        }));
    }

    /// The gate's settings changed, and kept with the matchup's hands.
    pub fn set_trust(&mut self, app: &App, next: TrustSettings) {
        if let Some(log) = &mut self.log {
            log.trust = Some(next);
        }
        self.amend_log(move |log| log.trust = Some(next));
        if self.teach.state.is_some() {
            self.ask(Box::new(|t| {
                let state = judging::trust_now(t);
                super::then(move |s, _| s.teach.state = Some(state))
            }));
        }
        self.read_trust();
        self.read_progress(app);
    }

    /// A note begun on the hand just answered.
    pub fn note_on_last(&mut self) {
        let Some(id) = self.teach.last_answered.clone() else { return };
        let shown = self.log.as_ref().and_then(|log| log.trials.iter().rev().find(|t| t.id == id)).cloned();
        self.teach.note =
            Some(NoteOn { trial: id, question: None, ai_said: None, you_said: None, shown, draft: String::new() });
    }

    /// The note kept with its hand, or put away when there are no words in it.
    pub fn send_note(&mut self) {
        let Some(NoteOn { trial, draft, question, .. }) = self.teach.note.take() else { return };
        let text = neue_core::kotlin::trim(&draft).to_string();
        if !text.is_empty() {
            self.teach.noted = true;
            let note = TrialNote { trial, text, at: (self.clock)(), question };
            self.amend_log(move |log| log.notes.push(note));
        }
    }
}
