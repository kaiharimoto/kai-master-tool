//! What Shootout asks of Ai (`ai/AiShootout.kt`'s `judgeHand` and `readDeck`): a hand judged as Ai's own judge, and the deck
//! read before any hand. Each is a question by itself, answered through one tool, with nothing of a conversation in it. A hand
//! the person answered is judged blind: what is handed with it is only what was known before, and never the answer.
//!
//! - **The reading** is kept for the deck and target it was asked for, whatever the page is on when it lands.
//! - **A hand judged** beside the person, or by Ai alone, is [`super::judging`]'s.
//! - **The exam** goes on with the page elsewhere, one hand after another, each answer written as it lands. Another deck or
//!   target ends it; begun again, it asks only what is still unanswered.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use neue_core::ai::helping::{Asker, Ending, Question, Takes};
use neue_core::ai::rules::rules_primer;
use neue_core::ai::skills::shootout_skills;
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::ai::{blind_work, shootout_tools};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::shootout::Thrown;
use neue_core::shootout::bench::deck_bench::Bench;
use neue_core::shootout::bench::shootout_run::ShootoutRun;
use neue_core::shootout::select::proposal::Proposal;
use neue_core::shootout::store::shootout_log::{AI, AiVerdict, PERSON, StoredTrial};
use neue_core::shootout::store::shootout_paths;
use neue_core::shootout::store::shootout_priors::{self, ShootoutPriors};
use neue_core::shootout::teach::agreement::{CALIBRATION, EXAM};
use neue_core::shootout::teach::example_bank::{self, Similarity};
use neue_core::shootout::teach::judge_brief::{self, Answered, Handed, JudgeBrief, Prediction};
use neue_core::shootout::teach::{priors_brief, rubric, teach_steps};

use super::judging;
use super::teach::{self, Exam, judge_problem, read_problem};
use super::worker::{self, Table};
use super::{Came as Reread, Shootouts, View, then, why};
use crate::shell::{App, UNREACHED};
use crate::tools::helpers::Ends;
use crate::webs::Webs;
use crate::work::{Came, Work};

/// What came of a question put to Ai: what it kept, or why nothing.
pub(super) type Said<T> = Result<T, String>;

/// A question under way: ended as it is let go of.
pub(super) struct Asked<T> {
    work: Work<Said<T>>,
    _ends: Ends,
}

impl<T: Send + 'static> Asked<T> {
    /// What came of it, once: that it died or was let go of is said as a failure.
    pub fn came(&self) -> Option<Said<T>> {
        Some(match self.work.next()? {
            Came::Found(said) => said,
            Came::Died(why) => Err(why),
            Came::Over => Err("it was stopped".to_string()),
        })
    }
}

/// Ai's reading of a deck on its way, and what it is of.
struct Reading {
    asked: Asked<ShootoutPriors>,
    deck: String,
    opponent: Option<String>,
}

/// A hand held out: the person's answer to it, and what the model that knew nothing of it or of those after it makes of it.
#[derive(Clone)]
pub(super) struct Sat {
    pub of: StoredTrial,
    pub p: Proposal,
    pub prediction: Prediction,
}

/// Ai's exam under way.
struct Sitting {
    /// The set.
    session: String,
    hands: Vec<Sat>,
    at: usize,
    began: i64,
    /// The hand asked about now; none while its question is made.
    asked: Option<Asked<AiVerdict>>,
    /// The deck and the opponent it is of, and what Ai is told of them.
    of: (String, Option<String>),
    known: Known,
    /// Their thread, which the page may leave.
    pub(super) line: u64,
}

/// What Shootout has asked of Ai.
#[derive(Default)]
pub(super) struct Asks {
    reading: Option<Reading>,
    sitting: Option<Sitting>,
}

/// The one tool of Shootout's called `name`.
fn tool(name: &str) -> ToolSpec {
    shootout_tools::all().into_iter().find(|t| t.name == name).expect("one of Shootout's own")
}

