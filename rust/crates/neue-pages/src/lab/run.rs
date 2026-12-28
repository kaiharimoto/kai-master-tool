//! A trial walked, and one run of one arm (`LabRun.kt`): the shipped write run made again from the trial's snapshot, with the arm's
//! variant applied here alone, on a model of its own, answered by [`LabHost`]. It stops at the run's budget, and is void when
//! another of Ai's runs starts beside it.

use std::cell::RefCell;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::agent_loop::{AgentEvent, AgentLoop, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{ChatTurn, Role, ToolResult, ToolUse, Usage};
use neue_core::ai::evidence::ledger;
use neue_core::ai::held;
use neue_core::ai::lab::guide_measures::{self, Against};
use neue_core::ai::lab::harness_variant::{self, HarnessVariant};
use neue_core::ai::lab::lab_book::{self, Beside};
use neue_core::ai::lab::lab_judge::{self, API, Judged};
use neue_core::ai::lab::lab_snapshot::LabSnapshot;
use neue_core::ai::lab::lab_trial::{
    BUDGET, DONE, FAILED, LabPaths, OUT_OF_STEPS, RunRecord, STOPPED, TrialPlan, VOID,
};
use neue_core::ai::lab::{
    lab_briefs, lab_budget, lab_facts, lab_history, lab_prompt, lab_start, lab_tools, lab_verify, lab_wire,
};
use neue_core::ai::memory::ai_memory;
use neue_core::ai::providers::prices;
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::skills::skills::{self, Skill};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::tool_tiers;
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::kotlin;
use neue_core::kotlinx;
use neue_core::stored::generated::{AiConnection, AiPrefs, LabPrefs};

use super::bench::Bench;
use super::files::run_name;
use super::host::{LabHost, Own};
use crate::shell::App;
use crate::study::halt::{Halt, held};
use crate::study::ways::{Runners, Wanted};
use crate::tools::{Calls, units};

/// A trial under way.
pub(super) struct Walk {
    pub bench: Arc<Bench>,
    pub plan: TrialPlan,
    pub snap: LabSnapshot,
    pub connection: AiConnection,
    pub halt: Halt,
    pub calls: Calls,
}

/// What the window says before a run begins.
pub(super) struct Before {
    /// What else of Ai's is running.
    pub busy: Option<String>,
    pub lab: LabPrefs,
    pub ai: AiPrefs,
    /// The trial's deck as it is now.
    pub print: Option<String>,
    /// The judge's connection.
    pub judge: Option<AiConnection>,
}

/// A count as an index has it.
fn whole(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// It was stopped.
pub(super) struct Halted;

/// `cents(usage, served)`: at list price; none when no price is known.
fn cents(connection: &AiConnection, usage: &Usage, served: &str) -> Option<f64> {
    let model = if kotlin::is_blank(served) { &connection.model } else { served };
    let price = |model: &str| prices::of(&connection.provider, model);
    price(model).or_else(|| price(&connection.model)).map(|p| prices::cost(p, usage) * 100.0)
}

/// `LabStart.own(startOf(snap), book)`: what a run wrote, and not the chapters it was handed.
pub(super) fn own_of(snap: &LabSnapshot, book: &GuideBook) -> GuideBook {
    lab_start::own(guide_book::read(snap.book.as_deref()).as_ref(), book)
}

/// `Labs.reading` written beside the runs. One that cannot be written is logged, never the end of the trial that made it.
pub(super) fn write_reading(bench: &Bench, plan: &TrialPlan) {
    if let Some(reading) = super::reading_of(&bench.files, plan)
        && let Err(why) = bench.files.keep(&LabPaths::reading(&plan.id), &reading)
    {
        bench.log("error", &plan.id, "", &format!("the reading was not written: {why}"));
    }
}

impl Walk {
    /// `runTrial(…)`: every run not made yet, in the trial's order.
    pub fn through(&self) -> Result<(), Halted> {
        let (bench, plan) = (&self.bench, &self.plan);
        bench.log("started", &plan.id, "", "");
        for (seq, (pair, arm)) in (0..).zip(plan.order()) {
            let dir = LabPaths::run(&plan.id, seq, &arm);
            if bench.files.run(&dir).is_some_and(|r| r.counts()) {
                continue;
            }
            let run = format!("{seq}-{arm}");
            let refused = |why: &str| bench.log("refused", &plan.id, &run, why);
            let (deck, judge) = (plan.deck_id.clone(), plan.judge.clone());
            let before = bench.main.ask(&self.halt, move |app| super::before(app, &deck, &judge)).ok_or(Halted)?;
            if let Some(why) = &before.busy {
                refused(&format!("paused: {why}"));
                return Ok(());
            }
            if let Some(why) = lab_budget::start_refusal(&before.lab, &bench.files.day(&bench.today())) {
                refused(&why);
                return Ok(());
            }
            if before.print.as_ref() != Some(&plan.deck_print) {
                refused("the deck changed since the trial was made: make a new trial");
                return Ok(());
            }
            let Some(variant) = bench.files.variant(&arm) else {
                refused(&format!("no variant {arm}"));
                return Ok(());
            };
            held(&bench.stands).running = Some((plan.id.clone(), run.clone()));
            let record = Run { walk: self, variant, before: &before, pair, seq, dir }.made()?;
            let why = if kotlin::is_blank(&record.why) { String::new() } else { format!(": {}", record.why) };
            let spent = lab_budget::tokens(&record.usage);
            let words = format!("{}{why} \u{b7} {} rounds \u{b7} {spent} tokens", record.end, record.rounds);
            bench.log("ended", &plan.id, &run, &words);
            if record.end == VOID {
                bench.log("void", &plan.id, &run, &record.why);
                return Ok(());
            }
            if let Some(judge) = &before.judge {
                self.judges(judge, &before.ai, pair)?;
            }
        }
        write_reading(bench, plan);
        bench.log("finished", &plan.id, "", "");
        Ok(())
    }

    /// `judgePair(…)`: a pair read blind in both orders, once both its runs count.
    fn judges(&self, judge: &AiConnection, ai: &AiPrefs, pair: i32) -> Result<(), Halted> {
        let (bench, plan) = (&self.bench, &self.plan);
        let runs = bench.files.runs(&plan.id);
        let of = |arm: &str| {
            let run = runs.iter().map(|(r, _)| r).find(|r| r.pair == pair && r.counts() && r.arm == arm)?;
            Some((run.arm.clone(), own_of(&self.snap, &bench.files.book(&plan.id, &run_name(run))?)))
        };
        let (Some(a), Some(b)) = (of(&plan.arms[0]), of(&plan.arms[1])) else { return Ok(()) };
        if bench.files.judged(&plan.id).iter().any(|j| j.pair == pair) {
            return Ok(());
        }
        let (one, two) = if lab_judge::first_of(plan.seed, pair, &plan.arms) == a.0 { (a, b) } else { (b, a) };
        let session = format!("lab-{}-judge-{pair}", plan.id);
        let first = self.verdict(judge, ai, (&one, &two), &session)?;
        let second = match first.gone {
            None => self.verdict(judge, ai, (&two, &one), &session)?,
            Some(_) => Verdict { spent: Usage::default(), ..first.clone() },
        };
        let spent = first.spent.plus(&second.spent);
        let price = prices::of(&judge.provider, &judge.model).map(|p| prices::cost(p, &spent) * 100.0);
        self.spends(&spent, price);
        // One asked no more has read nothing: the pair waits, and is never kept as read without a verdict.
        if let Some(why) = &second.gone {
            bench.log("refused", &plan.id, &format!("pair {pair}"), &format!("not judged: {why}"));
            return Ok(());
        }
        let or_none = |said: &Option<String>| said.clone().unwrap_or_else(|| "none".into());
        let mut all = bench.files.judged(&plan.id);
        let weak = plan.judge_weak();
        all.push(Judged {
            pair,
            first: or_none(&first.teaches),
            second: or_none(&second.teaches),
            why_first: first.why,
            why_second: second.why,
            model: judge.model.clone(),
            reads_first: or_none(&first.reads),
            reads_second: or_none(&second.reads),
            judge: API.into(),
            weak,
        });
        if let Err(why) = bench.files.insist(&LabPaths::judged(&plan.id), &all) {
            bench.log("error", &plan.id, "", &format!("the judge's reading was not written: {why}"));
        }
        let said = |v: &Option<String>| v.clone().unwrap_or_else(|| "no verdict".into());
        let weak = if weak { " (weak: the writer's own connection)" } else { "" };
        let words = format!("{} / {}{weak}", said(&first.teaches), said(&second.teaches));
        bench.log("judged", &plan.id, &format!("pair {pair}"), &words);
        Ok(())
    }

    /// `LabRun.judge(…)`: the two books in the order given, on a model of its own, with no tools and one round.
    fn verdict(
        &self,
        judge: &AiConnection,
        ai: &AiPrefs,
        (first, second): (&(String, GuideBook), &(String, GuideBook)),
        session: &str,
    ) -> Result<Verdict, Halted> {
        let brief = lab_judge::brief(&self.snap.deck(), &first.1, &second.1);
        let history = vec![ChatTurn::user(&brief, None, 0, Vec::new())];
        let mut request = TurnRequest::new(lab_judge::INSTRUCTIONS, history, Vec::new());
        request.model.clone_from(&judge.model);
        let (mut said, mut spent, mut gone) = (String::new(), Usage::default(), None);
        let mut agent = self.agent(1);
        // A judge that cannot be reached says nothing: no verdict.
        if let Ok(model) = self.bench.ways.model(self.wanted(judge, ai, ("lab-judge", session.into()), false)) {
            let (mut backend, mut trace) = (model.backend, model.trace);
            let _ = agent.run(&mut *backend, &mut NoTools, &request, &mut |event| {
                trace(&event);
                match event {
                    AgentEvent::Appended(turn) if turn.role == Role::Assistant && !kotlin::is_blank(&turn.text()) => {
                        said = turn.text();
                    }
                    AgentEvent::Done { usage, .. } => spent = usage,
                    AgentEvent::Failed { message, .. } if held::ends(&message) => gone = Some(message),
                    _ => {}
                }
                if self.halt.stopped() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
            });
            drop((backend, model.held));
        }
        if self.halt.stopped() {
            return Err(Halted);
        }
        let won = |key: &str| lab_judge::winner(lab_judge::verdict(&said, key).as_deref(), &first.0, &second.0);
        Ok(Verdict { teaches: won("teaches"), reads: won("reads"), why: units(&said, 600), spent, gone })
    }

    fn wanted(&self, connection: &AiConnection, ai: &AiPrefs, of: (&'static str, String), effort: bool) -> Wanted {
        // Never a command-line app: a lab run answers every tool itself.
        let runners: Runners = Arc::new(|| Box::new(NoTools) as Box<dyn ToolRunner>);
        let (connection, prefs, halt) = (connection.clone(), ai.clone(), self.halt.clone());
        Wanted { connection, prefs, offered: Vec::new(), runners, of, halt, sends_effort: effort }
    }

    fn agent(&self, rounds: usize) -> AgentLoop {
        let (clock, waits, stops) = (Arc::clone(&self.bench.ways), Arc::clone(&self.bench.ways), self.halt.clone());
        AgentLoop {
            max_steps: rounds,
            now: Box::new(move || clock.now()),
            sleep: Box::new(move |ms| {
                // One cut short is heard by the next thing asked.
                waits.rest(ms, &stops);
            }),
            ..AgentLoop::default()
        }
    }

    /// The day's spend counted.
    fn spends(&self, usage: &Usage, price: Option<f64>) {
        let (files, today) = (&self.bench.files, self.bench.today());
        let day = lab_budget::add(&files.day(&today), &today, usage, price);
        if let Err(why) = files.insist(LabPaths::SPEND, &day) {
            self.bench.log("error", &self.plan.id, "", &format!("the day's spend was not written: {why}"));
        }
    }
}

/// A judge's reading of one order.
#[derive(Clone)]
struct Verdict {
    teaches: Option<String>,
    reads: Option<String>,
    why: String,
    spent: Usage,
    /// Why it may be asked no more.
    gone: Option<String>,
}

struct NoTools;

impl ToolRunner for NoTools {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let mut no = ToolResult::new(&call.id, &call.name, "No tools here.");
        no.is_error = true;
        Ok(no)
    }
}

/// One run of one arm.
struct Run<'a> {
    walk: &'a Walk,
    variant: HarnessVariant,
    before: &'a Before,
    pair: i32,
    seq: i32,
    dir: String,
}

/// What a run came to as it went.
#[derive(Default)]
struct Went {
    usage: Usage,
    rounds: i32,
    served: String,
    end: String,
    why: String,
    verified: bool,
    first_chapter: i32,
    started: i64,
}

impl Run<'_> {
    /// `runOne(…)`: run, and its record, transcript and measures written, however it ended.
    fn made(&self) -> Result<RunRecord, Halted> {
        let (walk, plan) = (self.walk, &self.walk.plan);
        let own = Rc::new(RefCell::new(Own {
            book: GuideBook::new(&walk.snap.deck_name),
            notes: walk.snap.notes.clone(),
            calls: Vec::new(),
            turns: Vec::new(),
        }));
        let mut went = Went { started: walk.bench.now(), ..Went::default() };
        let ran = self.run(&own, &mut went);
        let stopped = walk.halt.stopped();
        let connection = &walk.connection;
        let record = match ran {
            // It broke before it could go: nothing is known of it but why.
            Err(why) if !stopped => RunRecord {
                end: FAILED.into(),
                why: units(&why, 300),
                connection: connection.id.clone(),
                model: connection.model.clone(),
                ..record(plan, &self.variant, self.pair, self.seq)
            },
            _ => {
                let read = went.usage.read();
                #[allow(clippy::cast_precision_loss)] // As Kotlin's `toDouble()`.
                let share = if read > 0 { went.usage.cache_read as f64 / read as f64 } else { 0.0 };
                RunRecord {
                    connection: connection.id.clone(),
                    model: connection.model.clone(),
                    served: went.served.clone(),
                    started: went.started,
                    ended: walk.bench.now(),
                    end: if stopped {
                        STOPPED.into()
                    } else if went.end.is_empty() {
                        FAILED.into()
                    } else {
                        went.end
                    },
                    why: if stopped { "stopped".into() } else { went.why },
                    usage: went.usage.clone(),
                    rounds: went.rounds,
                    cents: cents(connection, &went.usage, &went.served),
                    calls: own.borrow().calls.iter().map(|(_, c)| c.clone()).collect(),
                    deck_print: walk.snap.deck_print.clone(),
                    verified: went.verified,
                    cache_share: share,
                    first_chapter_round: went.first_chapter,
                    ..record(plan, &self.variant, self.pair, self.seq)
                }
            }
        };
        if let Err(why) = self.finish(&own.borrow(), &record) {
            walk.bench.log(
                "error",
                &plan.id,
                &format!("{}-{}", self.seq, self.variant.id),
                &format!("not written: {why}"),
            );
        }
        if stopped { Err(Halted) } else { Ok(record) }
    }

    fn save(&self, book: &GuideBook, notes: &str) -> Result<(), String> {
        let files = &self.walk.bench.files;
        files.insist_text(&format!("{}/book.json", self.dir), &guide_book::write(book).map_err(|why| why.what)?)?;
        files.insist_text(&format!("{}/notes.md", self.dir), notes)
    }

    /// The run itself, `own` and `went` as they are when it ends, whatever ends it.
    fn run(&self, own: &Rc<RefCell<Own>>, went: &mut Went) -> Result<(), String> {
        let Walk { bench, plan, snap, connection, halt, calls } = self.walk;
        let variant = &self.variant;
        let options = &variant.run;
        let intensity = TuneIntensity::of(Some(options.intensity.as_deref().unwrap_or(&plan.intensity)));
        let words = lab_prompt::skills(variant, &snap.skills)?;
        let shipped: Vec<Skill> = snap.skills.iter().map(shipped_skill).collect();
        let system = lab_prompt::apply(variant, &snap.shipped_prompt(&skills::index(&shipped)), &words)?;
        let start = guide_book::read(snap.book.as_deref());
        let facts = if options.facts_up_front { lab_facts::lines(&snap.main) } else { String::new() };
        // The same for both arms; an arm may add words after it. A trial of chapters writes one of the guide a pair.
        let mut brief = match plan.chapter_of(self.pair) {
            Some(title) => lab_briefs::chapter(title, &snap.deck_name, start.as_ref()),
            None => lab_briefs::of(&plan.brief, &snap.deck_name, intensity, start.as_ref(), &plan.focus_card),
        };
        if let Some(more) = &variant.brief {
            brief += &format!("\n\n{more}");
        }
        let mut context = snap.context();
        if !facts.is_empty() {
            context += &format!("\n\n{facts}");
        }
        own.borrow_mut().turns.push(ChatTurn::user(&brief, Some(&context), went.started, Vec::new()));
        if let Some(start) = start {
            own.borrow_mut().book = start;
        }
        let save = |book: &GuideBook, notes: &str| self.save(book, notes);
        let mut host = LabHost {
            bench,
            snap,
            skills: &words,
            partial: options.partial_chapters,
            facts: Some(facts).filter(|f| !f.is_empty()).into_iter().collect(),
            own: Rc::clone(own),
            save: &save,
            calls: calls.clone(),
            halt: halt.clone(),
        };
        let shipped: Vec<ToolSpec> = snap.tools.iter().filter_map(|n| ai_tools::named(n)).cloned().collect();
        let catalogue = |name: &str| {
            let spec = ai_tools::named(name)?;
            let offered = tool_tiers::offered(std::slice::from_ref(spec), &self.before.ai, Some(connection));
            offered.first().map(|s| (*s).clone())
        };
        let tools = lab_tools::offered(&shipped, variant, &catalogue);
        let steps = options.max_steps.unwrap_or(intensity.steps() * 2).clamp(1, lab_budget::MAX_ROUNDS);
        let effort = options.effort.clone().unwrap_or_else(|| intensity.effort().to_string());
        let id = format!("lab-{}-{:0>2}-{}", plan.id, self.seq.to_string(), variant.id);
        // An arm's own effort reaches a provider that is sent none; the baseline sends what a shipped run sends.
        let sends = lab_wire::sends_effort(connection.base_url.as_deref(), options.effort.as_deref());
        let model = bench.ways.model(self.walk.wanted(connection, &self.before.ai, ("lab", id), sends))?;
        let (mut backend, mut trace) = (model.backend, model.trace);
        let mut goes = |went: &mut Went, used: i32| {
            let mut agent = self.walk.agent(whole((steps - used).max(1)));
            agent.budget = snap.window;
            agent.result_cap = options.result_cap.map_or(agent.result_cap, whole);
            agent.prune_at = options.prune_at.unwrap_or(agent.prune_at);
            agent.prune_keep = options.prune_keep.map_or(agent.prune_keep, whole);
            agent.prune_to = options.prune_to.map_or(agent.prune_to, whole);
            if options.clear_written || options.steps_left > 0 {
                let (clear, last, mut step) = (options.clear_written, options.steps_left, used);
                agent.shorten = Some(Box::new(move |turns| {
                    let left = steps - step;
                    step += 1;
                    let cleared =
                        if clear { lab_history::clear_written(&turns, harness_variant::CLEAR_AFTER) } else { turns };
                    if left <= last { lab_history::steps_left(&cleared, left) } else { cleared }
                }));
            }
            let mut request = TurnRequest::new(&system, own.borrow().turns.clone(), tools.clone());
            (request.model, request.effort) = (connection.model.clone(), effort.clone());
            let _ = agent.run(&mut *backend, &mut host, &request, &mut |event| {
                trace(&event);
                if halt.stopped() { ControlFlow::Break(()) } else { self.hears(event, own, went) }
            });
        };
        goes(went, 0);
        // Once, when it would end, what the book still lacks: the app's checklist, as the next message.
        if went.end == DONE && options.verify && went.rounds < steps && !halt.stopped() {
            let list = lab_verify::checklist(&own.borrow().book, &snap.deck(), &snap.field, intensity.id());
            if let Some(list) = list {
                went.verified = true;
                own.borrow_mut().turns.push(ChatTurn::user(&list, None, bench.now(), Vec::new()));
                let used = went.rounds;
                goes(went, used);
            }
        }
        drop((backend, model.held));
        Ok(())
    }

    /// What the run says as it goes: whether it goes on.
    fn hears(&self, event: AgentEvent, own: &Rc<RefCell<Own>>, went: &mut Went) -> ControlFlow<()> {
        let stops = |went: &mut Went, end: &str, why: String| {
            (went.end, went.why) = (end.into(), why);
            ControlFlow::Break(())
        };
        match event {
            AgentEvent::Appended(turn) => own.borrow_mut().turns.push(turn),
            AgentEvent::Round { usage, served, .. } => {
                went.usage = went.usage.plus(&usage);
                went.rounds += 1;
                if !kotlin::is_blank(&served) {
                    went.served = served;
                }
                let price = cents(&self.walk.connection, &went.usage, &went.served);
                // What it may spend is asked anew with what else is at work: the person may have lowered it since.
                let now = |app: &mut App| (super::busy(app), app.settings().lab.clone());
                let Some((busy, lab)) = self.walk.bench.main.ask(&self.walk.halt, now) else {
                    return ControlFlow::Break(());
                };
                let over = lab_budget::stop_refusal(&lab, &went.usage, price);
                if let Some(why) = over.or_else(|| (!lab.allowed).then(|| lab_budget::NOT_ALLOWED.to_string())) {
                    return stops(went, BUDGET, why);
                }
                if let Some(why) = busy {
                    return stops(went, VOID, why);
                }
            }
            // The round the first chapter was kept in: how long the run read before it wrote.
            AgentEvent::ToolDone(result) => {
                let chapter = || {
                    let own = own.borrow();
                    own.calls.iter().any(|(id, call)| *id == result.id && call.action == "write_chapter")
                };
                if went.first_chapter == 0 && !result.is_error && result.content.starts_with("Kept ") && chapter() {
                    went.first_chapter = went.rounds;
                }
            }
            AgentEvent::Done { out_of_steps, served, .. } => {
                if !kotlin::is_blank(&served) {
                    went.served = served;
                }
                went.end = if out_of_steps { OUT_OF_STEPS } else { DONE }.into();
            }
            // Asked no more is not failed: the run is made again when its model may be asked.
            AgentEvent::Failed { message, .. } => {
                let end = if held::ends(&message) { VOID } else { FAILED };
                (went.end, went.why) = (end.into(), units(&message, 300));
            }
            _ => {}
        }
        ControlFlow::Continue(())
    }

    /// `finish(…)`: the record, the transcript, the book and the measures written, and the day's spend counted.
    fn finish(&self, own: &Own, record: &RunRecord) -> Result<(), String> {
        let (files, dir, snap) = (&self.walk.bench.files, &self.dir, &self.walk.snap);
        // What it cost first: whatever is refused after it, the money is counted (B1085).
        self.walk.spends(&record.usage, record.cents);
        files.insist(&format!("{dir}/run.json"), record)?;
        files.insist(&format!("{dir}/transcript.json"), &own.turns)?;
        if !files.there(&format!("{dir}/book.json")) {
            files.insist_text(&format!("{dir}/book.json"), &guide_book::write(&own.book).map_err(|why| why.what)?)?;
        }
        let book = own_of(snap, &own.book);
        let entries = ai_memory::parse(&own.notes).entries;
        let beside = Beside { transcript: &own.turns, notes: &entries, app_facts: &[] };
        let bench = &self.walk.bench;
        let proofs = bench.context((&snap.main, &snap.extra), &snap.deck_print, "", record.ended, |ctx| {
            lab_book::proofs(&book, ctx, beside)
        });
        let (deck, text) = (snap.deck(), |name: &str| bench.text_of(name));
        let against = Against {
            deck: &deck,
            field: &snap.field,
            proofs: &proofs,
            intensity: &self.walk.plan.intensity,
            text: &text,
        };
        let measures = guide_measures::of(&book, record, against).map_err(|why| why.what)?;
        files.insist(&format!("{dir}/measures.json"), &measures)?;
        Ok(())
    }
}

fn shipped_skill(s: &neue_core::ai::lab::lab_snapshot::SkillCopy) -> Skill {
    Skill { name: s.name.clone(), description: s.description.clone(), body: s.body.clone(), built_in: s.built_in }
}

/// `RunRecord(trial, arm, pair, seq)`.
fn record(plan: &TrialPlan, variant: &HarnessVariant, pair: i32, seq: i32) -> RunRecord {
    RunRecord {
        trial: plan.id.clone(),
        arm: variant.id.clone(),
        pair,
        seq,
        ..kotlinx::constant(r#"{"trial":"","arm":"","pair":0,"seq":0}"#)
    }
}

/// The deck's print, of the deck as it is kept (`Ledger.fingerprint`).
pub(super) fn print(cards: &neue_core::search::card_index::CardIndex, deck: &neue_core::model::deck::Deck) -> String {
    ledger::fingerprint(deck, Some(&|id| cards.by_id(id)))
}
