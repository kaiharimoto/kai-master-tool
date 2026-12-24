//! The exam, sat (`ai/course/CourseExams.kt`): every held-out replay of a course turned into the author's turns, a few dozen of
//! them asked, each in a conversation of its own with what Ai learned and nothing of what comes after, and its answer graded by
//! the app against the author's plays. The control sits the same positions with nothing learned.
//!
//! - **It is blind.** Never on Codex, whose shell reads the disk, and never on another connection than the one it began on.
//! - **It asks one state of knowledge.** It never sits beside a study, and a sitting stopped before is gone on from only by the
//!   same model with the same thought and the same things learned.
//! - Each answer is kept as it is given.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use neue_core::ai::blind_work;
use neue_core::ai::chat::ToolResult;
use neue_core::ai::course::course::{self, ChapterState, Course, ReplayRef};
use neue_core::ai::course::db_replay::{self, DbReplay};
use neue_core::ai::course::replay_stats::Entry;
use neue_core::ai::course::study_chunks;
use neue_core::ai::evidence::ledger;
use neue_core::ai::exam::author_exam::{self as exam, ExamAnswer, ExamRun, Point, SHOWS_HAND, Sitting};
use neue_core::ai::exam::exam_brief;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_budget::{self, Focus};
use neue_core::ai::providers::providers;
use neue_core::ai::tool_spec::{ToolSpec, objects, string};
use neue_core::duel::ai::{duel_guide, strength};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::stored::generated::AiConnection;

use super::engine::{Engine, Trouble};
use super::halt::{Halt, held};
use super::step::{Local, Step};
use super::{Studies, words};
use crate::ai::crews;
use crate::ai::crews::learns::Holding;
use crate::effects;
use crate::shell::App;
use crate::tools::{learn, units};

/// `STEPS`: the rounds a position may take at Fast; Strong and Max take more.
const STEPS: usize = 12;

/// What the person sees of the exams.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sat {
    /// One is sat now.
    pub running: bool,
    /// What it is doing, or how the last sitting went.
    pub line: String,
    /// The course the line is about: another course's strip never shows it.
    pub course: String,
    /// The one that runs, or ran last, is the control.
    pub control: bool,
}

/// `CourseExams`.
#[derive(Default)]
pub(super) struct Exams {
    sat: Arc<Mutex<Sat>>,
    job: Option<(Halt, Arc<AtomicBool>, String)>,
}

/// One sitting, with what was read of the app as it began.
struct Sits {
    engine: Arc<Engine>,
    sat: Arc<Mutex<Sat>>,
    halt: Halt,
    course: Course,
    control: bool,
    guide: String,
    /// The proofs of the guide's numbers with what is stale now marked, to be written down as they are first read.
    proofs: Option<String>,
    playbook: usize,
    strength: String,
}

/// How a sitting ended, when it did not end in a result: said on its line.
type Ended = Result<String, Trouble>;

impl Exams {
    pub(super) fn sat(&self) -> Sat {
        held(&self.sat).clone()
    }

    pub(super) fn runs(&self) -> bool {
        self.job.as_ref().is_some_and(|(_, over, _)| !over.load(Ordering::SeqCst))
    }

    /// `stop()`.
    pub(super) fn stop(&self) {
        if let Some((halt, ..)) = &self.job {
            halt.stop();
        }
    }
}

/// Why an exam cannot be sat now, `going` while a study runs or waits for its login; none when it can.
pub fn waits(app: &App, going: bool) -> Option<String> {
    if going {
        let why = "The study is going: the exam waits until it is paused or done, so it asks one state of knowledge.";
        return Some(why.into());
    }
    let provider = app.settings().ai.connection().map(|c| c.provider.as_str());
    blind_work::refusal(provider, "The exam")
}

impl Studies {
    /// `exams.refusal(course)`: why its exam cannot be sat now.
    pub fn exam_refusal(&self, app: &App) -> Option<String> {
        waits(app, self.runs() || self.shown().awaiting_login)
    }

    /// What the person sees of the exams.
    pub fn exam(&self) -> Sat {
        self.exams.sat()
    }