fn named(cards: &CardIndex, id: i32) -> String {
    let card = cards.by_id(neue_core::model::card::CardId(id));
    card.map_or_else(|| format!("#{id}"), |card| card.name.clone())
}

fn printed(cards: &CardIndex, id: i32) -> Option<String> {
    Some(cards.by_id(neue_core::model::card::CardId(id))?.description.clone())
}

/// `judgeHand`'s reading of an answer: Ai's verdict on the hand of `brief`, or what is wrong with it in words.
fn verdict(brief: &JudgeBrief, i: &Object, model: &str) -> Said<AiVerdict> {
    let of = |key: &str| tool_spec::string(i, key);
    let prefer = of("prefer").map(kotlin::lowercase);
    let left = match prefer.as_deref() {
        _ if !brief.compare => None,
        Some("left") => Some(true),
        Some("right") => Some(false),
        _ => return Err("prefer must be left or right.".to_string()),
    };
    // Of two hands only the side is asked: a rating given beside it would be shown, and taken, in its place (B727).
    let answer = if brief.compare { None } else { judge_brief::parse_answer(of("answer")) };
    if !brief.compare && answer.is_none() {
        return Err("answer must be 1 to 5, or its words.".to_string());
    }
    let sure = shootout_tools::sure(i).ok_or("sure must be a number from 0 to 1.")?;
    let (why, question) = (of("why"), of("question"));
    let said = Answered { answer, prefers_left: left, sure: Some(sure), why, model: Some(model), question };
    Ok(brief.verdict(&said))
}

/// `asks` put to Ai on a thread of its own, its answer read by `reads` as it comes.
fn put<T: Send + 'static>(
    app: &App,
    name: &str,
    asks: impl FnOnce() -> Said<Question> + Send + 'static,
    mut reads: impl FnMut(&Object, &str) -> Said<T> + Send + 'static,
) -> Said<Asked<T>> {
    let models = app.models.clone().ok_or(UNREACHED)?;
    let ai = &app.settings().ai;
    let by = Asker {
        session: "shootout".to_string(),
        connection: ai.connection().cloned(),
        prefs: ai.clone(),
        name: ai.name.clone(),
        soul: String::new(),
        tools: Vec::new(),
        deck: None,
        crew: None,
    };
    let ending = Ending::default();
    let ends = Ends(ending.clone());
    let work = Work::begin(name, app.waker.clone(), move |_, tell| {
        let asks = match asks() {
            Ok(asks) => asks,
            Err(why) => return tell.say(Err(why)),
        };
        let kept: Arc<Mutex<Option<T>>> = Arc::default();
        let keeps = Arc::clone(&kept);
        let takes: Takes = Box::new(move |input, model| {
            let read = reads(input, model)?;
            *keeps.lock().unwrap_or_else(PoisonError::into_inner) = Some(read);
            Ok(())
        });
        let Some(said) = models.question(&by, &asks, takes, &ending) else { return };
        let kept = kept.lock().unwrap_or_else(PoisonError::into_inner).take();
        tell.say(said.and_then(|()| kept.ok_or_else(|| asks.silent.to_string())));
    })?;
    Ok(Asked { work, _ends: ends })
}

/// The person's answers to the set `session` (`trials` in `startExam`), and those Ai has not answered.
fn unsat<'t>(trials: &'t [StoredTrial], session: &str) -> (usize, Vec<&'t StoredTrial>) {
    let of_set = |t: &&StoredTrial| t.judge == PERSON && calibrates(t) && t.session.as_deref() == Some(session);
    let set: Vec<&StoredTrial> = trials.iter().filter(of_set).collect();
    (set.len(), set.into_iter().filter(|t| !sat(trials, &t.id)).collect())
}

fn calibrates(t: &StoredTrial) -> bool {
    t.mode.as_deref() == Some(CALIBRATION)
}

