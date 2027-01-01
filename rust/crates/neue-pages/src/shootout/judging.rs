//! Ai judging beside the person, and alone (`shootout/ShootoutTeaching.kt`: `shown`, `takesAlone`, `answered`).
//!
//! - **Beside them.** As a hand is shown in an apprentice or a supervised session, Ai is asked about it from what was known
//!   before the person answers. An apprentice's answer is never shown before theirs; a supervised one's is, and what they answer
//!   once they have seen it is kept as seen. An answer that comes after theirs is still put beside it.
//! - **Alone.** While the person lets it, a hand of a kind Ai has earned goes to Ai first. What it is sure of is kept as its own,
//!   but for a share that goes back to the person blind; whatever it is not sure of is the person's.
//! - Every answer of Ai's is a trial of its own kind: it is never the person's, and never changes one of theirs.

use neue_core::kotlin::random::Random;
use neue_core::shootout::bench::shootout_reasons::FatigueKind;
use neue_core::shootout::bench::shootout_run::ShootoutRun;
use neue_core::shootout::bench::shootout_words;
use neue_core::shootout::model::trial::Answer;
use neue_core::shootout::select::proposal::Proposal;
use neue_core::shootout::select::stop_rule::Settled;
use neue_core::shootout::store::shootout_log::{AiVerdict, LEFT, StoredTrial};
use neue_core::shootout::teach::agreement::{APPRENTICE, AUDIT, SOLO};
use neue_core::shootout::teach::apprentice;
use neue_core::shootout::teach::hand_kinds::HandKind;
use neue_core::shootout::teach::judge_brief::JudgeBrief;
use neue_core::shootout::teach::trust::{self, Route, TrustState};

use super::asks::{Asked, Hand, Known, Said, brief, judge};
use super::teach::{Mode, NoteOn, judge_problem};
use super::worker::Table;
use super::{Dealt, Shootouts, next, then, why};
use crate::shell::App;

/// `ALONE_AT_ONCE`: the most hands Ai takes alone between two of the person's, who is never left waiting long.
const AT_ONCE: usize = 12;

/// How far a question about a hand has come.
enum Stage {
    /// It is to be asked.
    Wanted,
    /// What it hands is being put together.
    Made,
    Asked(Asked<AiVerdict>),
    Came(Box<AiVerdict>),
}

/// A hand Ai is asked about beside the person.
struct Pending {
    /// The hand's id, as the person's answer will have it.
    id: String,
    p: Proposal,
    route: Route,
    stage: Stage,
    /// The person's answer once it is given, and what kind of session it was given in.
    kept: Option<(StoredTrial, &'static str)>,
}

/// What a hand comes after.
pub(super) enum Arrival {
    /// A session's beginning.
    First,
    /// The person's answer to the one before, and what the answers say of the session's pace.
    After(Box<StoredTrial>, Option<(FatigueKind, String)>),
}

/// A hand Ai is asked about before the person.
struct Routing {
    next: (Dealt, Settled),
    after: Arrival,
    /// How many it has taken since the person's last.
    taken: usize,
    asked: Option<Asked<AiVerdict>>,
}

/// Ai's part of a session.
#[derive(Default)]
pub(super) struct Judging {
    /// The hand on screen.
    pending: Option<Pending>,
    /// Those the person answered before Ai did.
    owed: Vec<Pending>,
    routing: Option<Routing>,
    random: Option<Random>,
    /// Ai's answers put beside the person's since the gate was last read.
    since: i32,
}

/// How far Ai is trusted now (`readState`).
pub(super) fn trusted(run: &ShootoutRun<'_, '_>) -> TrustState {
    trusted_by(run.bench, run.log())
}

fn trusted_by(
    bench: &neue_core::shootout::bench::deck_bench::Bench<'_>,
    log: &neue_core::shootout::store::shootout_log::ShootoutLog,
) -> TrustState {
    let kind = |t: &StoredTrial| bench.kind_of_trial(t).map(HandKind::key);
    trust::read(&log.trials, log.trusted(), bench.alone(), Some(&bench.print), &kind)
}

pub(super) fn trust_now(t: &Table<'_, '_>) -> TrustState {
    trusted_by(t.bench, t.kept())
}

/// The answer a verdict gives, on a rating.
pub(crate) fn answer_of(verdict: &AiVerdict) -> Option<Answer> {
    let name = verdict.answer.as_deref()?;
    shootout_words::SCALE.into_iter().find(|answer| answer.name() == name)
}

/// `words(a, left, bench)`: an answer as it is said back.
fn said(answer: Option<&str>, prefer: Option<&str>, alone: bool) -> Option<String> {
    let answer = answer.and_then(|name| shootout_words::SCALE.into_iter().find(|a| a.name() == name));
    if let Some(answer) = answer {
        return Some(shootout_words::label(answer, alone).to_string());
    }
    prefer.map(|side| (if side == LEFT { "the left hand" } else { "the right hand" }).to_string())
}

impl Shootouts {
    /// The id the next answer is kept under.
    fn next_id(&self) -> String {
        self.session.as_ref().map(|s| format!("{}-{}", s.id, s.given)).unwrap_or_default()
    }

