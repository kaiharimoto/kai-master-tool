//! The harness lab (`ai/lab/Labs.kt`, `docs/harness/LAB.md`): trials of Ai's own harness, two arms of a task on copies, read as
//! pairs. Started and read by Claude at the desk and by the person; **never by Ai**: no tool, action or setting of Ai's reaches
//! it, and a run of it is told nothing of the lab.
//!
//! - Everything it writes is under `<data>/lab/` ([`files`]). The real stores are read once, into a trial's snapshot, and never
//!   written, but for a chapter the person keeps ([`Labs::keep_draft`]).
//! - One run at a time, never beside another of Ai's, within the person's budget.
//! - The runs are a thread's ([`run`]); what only the window knows is asked of it ([`bench::Main`]), at its tick.

mod bench;
pub mod desk;
mod files;
mod guide;
mod host;
mod judged;
mod run;
mod shown;

use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use neue_core::ai::blind_work;
use neue_core::ai::chat::MODE_WRITE;
use neue_core::ai::chessy::chessy_voice;
use neue_core::ai::lab::guide_measures::GuideMeasures;
use neue_core::ai::lab::harness_variant::{self, HarnessVariant};
use neue_core::ai::lab::lab_log::{LabEvent, VariantDecision};
use neue_core::ai::lab::lab_reading::Reading;
use neue_core::ai::lab::lab_snapshot::{LabSnapshot, SkillCopy};
use neue_core::ai::lab::lab_trial::{LabPaths, RunRecord, TrialPlan};
use neue_core::ai::lab::{lab_budget, lab_prompt, lab_start};
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_budget::{self, Focus};
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::questions::reading;
use neue_core::ai::report::book::guide_book;
use neue_core::ai::skills::skills;
use neue_core::ai::{ai_tools, tool_tiers};
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, LabPrefs};

use bench::{Bench, Main, Stands, Table};
use files::Files;
use judged::reading_of;
use run::{Before, Walk};

use crate::ai::exams::Exams;
use crate::library::{day, fixed};
use crate::shell::{App, Held, Waker};
use crate::study::Studies;
use crate::study::halt::{Halt, held};
use crate::study::ways::Ways;
use crate::tools::{self, Host};
use crate::webs::Webs;

pub use judged::OperatorAsk;
pub(crate) use shown::{Offer, Trial, waiting};

const NO_WAY: &str = "No trial can be run here yet.";

/// A trial's thread.
struct Job {
    halt: Halt,
    over: Arc<AtomicBool>,
}

/// `Labs`, held by the app.
#[derive(Default)]
pub struct Labs {
    bench: Option<Arc<Bench>>,
    job: Option<Job>,
    /// Counted as a trial that runs, by a test that asks what waits for one.
    pub as_if: bool,
}

impl std::fmt::Debug for Labs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Labs").field("runs", &self.runs()).finish_non_exhaustive()
    }
}

impl Held for Labs {
    fn make(_: &App) -> Self {
        Labs::default()
    }
}

/// The app's ways handed over, once, as it opens. Nothing is tried before.
pub fn opened_by(app: &mut App, ways: Arc<dyn Ways>) {
    let Some(root) = app.folder.clone() else { return };
    let bench = Bench {
        ways,
        files: Files::new(root),
        main: Main::new(app.waker.clone()),
        table: Mutex::new(table(app)),
        stands: Mutex::new(Stands::default()),
    };
    app.with(|labs: &mut Labs, _| labs.bench = Some(Arc::new(bench)));
}

/// The app is closing, or Ai is off (`stopTrial`): a run under way stops, and is made again when its trial is started again.
pub fn shut(app: &mut App) {
    if app.held::<Labs>().is_some() {
        app.with(|labs: &mut Labs, _| labs.stop());
    }
}

/// The window's tick: what a trial asked of it, done. Whether there was any.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let Some(main) = app.held::<Labs>().and_then(|labs| labs.bench.as_ref()).map(|b| b.main.clone()) else {
        return false;
    };
    let mut any = false;
    while let Some(does) = main.next() {
        does(app);
        any = true;
    }
    any
}