/// Whether Ai answered the hand called `id` in an exam.
fn sat(trials: &[StoredTrial], id: &str) -> bool {
    trials.iter().any(|t| t.judge == AI && t.mode.as_deref() == Some(EXAM) && t.of.as_deref() == Some(id))
}

/// `lastSet`: the newest calibration set kept that Ai has not answered whole.
fn last_set(trials: &[StoredTrial]) -> Option<String> {
    let mut last: Option<&StoredTrial> = None;
    for t in trials.iter().filter(|t| calibrates(t) && t.judge == PERSON && !sat(trials, &t.id)) {
        if last.is_none_or(|l| t.at > l.at) {
            last = Some(t);
        }
    }
    last?.session.clone()
}

/// The hands of the exam on `session`, with what the model made of each as it stood before the set began.
fn hands(t: &Table<'_, '_>, session: &str) -> Result<Vec<Sat>, Thrown> {
    let trials = &t.kept().trials;
    let of_set = |t: &&StoredTrial| t.judge == PERSON && calibrates(t) && t.session.as_deref() == Some(session);
    let start = trials.iter().filter(of_set).map(|t| t.at).min().unwrap_or(0);
    let todo: Vec<StoredTrial> = unsat(trials, session).1.into_iter().cloned().collect();
    known_before(t, &todo, start)
}

/// `held` with what the model made of each as it stood before the first of them was answered.
pub(super) fn sat_before(t: &Table<'_, '_>, held: &[StoredTrial]) -> Result<Vec<Sat>, Thrown> {
    known_before(t, held, held.iter().map(|t| t.at).min().unwrap_or(0))
}

fn known_before(t: &Table<'_, '_>, held: &[StoredTrial], start: i64) -> Result<Vec<Sat>, Thrown> {
    let bench = t.bench;
    let mut log = t.kept().clone();
    log.trials.retain(|t| t.at < start);
    let before = ShootoutRun::new(bench, log, None, BEFORE, true)?;
    let hand = |of: &StoredTrial| {
        let p = bench.proposal(of)?;
        Some(Sat { prediction: before.predict(&p, 0.0), p, of: of.clone() })
    };
    Ok(held.iter().filter_map(hand).collect())
}

/// The seed of the run that knows nothing of the set.
const BEFORE: i64 = 3;

/// What a brief is made from beside the hands.
#[derive(Clone)]
pub(super) struct Known {
    deck_name: String,
    /// The rubric, and when it last changed.
    rubric: (Option<String>, Option<i64>),
    cards: Arc<CardIndex>,
    now: i64,
}

impl Known {
    /// The same for a hand asked about at `now`.
    pub(super) fn at(&self, now: i64) -> Self {
        Self { now, ..self.clone() }
    }
}

/// A hand Ai is to judge, and what of it may be handed.
pub(super) struct Hand<'a> {
    pub p: &'a Proposal,
    pub prediction: Option<&'a Prediction>,
    /// When the person answered it, for one they did; the end of time for one nobody has.
    pub as_of: i64,
    /// Their answer to it.
    pub exclude: Option<&'a str>,
    /// Whether the rubric is handed, and the person's similar hands: "Is it better?" leaves one out at a time.
    pub rubric: bool,
    pub examples: bool,
}