    /// Whether an answer of Ai's is still to be put beside one of the person's.
    pub(super) fn owes_answers(&self) -> bool {
        !self.judging.owed.is_empty()
    }

    /// A session begins: Ai has said nothing in it yet.
    pub(super) fn judging_begins(&mut self, state: TrustState, now: i64) {
        (self.judging.pending, self.judging.routing, self.judging.since) = (None, None, 0);
        self.judging.random = Some(Random::new(now));
        self.teach.state = Some(state);
    }

    /// The session is over, or the hand on screen is put away: what Ai was still judging of it is let go of.
    pub(super) fn judging_ends(&mut self) {
        if self.judging.routing.take().is_some() {
            self.thinking = false;
        }
        self.judging.pending = None;
        (self.teach.verdict, self.teach.judging, self.teach.routing) = (None, false, false);
    }

    /// Another deck or target: nothing more is put beside this one's.
    pub(super) fn judging_forgets(&mut self) {
        self.judging_ends();
        self.judging.owed = Vec::new();
    }

    // ---- beside the person ---------------------------------------------------------------------------------------

    /// `shown`: a hand on screen. Ai is asked about it now where the session has it judge beside the person.
    pub(super) fn beside(&mut self, p: &Proposal) {
        (self.teach.verdict, self.teach.trouble, self.teach.judging) = (None, None, false);
        let supervised = self.teach.mode == Mode::Supervised;
        if let Some(Pending { stage: Stage::Came(verdict), .. }) = self.judging.pending.as_ref().filter(|o| o.p == *p) {
            // It was asked already, while the hand was on its way.
            self.teach.verdict = supervised.then(|| (**verdict).clone());
            return;
        }
        self.judging.pending = None;
        if matches!(self.teach.mode, Mode::Apprentice | Mode::Supervised) {
            let id = self.next_id();
            let (route, stage) = (Route::Person, Stage::Wanted);
            self.judging.pending = Some(Pending { id, p: p.clone(), route, stage, kept: None });
            self.teach.judging = supervised;
        }
    }

    /// `modeFor`: what the person's answer to the hand on screen is kept as.
    pub(super) fn mode_word(&self) -> Option<&'static str> {
        match &self.judging.pending {
            Some(Pending { route: Route::Audit, .. }) => Some(AUDIT),
            pending => self.teach.mode.word().or(pending.is_some().then_some(APPRENTICE)),
        }
    }

    /// `sawAi`: whether the person saw Ai's answer to it before giving theirs.
    pub(super) fn saw_ai(&self) -> bool {
        self.teach.mode == Mode::Supervised && self.teach.verdict.is_some()
    }

    /// Whether the hand on screen is one Ai judged, sent back to the person blind.
    pub fn audits(&self) -> bool {
        self.mode_word() == Some(AUDIT)
    }