/// What the lab reads of the app now.
fn table(app: &App) -> Table {
    let (cards, rules) = (Arc::clone(&app.builder.cards), app.builder.rules());
    let limits: HashMap<i32, usize> = cards.cards().iter().map(|card| (card.id.0, rules.copy_limit(card))).collect();
    Table { limits: Arc::new(limits), version: app.version.clone(), zone: Some(app.zone), cards }
}

/// The deck called `id` as it is kept, and its name.
fn stored(app: &App, id: &str) -> Option<(Deck, String)> {
    tools::stored(app, id).ok().flatten().map(|kept| {
        let name = kept.entry.named();
        (kept.entry.deck, name)
    })
}

fn names(cards: &CardIndex, ids: &[CardId]) -> Vec<String> {
    ids.iter().filter_map(|id| cards.by_id(*id)).map(|card| card.name.clone()).collect()
}

/// `busyNow()`: what else of Ai's is running now: never two at once. Read every round.
fn busy(app: &mut App) -> Option<String> {
    if !app.settings().ai.enabled {
        return Some("Ai is off".to_string());
    }
    let scores = app.held::<Exams>().is_some_and(Exams::running);
    let crews = app.with(|host: &mut Host, _| {
        let answers = host.talk.run_connection.is_some();
        if answers {
            Some("Ai is answering in the panel")
        } else if scores {
            Some("Test scores are running")
        } else {
            host.crews.at_work()
        }
    });
    let sits = || app.held::<Studies>().is_some_and(Studies::sits);
    crews
        .or_else(|| sits().then_some("one of the app's own jobs (a sleep, a study, an exam) is running"))
        .map(str::to_string)
}

/// `busyAtStart()`: the same, and what is asked only before a run.
fn busy_at_start(app: &mut App) -> Option<String> {
    busy(app)
        .or_else(|| app.held::<Studies>().is_some_and(Studies::runs).then(|| "a course study is running".to_string()))
}

/// What a run is told as it is about to begin, and the table as it is now for it.
fn before(app: &mut App, deck: &str, judge: &str) -> Before {
    let now = table(app);
    let print = stored(app, deck).map(|(deck, _)| run::print(&now.cards, &deck));
    if let Some(bench) = app.held::<Labs>().and_then(|labs| labs.bench.as_ref()) {
        *held(&bench.table) = now;
    }
    let busy = busy_at_start(app);
    let prefs = app.settings();
    let judge = prefs.ai.connections.iter().find(|c| !judge.is_empty() && c.id == judge).cloned();
    Before { busy, lab: prefs.lab.clone(), ai: prefs.ai.clone(), print, judge }
}

/// `connectionRefusal(c, what)`: why `c` may not write or judge in the lab: an API connection only, never a command-line app.
#[must_use]
pub fn connection_refusal(c: Option<&AiConnection>, what: &str) -> Option<String> {
    let Some(c) = c else { return Some(format!("{what}: no such connection.")) };
    if let Some(why) = blind_work::refusal(Some(&c.provider), what) {
        return Some(why);
    }
    match providers::by_id(Some(&c.provider)).map(|p| p.wire) {
        None => Some(format!("{what}: unknown provider {}.", c.provider)),
        Some(Wire::ClaudeCli | Wire::CodexCli) => Some(format!(
            "{what} runs on API connections only: a plan's command-line app runs its own tools, and a lab run answers every tool itself."
        )),
        Some(_) => None,
    }
}

/// What the shipped write mode offers on `connection`, under the person's tiers, by name.
fn shipped_tools(app: &mut App, connection: Option<&AiConnection>) -> Vec<String> {
    let barred = ai_tools::barred_in(MODE_WRITE);
    let there = app.with(|host: &mut Host, app| host.tools(app));
    let offered: Vec<_> = there.into_iter().filter(|t| !barred.contains(&t.name)).cloned().collect();
    tool_tiers::offered(&offered, &app.settings().ai, connection).iter().map(|t| t.name.clone()).collect()
}

fn copies(app: &App) -> Vec<SkillCopy> {
    let copy =
        |s: skills::Skill| SkillCopy { name: s.name, description: s.description, body: s.body, built_in: s.built_in };
    tools::all_skills(app).into_iter().map(copy).collect()
}