/// `briefFor`: the person's examples given before the hand was answered, never the answer itself; and for one answered already,
/// the rubric only as it stood by then, since one written since may come from that hand's own notes.
pub(super) fn brief(t: &Table<'_, '_>, hand: &Hand<'_>, known: &Known) -> Result<JudgeBrief, Thrown> {
    let (bench, log) = (t.bench, t.kept());
    let role_of = |id: i32| bench.role_of(id).map(ToString::to_string);
    let similarity = Similarity { role_of: &role_of, interaction: &bench.kinds.interaction };
    let exclude: Vec<&str> = hand.exclude.into_iter().collect();
    let target = bench.situation(hand.p);
    let k = example_bank::K;
    let examples = if hand.examples {
        example_bank::nearest(&target, &log.trials, &similarity, &log.notes, k, hand.as_of, &exclude)
    } else {
        Vec::new()
    };
    let (text, at) = &known.rubric;
    let handed = hand.rubric && (hand.as_of == i64::MAX || rubric::before(*at, hand.as_of));
    let fitted = if hand.prediction.is_some() { t.read(|run| Ok(run.fitted()))? } else { 0 };
    let about = Handed {
        prediction: hand.prediction,
        rubric: text.as_deref().filter(|_| handed),
        examples: &examples,
        deck_name: &known.deck_name,
        name: &|id| named(&known.cards, id),
        asked: known.now,
        fitted,
        card_text: &|id| printed(&known.cards, id),
        rubric_at: at.filter(|_| handed),
    };
    Ok(judge_brief::brief(bench, hand.p, &about))
}

/// `judgeHand`: a hand put to Ai as `brief` has it.
pub(super) fn judge(app: &App, brief: JudgeBrief) -> Said<Asked<AiVerdict>> {
    let asks = Question {
        traced: ("shootout-judge", "shootout"),
        system: format!("{}\n\n{}", shootout_skills::JUDGE, rules_primer::TEXT),
        words: brief.text.clone(),
        tool: tool("shootout_judge"),
        steps: 3,
        light: true,
        silent: "Ai answered without judging the hand.",
    };
    put(app, "Ai's judging of a hand", move || Ok(asks), move |i, model| verdict(&brief, i, model))
}

impl Asks {
    /// What is left of it as the deck on the page is deleted: an exam on another's hands.
    pub(super) fn goes_on(self) -> Self {
        Self { sitting: self.sitting, reading: None }
    }
}

impl Shootouts {
    /// Whether Ai is reading the deck on the page now (`asking`).
    pub fn is_reading(&self) -> bool {
        self.asks.reading.is_some()
    }

    /// Ai reads the deck on the page (`ask`): its answer kept, and the bench built again from it.
    pub fn ask_to_read(&mut self, app: &mut App) {
        let (Some((deck, opponent)), Some(input)) = (self.target(), self.input.clone()) else { return };
        if self.is_reading() {
            return;
        }
        if let Some(why) = read_problem(app) {
            return app.note(why);
        }
        let trials = self.log.as_ref().map(|log| log.trials.clone()).unwrap_or_default();
        let (clock, name, told) = (self.clock, self.deck_name.clone(), (input.clone(), trials.clone()));
        let asks = move || {
            let (input, trials) = told;
            let (name_of, text_of) = (|id| named(&input.cards, id), |id| printed(&input.cards, id));
            let words = input.read(&trials, |given| {
                let bench = Bench::of(given).map_err(|why| format!("{why}"))?;
                priors_brief::text(&bench, &name, &name_of, &text_of).map_err(|thrown| thrown.message)
            })?;
            Ok(Question {
                traced: ("shootout-priors", "shootout"),
                system: format!("{}\n\n{}", shootout_skills::PRIORS, rules_primer::TEXT),
                words,
                tool: tool("shootout_priors"),
                steps: 4,
                light: false,
                silent: "Ai answered without reading the deck.",
            })
        };
        let reads = move |i: &Object, model: &str| {
            let name_of = |id| named(&input.cards, id);
            input.read(&trials, |given| {
                let bench = Bench::of(given).map_err(|why| format!("{why}"))?;
                priors_brief::read(i, &bench, &name_of, Some(model), clock()).map_err(|thrown| thrown.message)?
            })
        };
        match put(app, "Ai's reading of the deck", asks, reads) {
            Ok(asked) => self.asks.reading = Some(Reading { asked, deck, opponent }),
            Err(why) => app.note(why),
        }
    }