    /// Whether an exam is sat now.
    pub fn sits(&self) -> bool {
        self.exams.runs()
    }

    /// `sitsOn(deck)`: whether a sitting of the deck's exam runs now.
    pub fn sits_on(&self, deck: &str) -> bool {
        self.exams.runs() && self.exams.job.as_ref().is_some_and(|(_, _, its)| its == deck)
    }

    /// `results(deck)`: every sitting of the deck's.
    pub fn exam_results(&self, deck: &str) -> Vec<ExamRun> {
        self.engine.as_ref().map(|e| exam::read(e.read(&exam::path(deck)).as_deref())).unwrap_or_default()
    }

    /// `last(course, control)`: the latest sitting of the course of the kind asked.
    pub fn last_exam(&self, course: &Course, control: bool) -> Option<ExamRun> {
        let its = |r: &ExamRun| (r.course == course.id || kotlin::is_blank(&r.course)) && r.control == control;
        self.exam_results(&course.deck_id).into_iter().rfind(its)
    }

    /// `start(course, control)`: its exam sat, or the control: the same positions with nothing learned.
    pub fn sit(&mut self, app: &mut App, course: &Course, control: bool) {
        let Some(engine) = self.engine.clone().filter(|_| !self.exams.runs()) else { return };
        // The exam reads the deck's playbook and guide: never while a study, a sleep or a crew's worker writes them.
        let mut holding = None;
        let refused = self.exam_refusal(app).or_else(|| {
            let learns = crews::learns(app)?;
            match learns.sits(&course.id, &course.deck_id) {
                Ok(held) => holding = Some(held),
                Err(why) => return Some(format!("The exam waits: {why}.")),
            }
            None
        });
        let line = match &refused {
            Some(why) => why.clone(),
            None if control => "Starting the control\u{2026}".into(),
            None => "Starting the exam\u{2026}".into(),
        };
        let sat = Sat { running: refused.is_none(), line, course: course.id.clone(), control };
        *held(&self.exams.sat) = sat;
        engine.wake();
        if refused.is_some() {
            return;
        }
        super::give(app, &engine);
        // The control is told nothing learned: what it plays is the deck's cards and the rules alone.
        let (guide, proofs) = if control { Default::default() } else { guide(app, &engine, &course.deck_id) };
        let playbook = if control { 0 } else { learn::view(app, &course.deck_id).map_or(0, |book| book.entries.len()) };
        let sits = Sits {
            engine,
            sat: Arc::clone(&self.exams.sat),
            halt: Halt::default(),
            course: course.clone(),
            control,
            guide,
            proofs,
            playbook,
            strength: app.settings().duel.ai_strength.clone(),
        };
        let (halt, over, waker) = (sits.halt.clone(), Arc::new(AtomicBool::new(false)), app.waker.clone());
        let ends = Arc::clone(&over);
        let sitting = move || {
            struct Over(Arc<AtomicBool>, Arc<Mutex<Sat>>, crate::shell::Waker, Option<Holding>);
            impl Drop for Over {
                fn drop(&mut self) {
                    self.3 = None;
                    // Over before it is shown to be: whoever sees that it is may sit another at once.
                    self.0.store(true, Ordering::SeqCst);
                    held(&self.1).running = false;
                    self.2.wake();
                }
            }
            let _over = Over(ends, Arc::clone(&sits.sat), waker, holding);
            let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| sits.through()));
            sits.says(match ended {
                Ok(Ok(line)) => line,
                Ok(Err(Trouble::Halted)) => "The exam was stopped.".into(),
                Ok(Err(why)) => format!("The exam stopped: {}", words(why)),
                Err(_) => "The exam stopped: it could not go on.".into(),
            });
        };
        match thread::Builder::new().name("an exam".into()).stack_size(16 << 20).spawn(sitting) {
            Ok(_) => self.exams.job = Some((halt, over, course.deck_id.clone())),
            Err(why) => {
                let mut sat = held(&self.exams.sat);
                (sat.running, sat.line) = (false, format!("The exam stopped: {why}"));
            }
        }
    }

    /// `exams.stop()`: what was answered is kept, and the next sitting goes on from there.
    pub fn stop_exam(&self) {
        self.exams.stop();
    }
}