    /// `accept`: Ai's answer taken as the person's.
    pub fn accept(&mut self) {
        let Some(verdict) = self.teach.verdict.clone() else { return };
        if let Some(answer) = answer_of(&verdict) {
            self.answer(answer);
        } else if let Some(side) = verdict.prefer {
            self.prefer(side == LEFT);
        }
    }

    /// The person answered as `kept`: Ai's answer to the hand goes beside it, now or when it comes.
    pub(super) fn judged_by_hand(&mut self, kept: &StoredTrial) {
        (self.teach.verdict, self.teach.judging) = (None, false);
        self.teach.since_question = self.teach.since_question.map(|n| n + 1);
        let word = match self.mode_word() {
            Some(AUDIT) => AUDIT,
            _ if self.teach.mode == Mode::Calibration => APPRENTICE,
            _ => self.teach.mode.word().unwrap_or(APPRENTICE),
        };
        // One never asked about is not asked now: the answer is known.
        let Some(pending) = self.judging.pending.take_if(|o| o.id == kept.id) else { return };
        if !matches!(pending.stage, Stage::Wanted) {
            self.judging.owed.push(Pending { kept: Some((kept.clone(), word)), ..pending });
        }
    }

    /// The question about the hand called `id`, on screen or answered since.
    fn asked_of(&mut self, id: &str) -> Option<&mut Pending> {
        self.judging.pending.iter_mut().chain(&mut self.judging.owed).find(|o| o.id == id)
    }

    /// The hand on screen put to Ai, when it is to be.
    fn ask_beside(&mut self, app: &App) -> bool {
        let Some(pending) = self.judging.pending.as_mut().filter(|o| matches!(o.stage, Stage::Wanted)) else {
            return false;
        };
        pending.stage = Stage::Made;
        let (id, p) = (pending.id.clone(), pending.p.clone());
        let known = match judge_problem(app) {
            Some(why) => Err(why),
            None => self.known(app).ok_or_else(|| "the deck is not read".to_string()),
        };
        match known {
            Ok(known) => {
                self.ask(Box::new(move |t| {
                    let made = live(t, &p, &known);
                    then(move |s, app| {
                        let asked = made.and_then(|brief| judge(app, brief));
                        s.is_asked(&id, asked);
                    })
                }));
            }
            Err(why) => self.is_asked(&id, Err(why)),
        }
        true
    }

    fn is_asked(&mut self, id: &str, asked: Said<Asked<AiVerdict>>) {
        match (asked, self.asked_of(id)) {
            (Ok(asked), Some(pending)) => pending.stage = Stage::Asked(asked),
            (Err(why), _) => self.no_answer(id, why),
            (_, None) => {}
        }
    }

    /// Ai has none for the hand called `id`.
    fn no_answer(&mut self, id: &str, why: String) {
        self.judging.owed.retain(|o| o.id != id);
        if self.judging.pending.take_if(|o| o.id == id).is_some() {
            (self.teach.trouble, self.teach.judging) = (Some(why), false);
        }
    }

    /// Ai's answers to hands on screen or answered since, once they are there. Whether any was.
    fn hear_beside(&mut self) -> bool {
        let mut came = Vec::new();
        for pending in self.judging.pending.iter().chain(&self.judging.owed) {
            if let Stage::Asked(asked) = &pending.stage {
                came.extend(asked.came().map(|said| (pending.id.clone(), said)));
            }
        }
        let any = !came.is_empty();
        for (id, said) in came {
            match said {
                Err(why) => self.no_answer(&id, why),
                Ok(verdict) => {
                    if let Some(pending) = self.asked_of(&id) {
                        pending.stage = Stage::Came(Box::new(verdict.clone()));
                    }
                    if self.teach.mode == Mode::Supervised && self.judging.pending.as_ref().is_some_and(|o| o.id == id)
                    {
                        (self.teach.verdict, self.teach.judging) = (Some(verdict), false);
                    }
                }
            }
        }
        let owed = std::mem::take(&mut self.judging.owed);
        let (here, waiting) = owed.into_iter().partition(|o| matches!(o.stage, Stage::Came(_)));
        self.judging.owed = waiting;
        let here: Vec<Pending> = here;
        for pending in here {
            if let Pending { stage: Stage::Came(verdict), kept: Some((kept, word)), p, .. } = pending {
                self.put_beside(p, *verdict, kept, word);
            }
        }
        any
    }