    /// A reading that has come kept where it was asked for. Whether one had.
    fn hear_reading(&mut self, app: &mut App) -> bool {
        let Some(came) = self.asks.reading.as_ref().and_then(|r| r.asked.came()) else { return false };
        let Some(Reading { deck, opponent, .. }) = self.asks.reading.take() else { return false };
        let read = match came {
            Ok(read) => read,
            Err(why) => {
                app.note(why);
                return true;
            }
        };
        // One deleted meanwhile keeps nothing.
        if app.held::<Webs>().is_none_or(|webs| webs.deck(&deck).is_none()) {
            return true;
        }
        let path = shootout_paths::priors(&deck, opponent.as_deref());
        let failed = match (&app.folder, shootout_priors::encode(&read)) {
            (Some(root), Ok(text)) => worker::write(root, &path, &text),
            (None, _) => Some("there is no folder to keep it in".to_string()),
            (_, Err(why)) => Some(format!("{why}")),
        };
        if let Some(why) = failed {
            app.failed(format!("The reading could not be written: {why}"));
            return true;
        }
        if self.target() == Some((deck, opponent)) {
            // The bench is built again from it, but never under a session's feet, or an exam's.
            self.came = Reread::Files;
        }
        let name = app.assistant();
        app.note(format!(
            "{name} read the deck: {} roles leaned, {} pairs named. Change any line, or turn it off.",
            read.leans.len(),
            read.pairs.len()
        ));
        true
    }

    /// `startExam`: Ai's exam on the set answered in `session`, else on the newest it has not answered whole. Each hand is judged
    /// blind, from what was known before the person answered it.
    pub(super) fn sit_exam(&mut self, app: &App, session: Option<String>) {
        let trials = self.log.as_ref().map(|log| log.trials.as_slice()).unwrap_or_default();
        let session = session.or_else(|| last_set(trials));
        let counted = session.as_deref().map(|session| (unsat(trials, session).0, unsat(trials, session).1.len()));
        self.end();
        self.teach.let_go_of_set();
        self.view = View::Exam;
        let (Some(session), Some((all, todo))) = (session, counted) else {
            self.teach.exam = None;
            return;
        };
        if let Some(why) = self.exam_problem(app) {
            self.teach.exam = Some(Exam { of: all, problem: Some(why), ..Exam::default() });
            return;
        }
        let (Some(known), Some(matchup), Some(line)) = (self.known(app), self.page_of(), self.line_now()) else {
            return;
        };
        self.teach.exam = Some(Exam { of: todo, running: true, ..Exam::default() });
        self.teach.trouble = None;
        let began = (self.clock)();
        let of = session.clone();
        self.asks.sitting =
            Some(Sitting { session, hands: Vec::new(), at: 0, began, asked: None, of: matchup, known, line });
        self.ask_on(
            line,
            Box::new(move |t| {
                let read = hands(t, &of);
                then(move |s, app| match read {
                    Ok(hands) => {
                        if let Some(sitting) = &mut s.asks.sitting {
                            sitting.hands = hands;
                        }
                        s.next_of_exam(app);
                    }
                    Err(thrown) => {
                        s.asks.sitting = None;
                        s.teach.exam =
                            Some(Exam { of: all, problem: Some(why(&thrown).to_string()), ..Exam::default() });
                    }
                })
            }),
        );
    }

    /// Why Ai cannot sit its exam now (`examProblem`): as for any hand, and never on a connection that could read the person's
    /// answers on the disk.
    pub fn exam_problem(&self, app: &App) -> Option<String> {
        let what = format!("{}'s exam", app.assistant());
        self.held_out_problem(app, &what).or_else(|| app.models.is_none().then(|| UNREACHED.to_string()))
    }

    /// `heldOutProblem`: the same of `what`, a test on answers the person has given.
    #[allow(clippy::unused_self)] // Asked beside the rest of what stands in the way.
    pub(super) fn held_out_problem(&self, app: &App, what: &str) -> Option<String> {
        let provider = app.settings().ai.connection().map(|c| c.provider.as_str());
        judge_problem(app).or_else(|| blind_work::refusal(provider, what))
    }