/// `guideForPrompt(deck)`: the deck's guide as Ai reads it, each entry with a number wearing what its proof says now. A number
/// computed on another deck than the builder's is marked stale here, and the ledger as it is then comes with it.
fn guide(app: &App, engine: &Engine, deck: &str) -> (String, Option<String>) {
    let entries = engine.read(&ai_memory::path(MemoryKind::Guide, Some(deck)));
    let entries = entries.map(|text| ai_memory::parse(&text).entries).unwrap_or_default();
    if entries.is_empty() {
        return Default::default();
    }
    let kept = ledger::read(engine.read(&ledger::path(deck)).as_deref());
    let (mut proofs, mut marked) = (kept.clone(), None);
    let state = &app.builder;
    if state.deck_id.as_deref() == Some(deck) && !kept.is_empty() {
        let by_id = |id: CardId| state.cards.by_id(id);
        let codes: Vec<i32> = state.deck.main.iter().chain(&state.deck.extra).map(|c| c.0).collect();
        let pool = std::rc::Rc::new((*state.cards).clone());
        let library = effects::trust(app.folder.as_ref(), &pool).library(&codes);
        let now = ledger::fingerprint(&state.deck, Some(&by_id));
        proofs = ledger::stale_against(&kept, &now, Some(&library), &[ledger::fingerprint_v1(&state.deck)]);
        marked = if proofs == kept { None } else { ledger::write(&proofs).ok() };
    }
    let said: Vec<String> = ledger::annotate(&entries, &proofs).iter().map(|e| format!("- {e}")).collect();
    (said.join("\n"), marked)
}