    /// Ai's answer kept beside the person's, and its one question asked where the two differ or it was unsure.
    fn put_beside(&mut self, p: Proposal, verdict: AiVerdict, kept: StoredTrial, word: &'static str) {
        self.judging.since += 1;
        let reads = trust::refresh_due(word == AUDIT, self.judging.since);
        if reads {
            self.judging.since = 0;
        }
        let now = (self.clock)();
        self.ask(Box::new(move |t| {
            let id = format!("{}~ai", kept.id);
            let trial =
                t.bench.ai_answer(&p, verdict.clone(), (&id, now), Some(&kept.id), word, kept.session.as_deref());
            // The person may have erased theirs while Ai thought.
            let there = t.kept().trials.iter().any(|t| t.id == kept.id);
            let failed = if there { t.keep(trial) } else { None };
            let (log, state, alone) = (t.kept().clone(), reads.then(|| trust_now(t)), t.bench.alone());
            then(move |s, app| {
                s.log = Some(log);
                s.teach.state = state.or(s.teach.state.take());
                if let Some(why) = failed {
                    app.failed(format!("The answer could not be written: {why}"));
                }
                if there {
                    s.may_ask(&verdict, kept, alone);
                }
            })
        }));
    }

    fn may_ask(&mut self, verdict: &AiVerdict, kept: StoredTrial, alone: bool) {
        if self.teach.mode != Mode::Apprentice
            || !self.running()
            || self.teach.note.is_some()
            || !apprentice::asks(verdict, &kept, self.teach.since_question)
        {
            return;
        }
        self.teach.since_question = Some(0);
        self.teach.note = Some(NoteOn {
            trial: kept.id.clone(),
            question: verdict.question.clone(),
            ai_said: said(verdict.answer.as_deref(), verdict.prefer.as_deref(), alone),
            you_said: said(kept.answer.as_deref(), kept.prefer.as_deref(), alone),
            shown: Some(kept),
            draft: String::new(),
        });
    }

    // ---- alone ---------------------------------------------------------------------------------------------------

    /// `considers`: whether Ai is asked about `dealt` before the person.
    fn considers(&self, app: &App, dealt: &Dealt) -> bool {
        self.trusts().solo
            && !matches!(self.teach.mode, Mode::Calibration | Mode::Supervised)
            && trust::offered_alone(&dealt.proposal)
            && self.teach.state.as_ref().and_then(|state| state.kind(Some(&dealt.kind))).is_some_and(|kind| kind.open)
            && judge_problem(app).is_none()
            && app.models.is_some()
    }

    /// `nextFor`: the hand chosen, to Ai first when it may judge it alone, else to the person.
    pub(super) fn offer(&mut self, app: &mut App, next: (Dealt, Settled), after: Arrival) {
        self.judging.pending = None;
        self.offer_on(app, Routing { next, after, taken: 0, asked: None });
    }

    fn offer_on(&mut self, app: &mut App, routing: Routing) {
        if routing.taken >= AT_ONCE || !self.considers(app, &routing.next.0) {
            return self.goes_to_the_person(app, routing);
        }
        // The last hand leaves the screen while Ai judges.
        (self.thinking, self.teach.routing, self.dealt) = (true, true, None);
        let p = routing.next.0.proposal.clone();
        self.judging.routing = Some(routing);
        let Some(known) = self.known(app) else { return self.not_alone(app, None) };
        self.ask(Box::new(move |t| {
            let made = live(t, &p, &known);
            then(move |s, app| {
                let Some(routing) = &mut s.judging.routing else { return };
                match made.and_then(|brief| judge(app, brief)) {
                    Ok(asked) => routing.asked = Some(asked),
                    Err(why) => s.not_alone(app, Some(why)),
                }
            })
        }));
    }