    /// What a brief is made from now, beside the hands.
    pub(super) fn known(&self, app: &App) -> Option<Known> {
        Some(Known {
            deck_name: self.deck_name.clone(),
            rubric: (self.teach.rubric.clone(), self.rubric_at(app)),
            cards: Arc::clone(&self.input.as_ref()?.cards),
            now: (self.clock)(),
        })
    }

    /// The exam's next hand asked about, or its end.
    fn next_of_exam(&mut self, app: &App) {
        let Some(sitting) = &self.asks.sitting else { return };
        let Some(sat) = sitting.hands.get(sitting.at) else { return self.exam_done(app) };
        let sat = Sat { of: sat.of.clone(), p: sat.p.clone(), prediction: sat.prediction.clone() };
        let (line, known) = (sitting.line, sitting.known.at((self.clock)()));
        self.ask_on(
            line,
            Box::new(move |t| {
                let (p, exclude) = (&sat.p, Some(sat.of.id.as_str()));
                let made = brief(
                    t,
                    &Hand {
                        p,
                        prediction: Some(&sat.prediction),
                        as_of: sat.of.at,
                        exclude,
                        rubric: true,
                        examples: true,
                    },
                    &known,
                );
                then(move |s, app| match made {
                    Ok(brief) => s.ask_of_exam(app, brief),
                    Err(thrown) => s.exam_failed(app, why(&thrown).to_string()),
                })
            }),
        );
    }

    fn ask_of_exam(&mut self, app: &App, brief: JudgeBrief) {
        // Whatever stands in the way now stood in nobody's as it began: a connection taken away ends no exam in silence.
        let asked = match self.exam_problem(app) {
            Some(why) => Err(why),
            None => judge(app, brief),
        };
        match (asked, &mut self.asks.sitting) {
            (Ok(asked), Some(sitting)) => sitting.asked = Some(asked),
            (Err(why), Some(_)) => self.exam_failed(app, why),
            (_, None) => {}
        }
    }

    /// Ai's answer to a hand of its exam, once it is there. Whether it was.
    fn hear_exam(&mut self, app: &App) -> bool {
        let Some(sitting) = &mut self.asks.sitting else { return false };
        let Some(came) = sitting.asked.as_ref().and_then(Asked::came) else { return false };
        sitting.asked = None;
        let verdict = match came {
            Ok(verdict) => verdict,
            Err(why) => {
                self.exam_failed(app, why);
                return true;
            }
        };
        let Some(sat) = sitting.hands.get(sitting.at) else { return true };
        let (of, p, now, line) = (sat.of.id.clone(), sat.p.clone(), (self.clock)(), sitting.line);
        self.ask_on(
            line,
            Box::new(move |t| {
                let trial = t.bench.ai_answer(&p, verdict, (&format!("{of}~exam"), now), Some(&of), EXAM, None);
                // The hand may have been erased while Ai thought of it.
                let kept = t.kept().trials.iter().any(|t| t.id == of);
                let failed = if kept { t.keep(trial) } else { None };
                let log = t.kept().clone();
                then(move |s, app| {
                    // Another deck, or another opponent, may have been chosen meanwhile: its hands are its own.
                    if s.page_of() == Some((log.deck.clone(), log.opponent.clone())) {
                        s.log = Some(log);
                    }
                    if let Some(why) = failed {
                        app.failed(format!("The answer could not be written: {why}"));
                    }
                    s.exam_moved(app);
                })
            }),
        );
        true
    }

    fn exam_failed(&mut self, app: &App, why: String) {
        self.teach.trouble = Some(why);
        if let Some(exam) = &mut self.teach.exam {
            exam.failed += 1;
        }
        self.exam_moved(app);
    }

    fn exam_moved(&mut self, app: &App) {
        let now = (self.clock)();
        let Some(sitting) = &mut self.asks.sitting else { return };
        sitting.at += 1;
        if let Some(exam) = &mut self.teach.exam {
            exam.done = sitting.at;
            // The pace so far, for "about a minute left".
            let (done, left) = (sitting.at as i64, exam.of.saturating_sub(sitting.at) as i64);
            exam.left_ms = Some((now - sitting.began) / done.max(1) * left);
        }
        self.next_of_exam(app);
    }