/// A memory file as the prompt holds it (`promptMemory`).
fn prompt_memory(app: &mut App, (kind, id): (MemoryKind, Option<&str>), scope: &str, on: &AiConnection) -> String {
    let entries = tools::read_file(app, &ai_memory::path(kind, id)).map(|text| ai_memory::parse(&text).entries);
    let Some(entries) = entries.filter(|all| !all.is_empty()) else { return String::new() };
    let in_scope = tools::scope(app).map(|s| s.name);
    let open = app.builder.deck_id.is_some().then(|| app.builder.named());
    let mut named: Vec<String> = Vec::new();
    for name in open.into_iter().chain(in_scope) {
        if !named.contains(&name) {
            named.push(name);
        }
    }
    let focus = Focus { query: String::new(), names: named };
    memory_budget::pick(&entries, memory_budget::chars(kind, tools::window_of(on)), &focus, kind, scope).lines()
}

/// `files.entries(USER)`: the person's profile as the prompt reads it.
fn profile(app: &App) -> String {
    let read = tools::read_file(app, &ai_memory::path(MemoryKind::User, None));
    let entries = read.map(|text| ai_memory::parse(&text).entries).unwrap_or_default();
    entries.iter().map(|e| format!("- {e}")).collect::<Vec<_>>().join("\n")
}

/// `sample()`: a snapshot with no deck: what a variant's prompt edits are checked against, and what every one begins as.
fn sample(app: &App) -> LabSnapshot {
    let (ai, name) = (&app.settings().ai, tools::name(app));
    LabSnapshot {
        deck_id: "deck".into(),
        deck_name: "Deck".into(),
        soul: tools::soul(app, &name),
        voice: chessy_voice::section(chessy_voice::key(&ai.persona, ai.cat_mode)),
        user: profile(app),
        skills: copies(app),
        name,
        ..neue_core::kotlinx::constant(r#"{"deckId":"","deckName":"","main":[]}"#)
    }
}

/// The shipped write prompt's sections, the skills and the shipped tools: what a variant is checked against.
struct Shipped {
    sections: Vec<String>,
    skills: Vec<String>,
    tools: Vec<String>,
}

impl Shipped {
    /// `checkAgainst()`.
    fn new(app: &mut App) -> Self {
        let connection = app.settings().ai.connection().cloned();
        let (all, sample) = (tools::all_skills(app), sample(app));
        Shipped {
            sections: lab_prompt::sections(&sample.shipped_prompt(&skills::index(&all))),
            skills: all.into_iter().map(|s| s.name).collect(),
            tools: shipped_tools(app, connection.as_ref()),
        }
    }

    fn problems(&self, v: &HarnessVariant) -> Vec<String> {
        harness_variant::problems(v, &self.sections, &self.skills, &self.tools)
    }
}

const DAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];