/// `tableGuide(guide)`: what fits the table of it.
fn table_guide(guide: &str) -> String {
    let entries = duel_guide::entries(guide);
    if entries.is_empty() {
        return guide.to_string();
    }
    let budget = i32::try_from(duel_guide::GUIDE_BUDGET).unwrap_or(i32::MAX);
    memory_budget::pick(&entries, budget, &Focus::default(), MemoryKind::Guide, "guide").lines()
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

impl Engine {
    /// `positions(course)`: the positions the course's exam asks, and the author they are asked of; none until a held-out
    /// replay has been read.
    fn positions(&self, course: &Course) -> Result<(Option<String>, Vec<Point>), Trouble> {
        let read = |r: &&ReplayRef| matches!(r.state, ChapterState::Read | ChapterState::Noted);
        let parsed: Vec<(&ReplayRef, DbReplay, String)> = course
            .replays
            .iter()
            .filter(read)
            .filter_map(|r| {
                let raw = self.read(&course::replay_raw_path(&course.id, r.n))?;
                Some((r, db_replay::parse(&raw)?, raw))
            })
            .collect();
        let entries = |all: bool| -> Vec<Entry> {
            let of = parsed.iter().filter(|(r, ..)| all || !r.exam);
            of.map(|(r, d, _)| Entry { n: r.n, chapter: r.chapter, replay: d.clone() }).collect()
        };
        // The course's author when they play under that name; else the player in the most replays, and only with a lead.
        let mut players = parsed.iter().flat_map(|(_, d, _)| &d.players);
        let named = if kotlin::is_blank(&course.author) {
            None
        } else {
            players.find(|p| kotlin::equals_ignore_case(p, &course.author)).cloned()
        };
        let author = named.or_else(|| exam::lead(&entries(false))).or_else(|| exam::lead(&entries(true)));
        let Some(author) = author else { return Ok((None, Vec::new())) };
        // Never a duel the study read through another course of the deck: it would be remembered, not worked out.
        let studied = self.studied(course);
        let mut points = Vec::new();
        for (r, d, raw) in &parsed {
            if r.exam && db_replay::id(&r.url).is_none_or(|id| !studied.contains(&id)) {
                points.extend(exam::points(r.n, d, &author, Some(raw)).map_err(|why| why.to_string())?);
            }
        }
        Ok((Some(author), exam::pick(&points, exam::MAX_POINTS)))
    }
}

impl Sits {
    fn says(&self, line: String) {
        held(&self.sat).line = line;
        self.engine.wake();
    }

    fn notes(&self, place: &str, title: &str, text: &str) {
        let now = self.engine.ways.now();
        self.engine.monitored(|m| m.note("exam", place, title, text, now));
    }

    /// What it asks and how, or why there is nothing to ask.
    fn paper(&self) -> Result<Result<Paper, String>, Trouble> {
        let (engine, course) = (&self.engine, &self.course);
        let (author, points) = engine.positions(course)?;
        let Some(author) = author else {
            return Ok(Err("No held-out replay has been read yet, or no one player is in most of them: the exam is ready once the study has read more.".into()));
        };
        if points.is_empty() {
            return Ok(Err(format!(
                "The held-out replays read so far have no turn of {author}'s that plays a card: nothing to ask yet."
            )));
        }
        let given = engine.given();
        let Some(connection) = given.prefs.connection().cloned() else {
            return Err(format!("{} has no connection set up.", given.name).into());
        };
        if let Some(proofs) = &self.proofs {
            // One that cannot be written is read as stale all the same.
            let _ = engine.write(&ledger::path(&course.deck_id), proofs);
        }
        let provider = providers::by_id(Some(&connection.provider));
        let own = given.prefs.effort.clone();
        let usual = provider.map_or("", |p| p.default_effort);
        let fallback = if kotlin::is_blank(&own) { usual } else { &own };
        let effort = strength::effort(&self.strength, provider.map_or(&[], |p| p.efforts), fallback).to_string();
        let guide = if self.control { String::new() } else { table_guide(&self.guide) };
        let soul = engine.soul(&given.name);
        let system = exam_brief::system(&given.name, &soul, &course.deck_name, &guide, self.control);
        let allowed = exam_brief::tools_for(self.control);
        let mut offered: Vec<ToolSpec> = given.tools.into_iter().filter(|t| allowed.contains(&&*t.name)).collect();
        offered.push(exam_brief::answer());
        let now = Sitting {
            deck_id: course.deck_id.clone(),
            model: connection.model.clone(),
            effort,
            course: course.id.clone(),
            playbook: count(self.playbook),
            guide: count(kotlin::length(&self.guide)),
            version: SHOWS_HAND,
            control: self.control,
        };
        let (what, low) = if self.control { ("Control", "control") } else { ("Exam", "exam") };
        let (name, started) = (given.name, engine.ways.now());
        Ok(Ok(Paper { author, points, connection, name, system, offered, now, started, what, low }))
    }

    /// The answers of a sitting stopped before, when this one goes on from it; one set aside is said so.
    fn had(&self, paper: &Paper) -> Result<Vec<ExamAnswer>, Trouble> {
        let course = &self.course;
        // One sitting a course; the deck's old file is read when the course's own has nothing. The control never had an old one.
        let own = self.engine.known(&self.sitting())?;
        let old = if self.control { None } else { self.engine.read(&exam::old_sitting_path(&course.deck_id)) };
        let found = exam::read_sitting(own.as_deref(), old.as_deref());
        if let Some(why) = exam::afresh(found.as_ref(), &paper.now)
            && found.as_ref().is_some_and(|f| !f.answers.is_empty() && f.course == course.id)
        {
            self.notes(paper.low, "Begins again", &why);
        }
        let ids: Vec<String> = paper.points.iter().map(Point::id).collect();
        Ok(exam::resume(found.as_ref(), &paper.now, &ids))
    }

    /// Where its answers are kept until it is done.
    fn sitting(&self) -> String {
        exam::sitting_path(&self.course.deck_id, &self.course.id, self.control)
    }

    /// `sit(course, control)`: to its end; what its line says then.
    fn through(&self) -> Ended {
        let paper = match self.paper()? {
            Ok(paper) => paper,
            Err(line) => return Ok(line),
        };
        let mut answers = self.had(&paper)?;
        let (of, what, low) = (paper.points.len(), paper.what, paper.low);
        let (mut at, mut tries) = (0, 0);
        while let Some(p) = paper.points.get(at) {
            if answers.iter().any(|a| a.id == p.id()) {
                at += 1;
                continue;
            }
            let place = format!("replay {}, game {}, turn {}", p.replay, p.game, p.turn);
            self.says(format!("{what}: position {} of {of} \u{2014} {place}", at + 1));
            self.engine.reads(&format!("{what} \u{b7} {place} (as {} saw it)", paper.author), &p.context, "exam");
            if let Some(why) = self.moved(&paper) {
                return Ok(why);
            }
            let answer = match self.asks(&paper, p) {
                Ok(answer) => answer,
                Err(Trouble::Halted) => return Err(Trouble::Halted),
                // Stopped by the model or the network: the same position again after a wait, never counted as missed.
                Err(why) => {
                    let auth = matches!(&why, Trouble::Failed { auth: true, .. });
                    let why = words(why);
                    tries += 1;
                    if study_chunks::gives_up(study_chunks::kind(&why, auth, false), tries) {
                        let again = if self.control { "Sit the control again" } else { "Take the exam again" };
                        return Ok(format!(
                            "The {low} stopped at position {} of {of}: {why}. {again} to go on from there.",
                            at + 1
                        ));
                    }
                    let wait = study_chunks::wait_ms(tries);
                    let note = study_chunks::note(&why, wait / 60_000);
                    self.says(format!("{what}, position {} of {of}: {note}", at + 1));
                    if !self.engine.ways.rest(wait, &self.halt) {
                        return Err(Trouble::Halted);
                    }
                    continue;
                }
            };
            (at, tries) = (at + 1, 0);
            let a = graded(p, answer);
            let said = shown(&paper, p, &a);
            let first = match (a.missed, a.first) {
                (true, _) => "No answer",
                (_, true) => "Same first play as the author",
                _ => "A different first play",
            };
            answers.push(a);
            let text = exam::write_sitting(&paper.run(paper.started, answers.clone())).map_err(|why| why.what)?;
            self.engine.write(&self.sitting(), &text)?;
            self.notes(&place, first, &said);
        }
        self.closes(&paper, answers)
    }

    /// Why it may not go on: the connection is the one it began on, and the rest is never sat by another model under its name.
    fn moved(&self, paper: &Paper) -> Option<String> {
        let prefs = self.engine.given().prefs;
        let set = prefs.connection();
        let (id, model) = (set.map(|c| &*c.id), set.map(|c| &*c.model));
        let provider = set.map(|c| &*c.provider);
        let (was, low) = (&paper.connection, format!("The {}", paper.low));
        blind_work::pin_refusal(&was.id, &was.model, id, model, provider, &low)
    }

    /// One position, in a conversation of its own: what it answered, none when it ended without a word of it.
    fn asks(&self, paper: &Paper, p: &Point) -> Result<Option<Plan>, Trouble> {
        let kept: Arc<Mutex<Option<Plan>>> = Arc::default();
        let hears = Arc::clone(&kept);
        let local: Local = Arc::new(move |call| {
            if call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name) != exam_brief::answer().name {
                return None;
            }
            let card = |o: &Object| string(o, "card").map(|c| kotlin::trim(c).to_string());
            let plays =
                objects(&call.input, "plays").iter().filter_map(|o| card(o)).filter(|c| !c.is_empty()).collect();
            let why = string(&call.input, "why").unwrap_or_default().to_string();
            *held(&hears) = Some(Plan { plays, why });
            Some(ToolResult::new(&call.id, &call.name, "Answer kept. That is all for this position."))
        });
        let course = &self.course;
        let step = Step {
            course: course.id.clone(),
            deck: (course.deck_id.clone(), course.deck_name.clone()),
            system: paper.system.clone(),
            brief: exam_brief::ask(p),
            offered: paper.offered.clone(),
            effort: paper.now.effort.clone(),
            rounds: strength::steps(&self.strength, STEPS),
            room: None,
            unit: None,
            connection: Some(paper.connection.clone()),
            trace: "study",
        };
        let ended = self.engine.converse(step, &self.halt, local);
        match (ended, held(&kept).take()) {
            (Err(Trouble::Halted), _) => Err(Trouble::Halted),
            (Err(why), None) => Err(why),
            (_, answer) => Ok(answer),
        }
    }

    /// Every position answered: the sitting put with the others, and what it says beside them.
    fn closes(&self, paper: &Paper, mut answers: Vec<ExamAnswer>) -> Ended {
        let (engine, course) = (&self.engine, &self.course);
        // In the positions' order, whichever sitting answered them.
        answers.sort_by_key(|a| paper.points.iter().position(|p| p.id() == a.id));
        let run = paper.run(engine.ways.now(), answers);
        let path = exam::path(&course.deck_id);
        // Those there that cannot be read are not none: this sitting is never written over them.
        let before = exam::read(engine.known(&path)?.as_deref());
        let mut all = before.clone();
        all.push(run.clone());
        engine.write(&path, &exam::write(&all).map_err(|why| why.what)?)?;
        engine.remove(&self.sitting());
        // The deck's old sitting, when it was this course's, is done with too.
        let old = exam::old_sitting_path(&course.deck_id);
        let mine = || exam::read_sitting(engine.read(&old).as_deref(), None).is_some_and(|s| s.course == course.id);
        if !self.control && mine() {
            engine.remove(&old);
        }
        // Beside the course's last sitting of its kind, of this exam when there is one, and the latest of the other kind.
        let mine: Vec<&ExamRun> =
            before.iter().filter(|r| r.course == course.id || kotlin::is_blank(&r.course)).collect();
        let alike = |r: &&&ExamRun| r.control == self.control;
        let last = mine.iter().rfind(|r| alike(r) && r.version == run.version).or_else(|| mine.iter().rfind(alike));
        let other = mine.iter().rfind(|r| r.control != self.control && r.version == run.version);
        Ok(exam::compare(&run, last.copied(), other.copied()))
    }
}