    fn exam_done(&mut self, app: &App) {
        let Some(sitting) = &self.asks.sitting else { return };
        let (session, line) = (sitting.session.clone(), sitting.line);
        let failed = self.teach.exam.as_ref().map_or(0, |exam| exam.failed);
        let name = app.assistant().to_string();
        self.ask_on(
            line,
            Box::new(move |t| {
                let read = Exam { failed, ..teach::exam(t.bench, &t.kept().trials, &session) };
                let (state, progress) = (judging::trust_now(t), teach_steps::of(t.bench, t.kept(), &name));
                then(move |s, _| {
                    s.teach.exam = Some(read);
                    let Some(sat) = s.asks.sitting.take() else { return };
                    if s.page_of().as_ref() == Some(&sat.of) {
                        (s.teach.state, s.teach.progress) = (Some(state), Some(progress));
                    }
                })
            }),
        );
    }

    /// The deck and the opponent the page's hands are of.
    pub(super) fn page_of(&self) -> Option<(String, Option<String>)> {
        self.log.as_ref().map(|log| (log.deck.clone(), log.opponent.clone()))
    }

    /// The thread the exam is on.
    pub(super) fn exam_line(&self) -> Option<u64> {
        self.asks.sitting.as_ref().map(|sitting| sitting.line)
    }

    /// The deck `id` is gone, and its hands: an exam on them would write the file again.
    pub(super) fn forget_exam(&mut self, id: &str) {
        if self.asks.sitting.as_ref().is_some_and(|sitting| sitting.of.0 == id) {
            (self.asks.sitting, self.teach.exam) = (None, None);
        }
    }

    /// Whether Ai is sitting its exam.
    pub(super) fn is_sitting(&self) -> bool {
        self.asks.sitting.is_some()
    }

    /// When the rubric's file last changed, a little late rather than early.
    fn rubric_at(&self, app: &App) -> Option<i64> {
        let (deck, opponent) = self.target()?;
        let file = app.folder.as_ref()?.file_path(&shootout_paths::rubric(&deck, opponent.as_deref())).ok()?;
        let since = file.metadata().ok()?.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
        rubric::file_time(i64::try_from(since.as_millis()).ok()?)
    }

    /// What Ai has answered taken in. Whether anything had.
    pub(super) fn hear(&mut self, app: &mut App) -> bool {
        let read = self.hear_reading(app);
        let sat = self.hear_exam(app);
        let compared = self.hear_comparing(app);
        self.hear_judging(app) || read || sat || compared
    }
}

#[cfg(test)]
mod tests {
    use neue_core::json::{self, Element};
    use neue_core::shootout::teach::hand_kinds::HandKind;

    use super::*;

    /// B727: of two hands only the side counts, whatever else the model says; and a rated hand takes no side.
    #[test]
    fn a_rating_given_beside_a_side_is_no_answer() {
        let brief = |compare| JudgeBrief {
            text: "A hand.".into(),
            examples: Vec::new(),
            rubric: None,
            predicted: None,
            kind: HandKind { first: true, starter: true, interaction: None },
            print: "print".into(),
            asked: 0,
            alone: true,
            compare,
            rubric_at: None,
        };
        let Ok(Element::Object(both)) = json::parse(r#"{"answer":"3","prefer":"left","sure":0.7}"#) else {
            unreachable!("an object")
        };
        let side = verdict(&brief(true), &both, "made-up").expect("read");
        assert_eq!((side.answer, side.prefer.as_deref()), (None, Some("left")));
        let rated = verdict(&brief(false), &both, "made-up").expect("read");
        assert!(rated.answer.is_some() && rated.prefer.is_none(), "{rated:?}");
    }
}