/// The deck and Ai's stores read once, into a snapshot (`take`).
fn take(app: &mut App, plan: &TrialPlan, connection: &AiConnection, now: i64) -> Result<LabSnapshot, String> {
    let id = plan.deck_id.as_str();
    // The deck's own book, read and never written from here.
    let book = tools::read_file(app, &guide_book::path(id)).filter(|_| plan.start_from == lab_start::BOOK);
    if book.is_some() && guide_book::read(book.as_deref()).is_none() {
        return Err("This deck's guide book cannot be read by this version, so a trial cannot start from it: start from an empty book, or update.".into());
    }
    let (deck, deck_name) = stored(app, id).ok_or_else(|| format!("No deck {id}."))?;
    tools::follow(app);
    let web = app.with(|webs: &mut Webs, _| webs.library().web_of(Some(id)).cloned());
    let others = web.iter().flat_map(|w| &w.entries).filter(|e| e.deck_id != id);
    let field = others.filter_map(|e| stored(app, &e.deck_id)).map(|(_, name)| name).collect();
    let (kind, of, scope, scope_label) = match &web {
        Some(web) => (MemoryKind::Web, web.id.clone(), "web", format!("web \u{201c}{}\u{201d}", web.named())),
        None => (MemoryKind::Deck, id.to_string(), "deck", format!("deck \u{201c}{deck_name}\u{201d}")),
    };
    let here = now + (app.zone)(now);
    let at = usize::try_from(here.div_euclid(86_400_000).rem_euclid(7)).unwrap_or(0);
    let cards = Arc::clone(&app.builder.cards);
    Ok(LabSnapshot {
        deck_id: id.into(),
        deck_name,
        main: names(&cards, &deck.main),
        extra: names(&cards, &deck.extra),
        side: names(&cards, &deck.side),
        deck_print: run::print(&cards, &deck),
        notes: tools::read_file(app, &ai_memory::path(MemoryKind::Guide, Some(id))).unwrap_or_default(),
        scope_notes: prompt_memory(app, (kind, Some(&of)), scope, connection),
        scope_label,
        scope_path: ai_memory::path(kind, Some(&of)),
        agent: prompt_memory(app, (MemoryKind::Agent, None), "agent", connection),
        field,
        tools: shipped_tools(app, Some(connection)),
        window: tools::window_of(connection),
        format: app.builder.format.name().into(),
        book,
        taken_at: now,
        day: format!("{} ({})", day(here), DAYS[at]),
        ..sample(app)
    })
}

impl Labs {
    fn bench(&self) -> Result<Arc<Bench>, String> {
        self.bench.clone().ok_or_else(|| NO_WAY.to_string())
    }

    /// `busyRunning`: whether a trial's thread runs, or is still ending.
    #[must_use]
    pub fn runs(&self) -> bool {
        self.as_if || self.job.as_ref().is_some_and(|job| !job.over.load(Ordering::SeqCst))
    }

    /// `running`: the trial running now and the run within it.
    #[must_use]
    pub fn running(&self) -> Option<(String, String)> {
        self.bench.as_ref().and_then(|b| held(&b.stands).running.clone())
    }

    /// `said`: the last line the lab said.
    #[must_use]
    pub fn said(&self) -> String {
        self.bench.as_ref().map(|b| held(&b.stands).said.clone()).unwrap_or_default()
    }

    /// `events()`.
    #[must_use]
    pub fn events(&self) -> Vec<LabEvent> {
        self.bench.as_ref().map(|b| b.files.events()).unwrap_or_default()
    }

    /// `variants()`: the shipped harness, then each one written.
    #[must_use]
    pub fn variants(&self) -> Vec<HarnessVariant> {
        self.bench.as_ref().map(|b| b.files.variants()).unwrap_or_default()
    }

    /// `trials()`.
    #[must_use]
    pub fn trials(&self) -> Vec<TrialPlan> {
        self.bench.as_ref().map(|b| b.files.trials()).unwrap_or_default()
    }

    /// `runs(trial)`: every run kept, with its measures, in the trial's order.
    #[must_use]
    pub fn made(&self, trial: &str) -> Vec<(RunRecord, Option<GuideMeasures>)> {
        self.bench.as_ref().map(|b| b.files.runs(trial)).unwrap_or_default()
    }

    /// `decisions()`: the variant decision log, the oldest first.
    #[must_use]
    pub fn decisions(&self) -> Vec<VariantDecision> {
        self.bench.as_ref().map(|b| b.files.decisions()).unwrap_or_default()
    }

    /// `reading(trial)`.
    #[must_use]
    pub fn reading(&self, trial: &str) -> Option<Reading> {
        let files = &self.bench.as_ref()?.files;
        reading_of(files, &files.trial(trial)?)
    }