    /// The hand Ai was asked about goes to the person after all.
    fn not_alone(&mut self, app: &mut App, trouble: Option<String>) {
        if let Some(routing) = self.judging.routing.take() {
            self.goes_to_the_person(app, routing);
            self.teach.trouble = trouble.or(self.teach.trouble.take());
        }
    }

    fn goes_to_the_person(&mut self, app: &mut App, routing: Routing) {
        self.teach.routing = false;
        self.thinking = false;
        self.arrives(app, routing.next, routing.after);
    }

    /// Ai's answer to a hand it was asked about first (`takesAlone`). Whether it was there.
    fn hear_alone(&mut self, app: &mut App) -> bool {
        let Some(came) = self.judging.routing.as_ref().and_then(|r| r.asked.as_ref()?.came()) else { return false };
        let verdict = match came {
            Ok(verdict) => verdict,
            Err(why) => {
                self.not_alone(app, Some(why));
                return true;
            }
        };
        let id = self.next_id();
        let Some(routing) = &mut self.judging.routing else { return true };
        routing.asked = None;
        let dealt = &routing.next.0;
        let (kind, p) = (dealt.kind.clone(), dealt.proposal.clone());
        let route = match (&self.teach.state, &mut self.judging.random) {
            (Some(state), Some(random)) => trust::route(state, Some(&kind), verdict.sure, random),
            _ => Route::Person,
        };
        if route == Route::Solo {
            self.keep_alone(p, verdict, &id);
            return true;
        }
        self.teach.audits += usize::from(route == Route::Audit);
        self.judging.pending = Some(Pending { id, p, route, stage: Stage::Came(Box::new(verdict)), kept: None });
        self.not_alone(app, None);
        true
    }

    /// Ai's answer kept as its own, and another hand chosen.
    fn keep_alone(&mut self, p: Proposal, verdict: AiVerdict, id: &str) {
        let (id, now) = (format!("{id}~solo{}", self.teach.solo), (self.clock)());
        let session = self.session.as_ref().map(|s| s.id.clone());
        self.teach.solo += 1;
        self.ask(Box::new(move |t| {
            let trial = t.bench.ai_answer(&p, verdict, (&id, now), None, SOLO, session.as_deref());
            let failed = t.keep(trial);
            let log = t.kept().clone();
            // Stopped meanwhile, the session is over: it is kept, and nothing more is chosen.
            let next = t.run.is_some().then(|| next(t, None));
            then(move |s, app| {
                s.log = Some(log);
                if let Some(why) = failed {
                    app.failed(format!("The answer could not be written: {why}"));
                }
                let Some(mut routing) = s.judging.routing.take() else { return };
                match next {
                    Some(Ok(next)) => {
                        (routing.next, routing.taken) = (next, routing.taken + 1);
                        s.offer_on(app, routing);
                    }
                    Some(Err(thrown)) => {
                        s.teach.routing = false;
                        s.failed(app, "The answer could not be fitted", &thrown);
                    }
                    None => (s.teach.routing, s.thinking) = (false, false),
                }
            })
        }));
    }

    /// What Ai has said of hands taken in, and what it is to be asked put to it. Whether anything had.
    pub(super) fn hear_judging(&mut self, app: &mut App) -> bool {
        let beside = self.hear_beside();
        let alone = self.hear_alone(app);
        self.ask_beside(app) || beside || alone
    }
}

/// A hand nobody has answered yet, as Ai is handed it: everything known now.
fn live(t: &Table<'_, '_>, p: &Proposal, known: &Known) -> Said<JudgeBrief> {
    let made = t.read(|run| Ok(run.predict(p, 0.0))).and_then(|prediction| {
        brief(
            t,
            &Hand { p, prediction: Some(&prediction), as_of: i64::MAX, exclude: None, rubric: true, examples: true },
            known,
        )
    });
    made.map_err(|thrown| why(&thrown).to_string())
}