/// An answer: the plays, and why.
struct Plan {
    plays: Vec<String>,
    why: String,
}

/// What a sitting asks, and how.
struct Paper {
    author: String,
    points: Vec<Point>,
    connection: AiConnection,
    name: String,
    system: String,
    offered: Vec<ToolSpec>,
    now: Sitting,
    started: i64,
    what: &'static str,
    low: &'static str,
}

impl Paper {
    /// The sitting as it is written down.
    fn run(&self, at: i64, answers: Vec<ExamAnswer>) -> ExamRun {
        let now = self.now.clone();
        ExamRun {
            at,
            deck_id: now.deck_id,
            course: now.course,
            model: now.model,
            effort: now.effort,
            playbook: now.playbook,
            guide: now.guide,
            answers,
            version: now.version,
            control: now.control,
        }
    }
}

/// An answer beside the author's plays, for the monitor.
fn shown(paper: &Paper, p: &Point, a: &ExamAnswer) -> String {
    let mine = a.answer.join(" \u{2192} ");
    let mine = if kotlin::is_blank(&mine) { "\u{2014}" } else { &mine };
    let mut said = format!("{}: {mine}\n{}: {}", paper.name, paper.author, a.target.join(" \u{2192} "));
    if let Some(hand) = &p.hand {
        said += &format!("\nHand shown: {}", hand.words());
    }
    if !kotlin::is_blank(&a.why) {
        said += &format!("\nWhy: {}", a.why);
    }
    said
}

/// One position's result: with the hand it showed, and the author's whole turn.
fn graded(p: &Point, answer: Option<Plan>) -> ExamAnswer {
    let hand = p.hand.as_ref().map(|h| h.named.clone());
    let blank = ExamAnswer {
        id: p.id(),
        replay: p.replay,
        game: p.game,
        turn: p.turn,
        target: p.cards(),
        answer: Vec::new(),
        first: false,
        recall: 0.0,
        precision: 0.0,
        why: String::new(),
        missed: false,
        order: None,
        held_back: None,
        hand,
    };
    let Some(Plan { plays, why }) = answer else { return ExamAnswer { missed: true, ..blank } };
    let g = exam::grade(&blank.target, &plays, blank.hand.as_deref(), &p.played);
    ExamAnswer {
        answer: plays,
        first: g.first,
        recall: g.recall,
        precision: g.precision,
        why: units(&why, 800),
        order: g.order,
        held_back: g.held_back,
        ..blank
    }
}