    /// `saveVariant(text)`: a variant written to `variants/<id>.json`: never "baseline", and never one that does not fit.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn save_variant(&self, app: &mut App, text: &str) -> Result<HarnessVariant, String> {
        let bench = self.bench()?;
        let v = harness_variant::read(text).map_err(|why| format!("The variant did not read: {}", why.what))?;
        if v.id == harness_variant::BASELINE {
            return Err("\"baseline\" is the shipped harness and cannot be written.".into());
        }
        let problems = Shipped::new(app).problems(&v);
        if !problems.is_empty() {
            return Err(problems.join(" "));
        }
        let text = harness_variant::write(&v).map_err(|why| why.what)?;
        bench.files.write(&LabPaths::variant(&v.id), &text)?;
        bench.log("variant", "", "", &format!("{}: {}", v.id, v.note));
        Ok(v)
    }

    /// `make(plan)`: a trial made: checked, its snapshot taken from the deck and Ai's stores as they are now, and kept. It does
    /// not start.
    ///
    /// # Errors
    ///
    /// Why it was not.
    pub fn make(&self, app: &mut App, plan: &TrialPlan) -> Result<TrialPlan, String> {
        let bench = self.bench()?;
        let files = &bench.files;
        let problems = plan.problems();
        if !problems.is_empty() {
            return Err(problems.join(" "));
        }
        if files.trial(&plan.id).is_some() {
            return Err(format!("A trial {} exists: name another.", plan.id));
        }
        // One that is there and does not read is not written over (B1421).
        if !files.is_none(&LabPaths::plan(&plan.id)) {
            return Err(format!("A trial {} is there and could not be read: name another, or try again.", plan.id));
        }
        let mut arms = Vec::new();
        for arm in &plan.arms {
            arms.push(files.variant(arm).ok_or_else(|| format!("No variant {arm}: write it first."))?);
        }
        let all = app.settings().ai.connections.clone();
        let of = |id: &str| all.iter().find(|c| c.id == id);
        let connection = of(&plan.connection);
        if let Some(why) = connection_refusal(connection, "A lab run") {
            return Err(why);
        }
        if !plan.judge.is_empty()
            && let Some(why) = connection_refusal(of(&plan.judge), "The blind judge")
        {
            return Err(why);
        }
        let shipped = Shipped::new(app);
        for v in &arms {
            let problems = shipped.problems(v);
            if !problems.is_empty() {
                return Err(format!("{}: {}", v.id, problems.join(" ")));
            }
        }
        let connection = connection.ok_or("A lab run: no such connection.")?;
        let now = bench.now();
        let snap = take(app, plan, connection, now)?;
        let made = TrialPlan {
            deck_name: snap.deck_name.clone(),
            model: connection.model.clone(),
            deck_print: snap.deck_print.clone(),
            created: now,
            seed: if plan.seed == 0 { now } else { plan.seed },
            ..plan.clone()
        };
        files.keep(&format!("{}.json", LabPaths::snapshot(&made.id)), &snap)?;
        files.keep(&LabPaths::plan(&made.id), &made)?;
        let arms = made.arms.join(" against ");
        let words = format!("{arms} \u{b7} {} pairs \u{b7} {} \u{b7} {}", made.repeats, made.intensity, made.why);
        bench.log("made", &made.id, "", &words);
        Ok(made)
    }

    /// `start(trial)`: its runs not yet made, in the trial's order, in the background. One stopped, or waiting for tomorrow's
    /// budget, carries on from its next run.
    ///
    /// # Errors
    ///
    /// Why it does not start.
    pub fn start(&mut self, app: &mut App, trial: &str) -> Result<(), String> {
        let bench = self.bench()?;
        if self.runs() {
            let at = self.running().map(|(trial, run)| format!("{trial}, run {run}"));
            return Err(if self.job.as_ref().is_some_and(|job| job.halt.stopped()) {
                let at = at.unwrap_or("a trial".into());
                format!("Stopping {at}: what it had is still being written. Start again in a moment.")
            } else {
                format!("A trial is running: {}. One at a time.", at.unwrap_or("starting".into()))
            });
        }
        let plan = bench.files.trial(trial).ok_or_else(|| format!("No trial {trial}."))?;
        let snap = bench.files.snapshot(trial).ok_or_else(|| format!("Trial {trial} has no snapshot."))?;
        if let Some(why) = busy_at_start(app) {
            return Err(format!("Not now: {why}. A lab run never runs beside another of Ai's."));
        }
        if let Some(why) = lab_budget::start_refusal(&app.settings().lab, &bench.files.day(&bench.today())) {
            return Err(why);
        }
        let connection = app.settings().ai.connections.iter().find(|c| c.id == plan.connection).cloned();
        let connection = connection.ok_or_else(|| format!("The trial's connection {} is gone.", plan.connection))?;
        if let Some(why) = connection_refusal(Some(&connection), "A lab run") {
            return Err(why);
        }
        *held(&bench.table) = table(app);
        let calls = app.with(|host: &mut Host, _| host.calls());
        let (halt, over) = (Halt::default(), Arc::new(AtomicBool::new(false)));
        let (ends, waker) = (Arc::clone(&over), app.waker.clone());
        let walk = Walk { bench: Arc::clone(&bench), plan, snap, connection, halt: halt.clone(), calls };
        let walks = move || {
            let _over = Over(ends, waker, bench);
            if catch_unwind(AssertUnwindSafe(|| walk.through())).is_err() {
                walk.bench.log("error", &walk.plan.id, "", "the trial broke off");
            }
        };
        let begun = thread::Builder::new().name("a lab's trial".into()).stack_size(16 << 20).spawn(walks);
        begun.map_err(|why| format!("No thread could be started: {why}"))?;
        self.job = Some(Job { halt, over });
        Ok(())
    }

    /// `stop()`.
    pub fn stop(&self) {
        if let Some(job) = &self.job {
            job.halt.stop();
        }
    }

    /// `setBudget(p)`: the person's budget, from Settings alone: never Ai's, never Claude's at the desk.
    pub fn set_budget(app: &mut App, p: &LabPrefs) {
        let kept = LabPrefs {
            run_tokens: p.run_tokens.max(0),
            run_cents: p.run_cents.max(0),
            day_tokens: p.day_tokens.max(0),
            day_cents: p.day_cents.max(0),
            allowed: p.allowed,
            total_cents: p.total_cents.max(0),
        };
        app.update_settings(|s| s.lab = kept);
    }

    /// `status()`: what runs, the day's spend, each trial and where it stands.
    #[must_use]
    pub fn status(&self, app: &App) -> String {
        let Some(bench) = &self.bench else { return NO_WAY.into() };
        let (prefs, day) = (&app.settings().lab, bench.files.day(&bench.today()));
        let running = self.running().map_or("nothing running".into(), |(t, run)| format!("running {t}, run {run}"));
        let said = self.said();
        let last = if kotlin::is_blank(&said) {
            String::new()
        } else {
            format!(" \u{b7} last: {}", reading::quote(&said, 400))
        };
        let dollars = |cents: f64| fixed(cents / 100.0, 2);
        let variants: Vec<String> = self.variants().into_iter().map(|v| v.id).collect();
        let mut lines = vec![
            format!("Lab: {running}{last}"),
            format!(
                "Today: {} of {} tokens, {} of {} dollars at list price; a run may take {} tokens or {} dollars.",
                day.tokens,
                prefs.day_tokens,
                dollars(day.cents),
                dollars(prefs.day_cents.into()),
                prefs.run_tokens,
                dollars(prefs.run_cents.into())
            ),
            format!(
                "In all: {} of the {} dollars allowed ({} tokens).",
                dollars(day.all_cents),
                dollars(prefs.total_cents.into()),
                day.all_tokens
            ),
            format!("Variants: {}", variants.join(", ")),
        ];
        for t in self.trials() {
            let counted = self.made(&t.id).iter().filter(|(run, _)| run.counts()).count();
            let (arms, of, owed) = (t.arms.join(" vs "), t.repeats * 2, self.to_pick(&t.id).len());
            lines.push(format!(
                "Trial {}: {arms}, {counted} of {of} runs counted, {owed} pairs for the owner to pick \u{2014} {}",
                t.id,
                reading::quote(&t.why, 400)
            ));
        }
        kotlin::trim(&lines.join("\n")).to_string()
    }
}

/// Said when the trial's thread is done, however it ended.
struct Over(Arc<AtomicBool>, Waker, Arc<Bench>);

impl Drop for Over {
    fn drop(&mut self) {
        held(&self.2.stands).running = None;
        self.0.store(true, Ordering::SeqCst);
        self.1.wake();
    }
}
