//! Ai's crews (`Crews.kt`, Phase O): one engine a conversation, its tasks each a conversation of their own on a model of
//! their own; on a plan's command-line app, a program of their own with a tool server that serves only their role's tools.
//! The engine is the supervisor's code (limits, lanes, the log); this builds each task's model and tools ([`super::agent`])
//! and keeps the log, `ai/crews/<conversation>/log-<started>.jsonl`, on this device alone. Runs are the desk's.
//!
//! - A crew writes only the file it was opened with, and is read again from its latest one: cut off at any moment, the next
//!   run of the app finds the tasks it closed under stopped, and nothing runs twice.
//! - What the app is asked, told and shown of goes through [`App`].

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use neue_core::ai::agent_loop::{ModelBackend, Spent, Thrown};
use neue_core::ai::chat::{AiSession, ToolResult, ToolUse, Usage};
use neue_core::ai::crew::assumptions;
use neue_core::ai::crew::claim_board::ClaimBoard;
use neue_core::ai::crew::claims::Claims;
use neue_core::ai::crew::crew_budget::CrewBudget;
use neue_core::ai::crew::crew_carry_on::{self, Memo};
use neue_core::ai::crew::crew_ends;
use neue_core::ai::crew::crew_engine::{Board, Made, Outcome, Seams};
use neue_core::ai::crew::crew_fold::{self, CrewSnapshot, TaskState};
use neue_core::ai::crew::crew_history::{self, CrewHistory};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::crew_rules::CrewBounds;
use neue_core::ai::crew::run_profile::{self, RunProfile};
use neue_core::ai::crew::schedules;
use neue_core::ai::goal::manager::{GoalRun, Turn};
use neue_core::ai::goal::record::Piece;
use neue_core::ai::memory::ai_memory;
use neue_core::ai::providers::prices;
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::tool_tiers;
use neue_core::kotlin;
use neue_core::kotlinx::Failure;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;

use super::agent::CrewRun;
use super::hosted::{Crew, Ring, Task, Works};
use super::keeper::Keeper;
use super::reviews::Reviews;
use super::schedules::Schedules;
use super::tray::Tray;
use crate::mcp_desk::McpHandle;
use crate::remote::{Files, kept};
use crate::traces::Traces;

/// How long after it began a crew the app closed under is still taken up at launch (REDTEAM R2).
pub const REOPEN_WINDOW_MS: i64 = 24 * 3_600_000;
/// How long a question in the tray waits under a profile before it is taken as no (REDTEAM R5).
pub const TRAY_DEADLINE_MS: i64 = 30 * 60_000;
/// How long `delegate` waits for its scout before stopping it.
pub const DELEGATE_WAIT: i64 = 30 * 60_000;
/// `BUDGET_ACTION`: what the budget's question is about.
pub const BUDGET_ACTION: &str = "crew_budget";

/// The app's own checks: one at a time on this desk, whatever the connection.
pub const CHECKS: &str = "checks:local";
/// Shootout's requests: at once as an API connection allows.
pub const SHOOTOUT: &str = "shootout:local";
/// A match's seats, one cue at a time in their match's crew.
pub const MATCHES: &str = "matches:local";
/// A course study's: one at a time on this desk.
pub const STUDIES: &str = "studies:local";
/// A sleep's: one at a time, apart from the checks.
pub const SLEEPS: &str = "sleeps:local";
pub(super) const CLI: &str = "cli:";
pub(super) const API: &str = "api:";

/// The holders that are the app's own jobs, not a crew's tasks.
const JOB_HOLDERS: [&str; 3] = ["sleep/", "study/", "exam/"];

/// What the app tells whoever keeps its work at hand of (`OperatorInbox`'s kinds a crew uses).
pub mod kind {
    /// `TASK_ENDED`.
    pub const TASK_ENDED: &str = "task_ended";
    /// `CREW_ENDED`.
    pub const CREW_ENDED: &str = "crew_ended";
    /// `QUESTION`.
    pub const QUESTION: &str = "question";
    /// `NOTICE`.
    pub const NOTICE: &str = "notice";
    /// A Heavy Swarm campaign's own word.
    pub const CAMPAIGN: &str = "campaign";
}

/// What a crew asks of the app. Any of it is called from any thread, and none of it may wait for a crew's files
/// ([`Crews::settle`]).
pub trait App: Send + Sync {
    /// `ai.prefs`, as they stand now.
    fn prefs(&self) -> AiPrefs;
    /// `ai.name`.
    fn name(&self) -> String;
    /// `ai.files.soul(ai.name)`.
    fn soul(&self) -> String;
    /// `ai.tools`: every tool there is.
    fn tools(&self) -> Vec<ToolSpec>;
    /// `ai.runConnection ?: ai.prefs.connection`.
    fn panel(&self) -> Option<AiConnection>;
    /// `ai.prefs.connection`: the one the person chose, whatever answers now.
    fn chosen(&self) -> Option<AiConnection> {
        let prefs = self.prefs();
        prefs.connections.iter().find(|c| Some(&c.id) == prefs.active.as_ref()).or(prefs.connections.first()).cloned()
    }
    /// `ai.session?.mode`: the panel's conversation's.
    fn panel_mode(&self) -> Option<String>;
    /// `conversation` as it stands, the panel's or a kept one (`ai.session`, `ai.stored`); none when it is neither.
    fn session(&self, conversation: &str) -> Option<AiSession>;
    /// `ai.files.saveSession(s)`: a conversation kept that is not the panel's.
    fn keep(&self, session: &AiSession);
    /// A scheduled run's report kept in its conversation: in the panel's own copy where it is open there, or the next save of the
    /// panel's would write over it.
    fn report(&self, conversation: &str, words: &str, now: i64) {
        if let Some(run) = self.session(conversation) {
            self.keep(&schedules::reported(&run, words, now));
        }
    }
    /// Waits until every conversation kept so far is on the disk.
    fn saved(&self);
    /// Whether `conversation` is the panel's, and whether it answers now.
    fn panel_is(&self, conversation: &str) -> Panel;
    /// `conversation`, whose swarm goes on by itself after a restart, taken up wherever the panel is by then: beside it, where that shows
    /// another. Whether it is there now, and nothing answers in it. Waits for the window.
    fn takes_up(&self, _conversation: &str) -> bool {
        false
    }
    /// A run on `deck` begun with the words of `by` as its goal `id`; none where the deck's goals cannot be read. Waits for the window.
    fn begins_goal(&self, _on: (&str, &str), _by: (&str, &str), _now: i64) -> Option<GoalRun> {
        None
    }
    /// What came of a run's piece of work, judged by what is proven of its deck and written into its goals, and what comes next. None as
    /// [`App::begins_goal`]. Waits for the window.
    fn judges(&self, _run: &GoalRun, _piece: &Piece, _turns: (i32, bool)) -> Option<(GoalRun, Turn)> {
        None
    }
    /// `ai.todos`: the plan `conversation` keeps, each item with its mark.
    fn plan(&self, conversation: &str) -> Vec<String>;
    /// `ai.sendTurn(words, CrewCarryOn.BY)`: the supervisor's turn sent to `conversation`, by
    /// [`neue_core::ai::crew::crew_carry_on::BY`] and never as the person's words. Whether it was.
    ///
    /// `on` is the connection it is to be answered on, by its id: on another nothing is said. Empty where that is not known.
    fn cue(&self, conversation: &str, words: &str, on: &str) -> bool;
    /// `ai.listModelsOf(c)`: its models as its provider lists them; none when they cannot be read.
    fn models(&self, connection: &AiConnection) -> Option<Vec<String>>;
    /// `newBackend(connection, served)`: a model of its own, its requests ended by `stop`, what it says of a failure less
    /// every key the app holds. `served`: the tools a command-line app reaches.
    ///
    /// # Errors
    ///
    /// There is none to be had, in words.
    fn backend(
        &self,
        connection: &AiConnection,
        served: Option<&McpHandle>,
        stop: &Stop,
    ) -> Result<Box<dyn ModelBackend + Send>, String>;
    /// `host.run(call)` with `by` in its context: answered for the agent, never touching the panel's. It holds `by`'s stop
    /// and looks at it before it changes anything; a wait of its own ends with it.
    ///
    /// # Errors
    ///
    /// The tool threw.
    fn run(&self, call: &ToolUse, by: &CrewRun) -> Result<ToolResult, Thrown>;
    /// `ai.ask(Confirm(title, detail, action))`: the person asked; `stop` takes the question back.
    fn confirm(&self, title: &str, detail: &str, action: &str, stop: &Stop) -> bool;
    /// `DiagnosticLog.event(line)`.
    fn event(&self, line: &str);
    /// `h.neue.note = Note(words)`.
    fn note(&self, words: &str);
    /// `h.operator.tell(kind, words, about)`.
    fn tell(&self, kind: &str, words: &str, about: &[String]);
    /// A crew's shown state, or the tray, is another.
    fn changed(&self);
}

/// Where a conversation stands to the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    /// It is the one there, and nothing answers.
    Idle,
    /// It is the one there, and Ai answers in it.
    Working,
    /// Another is there, or none.
    Elsewhere,
}

/// A crew open in the app.
#[derive(Clone)]
pub(super) struct Open {
    pub crew: Crew,
    /// The profile the person started it under; none for the panel's own scouts.
    pub profile: Option<RunProfile>,
    pub hosting: Arc<Hosting>,
    /// Its log is there and did not read: looked at again each time it is asked for.
    pub shut: bool,
    /// It was read again from its log: what it was at work on, the app closed under.
    pub read: bool,
}

/// The app's own work, done in a task.
pub(super) type Code = Box<dyn FnOnce(&Task) -> Result<Outcome, String> + Send>;

/// What a task is to do, handed to its thread.
pub(super) enum Job {
    /// An agent's work.
    Agent(Box<Agent>),
    /// The app's own work, as a task.
    Code(Code),
}

/// An agent's model and what it is judged on.
pub(super) struct Agent {
    pub connection: AiConnection,
    pub judged_on: AiConnection,
    pub mode: String,
    pub effort: Option<String>,
    pub resumed: bool,
    /// Whose brief it is, when it begins afresh.
    pub inherits: Option<String>,
}

/// Every crew of the app's.
#[derive(Clone)]
pub struct Crews(pub(super) Arc<Shared>);

/// Who asks for an advisor: a conversation, and the task of its crew.
type Asker = (String, String);

pub(super) struct Shared {
    pub app: Arc<dyn App>,
    pub files: Arc<dyn Files>,
    pub traces: Traces,
    /// The app's version, which a command-line app's tool server says.
    pub version: String,
    pub reviews: Reviews,
    pub schedules: Schedules,
    /// The schedules' clock ticks.
    pub ticking: AtomicBool,
    pub keeper: Keeper,
    /// Raised by [`Crews::forget`]: a crew or a task begun before it writes nothing after it.
    pub era: AtomicU64,
    /// The folders of the conversations deleted since the app opened, and whose each is: nothing of a crew of theirs is written
    /// or shown again.
    pub gone: Mutex<BTreeMap<String, String>>,
    pub open: Mutex<BTreeMap<String, Open>>,
    /// Each conversation's crew as it stands, for the panel.
    pub shown: Mutex<BTreeMap<String, CrewSnapshot>>,
    bounds: Mutex<CrewBounds>,
    /// How long a question under a profile waits for the person.
    pub tray_waits: Mutex<Duration>,
    /// How long what an unattended run's root asks the person stands.
    pub stands: Mutex<Duration>,
    board: Board,
    /// The crews' tasks at work or waiting their turn, as claim holders.
    alive: Arc<Mutex<BTreeSet<String>>>,
    /// The app's own learning jobs on the board now.
    jobs_alive: Arc<Mutex<BTreeSet<String>>>,
    /// What every crew's tasks may hold one at a time, across crews: the study's browser.
    pub claims: Mutex<Claims>,
    pub claims_bell: Condvar,
    /// One question of the crews' at a time.
    asking: Mutex<()>,
    /// The conversations whose run is over and whose last answer is still looked at.
    pub settling: Mutex<BTreeSet<String>>,
    /// The conversations the last answer of whose run is looked at or put right, and by how many.
    pub looked_at: Mutex<BTreeMap<String, usize>>,
    /// Each task's asking for an advisor, one at a time: by its conversation and its name.
    pub consulting: Mutex<BTreeMap<Asker, Arc<Mutex<()>>>>,
    pub tray: Tray,
    /// Each connection's models as its provider listed them this run of the app.
    pub live: Mutex<BTreeMap<String, Vec<String>>>,
    pub reopened: AtomicBool,
    /// Transcripts past their cap: written no more.
    pub full: Mutex<BTreeSet<String>>,
    /// `carryMemos`: what the supervisor remembers of each run's cues.
    pub memos: Mutex<BTreeMap<String, Memo>>,
    /// The runs whose guide was read back to their root: it is told what stands twice in it once.
    pub read_back: Mutex<BTreeSet<String>>,
    /// The conversations whose run is being ended: taken out of what is looked at by then, and not over yet.
    pub ending: Mutex<BTreeSet<String>>,
    /// The budget each root answers under now, for as long as its answer lasts.
    pub spent: Mutex<BTreeMap<String, Spent>>,
    /// The look at each conversation's root that is still to come, by its number.
    pub looks: Mutex<BTreeMap<String, u64>>,
    /// The conversations whose root waits for its provider, and until when; and how long that is.
    pub waits: Mutex<BTreeMap<String, i64>>,
    pub waits_for: Mutex<Duration>,
    /// The waits before an agent asks a provider again that is busy or out of reach ([`super::agent::TRIES`]).
    pub tries: Mutex<Vec<i64>>,
    /// How many of them each has made with no answer of its provider's between them, and how many end its run.
    pub waits_in_row: Mutex<BTreeMap<String, u32>>,
    pub waits_most: AtomicU32,
    /// `stops`: how often every crew was stopped at once.
    pub stops: AtomicU64,
    /// `cutOff`: the crews stopped as Ai was turned off, until whoever waits for one has asked.
    pub cut_off: Mutex<BTreeSet<String>>,
}

impl Shared {
    /// Whether `file` is of a crew whose conversation was deleted, and has not come back from a backup or another device.
    pub fn is_gone(&self, file: &str) -> bool {
        let of = |folder: &str| file.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
        let whose = held(&self.gone).iter().find(|(folder, _)| of(folder)).map(|(_, whose)| whose.clone());
        whose.is_some_and(|whose| !self.reviews.outside().is_kept(&whose))
    }
}

impl std::fmt::Debug for Crews {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Crews").finish_non_exhaustive()
    }
}

pub(super) fn held<T: ?Sized>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `runsAsCli(connection)`: whether it is a plan's command-line app, which reaches the app's tools over its server.
#[must_use]
pub fn runs_as_cli(connection: &AiConnection) -> bool {
    providers::by_id(Some(&connection.provider)).is_some_and(|p| matches!(p.wire, Wire::ClaudeCli | Wire::CodexCli))
}

/// `Crews.priced(u, connection)`: a call's use with its price at list prices where the provider gave none, so that a dollar
/// budget can count it; a model the table does not hold stays unpriced, and a dollar budget then stops.
#[must_use]
pub fn priced(used: &Usage, connection: &AiConnection) -> Usage {
    let price = prices::of_connection(&connection.provider, connection.base_url.as_deref(), &connection.model);
    match price {
        Some(price) if used.cost_usd.is_none() => Usage { cost_usd: Some(prices::cost(price, used)), ..used.clone() },
        _ => used.clone(),
    }
}

/// `Crews.studyCrew(course)`: the crew a course study runs in: one a course.
#[must_use]
pub fn study_crew(course: &str) -> String {
    format!("{STUDY_CREW}{course}")
}

/// What the crew of a course study's conversation begins with.
pub(super) const STUDY_CREW: &str = "study-";

pub(super) fn is_log(name: &str) -> Option<i64> {
    // By the time in its name, as a number: a name is not ordered as text once its digits differ in count.
    let time = name.strip_prefix("log-")?.strip_suffix(".jsonl")?;
    Some(kotlin::to_long_or_null(time).unwrap_or(-1))
}

/// A conversation's folder among the crews'.
pub(super) fn folder(conversation: &str) -> String {
    format!("{}/{}", crew_log::FOLDER, ai_memory::safe_id(conversation))
}

/// A crew's host to its engine: its log, its tasks' work, its question.
pub(super) struct Hosting {
    shared: Weak<Shared>,
    conversation: String,
    /// The file it was opened with; none for one that stands for a crew whose log could not be read, of which nothing is
    /// written or shown.
    pub log: String,
    /// The run it is, by its file's name.
    run: String,
    era: u64,
    pub jobs: Mutex<BTreeMap<String, Job>>,
    come: Condvar,
    entries: Mutex<Vec<CrewEntry>>,
    /// A telling of them waits to be done.
    telling: AtomicBool,
    told: Mutex<Said>,
}

/// What was said of a crew already.
struct Said {
    tasks: BTreeSet<String>,
    crew: bool,
    kept: Option<CrewHistory>,
}

impl Hosting {
    pub fn hand(&self, task: &str, job: Job) {
        held(&self.jobs).insert(task.to_string(), job);
        self.come.notify_all();
    }

    /// `engine.entries.collect`: shown, its ends said, and once it is finished kept as history. On the files' thread.
    fn tell(&self, shared: &Shared) {
        self.telling.store(false, Ordering::SeqCst);
        if shared.is_gone(&folder(&self.conversation)) {
            return;
        }
        if shared.era.load(Ordering::SeqCst) != self.era {
            // Forgotten while a task of it still worked: what that wrote meanwhile goes too, once the task has ended.
            if !held(&shared.open).contains_key(&self.conversation) {
                shared.files.remove_folder(&folder(&self.conversation));
            }
            return;
        }
        let entries = held(&self.entries).clone();
        let folded = crew_fold::fold(&entries, true);
        let mut said = held(&self.told);
        // Another crew of the conversation's may have begun since: only the one that is open is shown.
        let current =
            held(&shared.open).get(&self.conversation).is_none_or(|o| std::ptr::eq(Arc::as_ptr(&o.hosting), self));
        {
            // Checked and written under one lock with forget's clear and with what a deletion takes out: an old crew never shows again
            // after it, nor one whose conversation went while this was worked out.
            let mut shown = held(&shared.shown);
            if shared.era.load(Ordering::SeqCst) != self.era || shared.is_gone(&folder(&self.conversation)) {
                return;
            }
            if current {
                shown.insert(self.conversation.clone(), folded.clone());
            }
        }
        self.tell_ends(shared, &folded, &mut said);
        // Finished, it is history the person's other devices may show: its asks and reports, read-only there.
        let now = shared.traces.clock().now();
        if let Some(history) = crew_history::of(&self.conversation, &self.run, &folded, now)
            && said.kept.as_ref().is_none_or(|kept| kept.tasks != history.tasks)
        {
            if let Ok(text) = crew_history::write(&history) {
                let _ = shared.files.write(&crew_history::path(&self.conversation, &self.run), Some(&text));
            }
            said.kept = Some(history);
        }
        drop(said);
        shared.app.changed();
    }

    /// `tellEnds(…)`: each newly ended task in the diagnostic log, and the crew's own end once, with a note when it stopped
    /// short. Names and reasons only, never a word of the conversation.
    fn tell_ends(&self, shared: &Shared, crew: &CrewSnapshot, said: &mut Said) {
        let of = format!("crew:{}", self.conversation);
        for task in crew.tasks.iter().filter(|t| t.state.ended()) {
            if !said.tasks.insert(task.id.clone()) {
                continue;
            }
            let (kind, id) = task.lane.split_once(':').unwrap_or((&task.lane, ""));
            let prefs = shared.app.prefs();
            let on = prefs.connections.iter().find(|c| !id.is_empty() && c.id == id);
            let (provider, model) = on.map_or((kind, ""), |on| (&on.provider, &on.model));
            let line = crew_ends::task_line(&self.conversation, task, provider, model);
            shared.app.event(&line);
            // Claude at the desk hears one that ended short of done: the typed end, never a model's words.
            if task.state != TaskState::Done {
                let about = [of.clone(), format!("task:{}/{}", self.conversation, task.id)];
                shared.app.tell(kind::TASK_ENDED, &line, &about);
            }
        }
        if said.crew || !(crew.over || crew.limit.is_some()) {
            return;
        }
        said.crew = true;
        let line = crew_ends::crew_line(&self.conversation, crew);
        shared.app.event(&line);
        shared.app.tell(kind::CREW_ENDED, &line, &[of]);
        if let Some(why) = crew_ends::stopped(crew) {
            shared.app.note(&format!("The swarm stopped: {why}"));
        }
    }
}

/// The engine's own hold on whoever hosts it.
struct Host(Arc<Hosting>);

impl Works for Host {
    fn work(&self, task: &Task) -> Result<Outcome, String> {
        let hosting = &self.0;
        let mut jobs = held(&hosting.jobs);
        let job = loop {
            // It is handed over as soon as whoever asked for it has its name, which the engine gave.
            if let Some(job) = jobs.remove(&task.work.task) {
                break job;
            }
            jobs = hosting.come.wait(jobs).unwrap_or_else(PoisonError::into_inner);
        };
        drop(jobs);
        let Some(shared) = hosting.shared.upgrade() else { return Err("The app is closing.".to_string()) };
        match job {
            Job::Agent(agent) => Crews(shared).agent(task, (&hosting.conversation, hosting.era), *agent),
            Job::Code(work) => work(task),
        }
    }

    fn ask(&self, question: &str, stop: &Stop) -> bool {
        let Some(shared) = self.0.shared.upgrade() else { return false };
        // One at a time, so that two crews never write over each other's question.
        let _asking = held(&shared.asking);
        let detail = format!("{question}\n\nWhat a run used is never refunded.");
        !stop.stopped() && shared.app.confirm("Go on with the swarm?", &detail, BUDGET_ACTION, stop)
    }

    fn written(&self, new: Vec<CrewEntry>) {
        let Some(shared) = self.0.shared.upgrade().filter(|_| !self.0.log.is_empty()) else { return };
        {
            let mut alive = held(&shared.alive);
            for entry in &new {
                let holder = || format!("{}/{}", self.0.conversation, entry.from);
                match entry.kind.as_str() {
                    crew_log::SPAWNED | crew_log::RESUMED => drop(alive.insert(holder())),
                    crew_log::ENDED => drop(alive.remove(&holder())),
                    _ => {}
                }
            }
        }
        let lines: Vec<String> = new.iter().filter_map(|e| crew_log::line(e).ok()).map(|line| line + "\n").collect();
        held(&self.0.entries).extend(new);
        let (hosting, keep) = (self.0.clone(), shared.clone());
        let tells = !self.0.telling.swap(true, Ordering::SeqCst);
        shared.keeper.put(move || {
            if keep.era.load(Ordering::SeqCst) == hosting.era && !keep.is_gone(&hosting.log) {
                for line in lines {
                    if let Err(why) = keep.files.append(&hosting.log, &line) {
                        keep.app.event(&format!("crew {}: a line of its log was lost: {why}", hosting.conversation));
                    }
                }
            }
        });
        if tells {
            let (hosting, tell) = (self.0.clone(), shared.clone());
            shared.keeper.put(move || hosting.tell(&tell));
        }
    }
}

impl Crews {
    /// The crews of `app`, kept in Ai's folder `files` and traced in `traces`.
    #[must_use]
    pub fn new(app: Arc<dyn App>, files: Arc<dyn Files>, traces: Traces, version: &str) -> Self {
        let (alive, jobs_alive) =
            (Arc::<Mutex<BTreeSet<String>>>::default(), Arc::<Mutex<BTreeSet<String>>>::default());
        let (tasks, jobs, keeper) = (alive.clone(), jobs_alive.clone(), Keeper::default());
        // Asked under the board's own lock: it looks at two lists and asks no crew.
        let at_work = move |holder: &str| {
            held(&jobs).contains(holder)
                || !JOB_HOLDERS.iter().any(|job| holder.starts_with(job)) && held(&tasks).contains(holder)
        };
        let (leaks, told) = (keeper.clone(), app.clone());
        let on_leak = move |holder: &str| {
            let line = format!("crews: a claim held by {holder} was let go: its holder had ended");
            let told = told.clone();
            leaks.put(move || told.event(&line));
        };
        let reviews = Reviews::new(files.clone());
        // Before anything is shown, kept or written: what stood as the app was ended is as it was then.
        for why in reviews.finishes() {
            app.event(&format!("crews: a write the app was closed in could not be put in its review: {why}"));
        }
        Self(Arc::new(Shared {
            app,
            reviews,
            schedules: Schedules::new(files.clone()),
            ticking: AtomicBool::new(false),
            files,
            traces,
            version: version.to_string(),
            keeper,
            era: AtomicU64::new(0),
            gone: Mutex::default(),
            open: Mutex::default(),
            shown: Mutex::default(),
            bounds: Mutex::default(),
            tray_waits: Mutex::new(Duration::from_millis(TRAY_DEADLINE_MS.unsigned_abs())),
            stands: Mutex::new(Duration::from_millis(assumptions::STANDS_MS)),
            board: Arc::new(Mutex::new(ClaimBoard::new(Box::new(at_work), Box::new(on_leak)))),
            alive,
            jobs_alive,
            claims: Mutex::default(),
            claims_bell: Condvar::new(),
            asking: Mutex::default(),
            consulting: Mutex::default(),
            settling: Mutex::default(),
            looked_at: Mutex::default(),
            tray: Tray::default(),
            live: Mutex::default(),
            reopened: AtomicBool::new(false),
            full: Mutex::default(),
            memos: Mutex::default(),
            read_back: Mutex::default(),
            ending: Mutex::default(),
            spent: Mutex::default(),
            looks: Mutex::default(),
            waits: Mutex::default(),
            waits_for: Mutex::new(Duration::from_millis(crew_carry_on::WAIT_MS)),
            tries: Mutex::new(super::agent::TRIES.to_vec()),
            waits_in_row: Mutex::default(),
            waits_most: AtomicU32::new(crew_carry_on::WAITS_MOST),
            stops: AtomicU64::default(),
            cut_off: Mutex::default(),
        }))
    }

    pub(super) fn now(&self) -> i64 {
        self.0.traces.clock().now()
    }

    /// The engines' bounds; a test shortens the stall watch.
    pub fn bound(&self, bounds: CrewBounds) {
        *held(&self.0.bounds) = bounds;
    }

    /// How long a question under a profile waits; a test shortens it.
    pub fn tray_waits(&self, time: Duration) {
        *held(&self.0.tray_waits) = time;
    }

    /// The crew-wide review: each write an agent made, with its undo, and what each task read from outside.
    #[must_use]
    pub fn reviews(&self) -> &Reviews {
        &self.0.reviews
    }

    /// Standing schedules on this desk.
    #[must_use]
    pub fn schedules(&self) -> &Schedules {
        &self.0.schedules
    }

    /// The questions that wait for the person.
    #[must_use]
    pub fn tray(&self) -> &Tray {
        &self.0.tray
    }

    /// Who writes what now: one write claim a resource, across every crew and the app's own learning jobs.
    #[must_use]
    pub fn board(&self) -> &Board {
        &self.0.board
    }

    /// `board.release(holder)`: what it held is let go of, and whoever waits for it looks again.
    pub fn release(&self, holder: &str) {
        held(&self.0.board).release(holder);
        self.ring();
    }

    /// The app, its files and its traces, for the app's own work that is no crew's.
    pub(crate) fn desk(&self) -> (&Arc<dyn App>, &Arc<dyn Files>, &Traces) {
        (&self.0.app, &self.0.files, &self.0.traces)
    }

    /// What every run of Ai's used, as it is written down.
    #[must_use]
    pub fn traces(&self) -> &Traces {
        &self.0.traces
    }

    /// The app's version, as its tool servers say it.
    pub(crate) fn version(&self) -> &str {
        &self.0.version
    }

    /// A learning job is on the board (`jobsAlive`), until [`Self::job_ended`].
    pub fn job_began(&self, holder: &str) {
        held(&self.0.jobs_alive).insert(holder.to_string());
    }

    /// It has ended.
    pub fn job_ended(&self, holder: &str) {
        held(&self.0.jobs_alive).remove(holder);
    }

    /// The same for the app that closes, `most` at the longest: a Stop of a moment ago is not to be undone by its next launch.
    pub fn settle_within(&self, most: Duration) -> bool {
        self.0.keeper.settle_within(most)
    }

    /// Until everything written so far is on the disk.
    pub fn settle(&self) {
        self.0.keeper.settle();
    }

    pub(super) fn opened(&self, conversation: &str) -> Option<Open> {
        held(&self.0.open).get(conversation).cloned()
    }

    /// `of(conversation)`: its crew, begun on first use.
    #[must_use]
    pub fn of(&self, conversation: &str) -> Crew {
        self.open_or_begun(conversation).crew
    }

    /// The newest log in the crew's folder `of`: when it began, and its path.
    pub(super) fn latest_log(&self, of: &str) -> Option<(i64, String)> {
        let names = self.0.files.list(of);
        let logs = names.iter().filter_map(|name| Some((is_log(name)?, format!("{of}/{name}"))));
        logs.fold(None, |best, one| match best {
            Some((time, _)) if one.0 <= time => best,
            _ => Some(one),
        })
    }

    /// `left(conversation)`: its crew as it stands: the open one, or as its latest log leaves it, which [`Crews::of`] would begin
    /// anew once its run is over. None when it has none.
    ///
    /// # Errors
    ///
    /// Its log is there and does not read.
    pub(super) fn left(&self, conversation: &str) -> Result<Option<CrewSnapshot>, String> {
        if let Some(open) = self.opened(conversation).filter(|open| !open.shut) {
            return Ok(Some(open.crew.snapshot()));
        }
        let latest = self.latest_log(&folder(conversation));
        let text = latest.map_or(Ok(None), |(_, file)| kept(&*self.0.files, &file))?;
        Ok(text.map(|text| crew_fold::fold(&crew_log::read(&text), true)))
    }

    /// `providersBegunOn(conversation, task)`: the providers of the connections its tasks began on, `task`'s alone when it is
    /// given: a task taken up again runs there, whatever the panel and the routes use now. Read from its latest log while the crew
    /// is not open.
    ///
    /// # Errors
    ///
    /// That log is there and does not read, so where they began is not known.
    pub fn providers_begun_on(&self, conversation: &str, task: Option<&str>) -> Result<Vec<String>, String> {
        let crew = self.left(conversation)?.unwrap_or_default();
        let tasks = crew.tasks.iter().filter(|t| task.is_none_or(|task| t.id == task));
        let began: Vec<&str> = tasks.filter_map(|t| Some(t.lane.split_once(':')?.1)).collect();
        let on = self.0.app.prefs().connections.into_iter().filter(|c| began.contains(&c.id.as_str()));
        Ok(on.map(|c| c.provider).collect())
    }

    pub(super) fn open_or_begun(&self, conversation: &str) -> Open {
        self.opens(&mut held(&self.0.open), conversation)
    }

    /// The crew of `conversation` as its latest log leaves it; none where it is open already: begun since the app opened, or taken up.
    pub(super) fn left_closed(&self, conversation: &str) -> Option<Crew> {
        let mut open = held(&self.0.open);
        (!open.contains_key(conversation)).then(|| self.opens(&mut open, conversation).crew)
    }

    fn opens(&self, open: &mut BTreeMap<String, Open>, conversation: &str) -> Open {
        let shut = open.get(conversation).cloned();
        if let Some(found) = shut.as_ref().filter(|found| !found.shut) {
            return found.clone();
        }
        // As its latest log leaves it, in that same file, or a new crew in a new one when there is none or its run is over.
        // An earlier file is an earlier crew, never a part of this one.
        let latest = self.latest_log(&folder(conversation)).map(|(_, file)| file);
        let text = match latest.as_ref().map_or(Ok(None), |file| kept(&*self.0.files, file)) {
            Ok(text) => text,
            Err(why) => {
                let made = shut.unwrap_or_else(|| self.shut(conversation, &why));
                open.insert(conversation.to_string(), made.clone());
                return made;
            }
        };
        let history = text.map(|text| crew_log::read(&text)).unwrap_or_default();
        let was = crew_fold::fold(&history, true);
        let made = match latest {
            Some(file) if !history.is_empty() && !was.over => {
                self.engine(conversation, was.profile, history, Some(file))
            }
            _ => self.engine(conversation, None, Vec::new(), None),
        };
        // Only a profile's numbers can be such that no log holds them, and one read from a log is not.
        let made = made.or_else(|_| self.engine(conversation, None, Vec::new(), None));
        let made = made.unwrap_or_else(|why| unreachable!("a crew with no profile: {}", why.what));
        open.insert(conversation.to_string(), made.clone());
        made
    }

    /// A crew whose log is there and does not read: its profile and its budget are not known, so it starts nothing and its root
    /// only looks, until it is asked for again and the log reads. Kotlin opens one with no profile at all: no budget, and the
    /// person's own tiers.
    fn shut(&self, conversation: &str, why: &str) -> Open {
        self.0.app.event(&format!("crew {conversation}: its log could not be read, so it starts nothing: {why}"));
        let profile = RunProfile {
            inside_only: true,
            ..run_profile::preset(run_profile::LOOK_ONLY, tool_tiers::OFF, None, None)
        };
        let made = self.engine(conversation, Some(profile), Vec::new(), Some(String::new()));
        let made = made.unwrap_or_else(|why| unreachable!("a preset no log can hold: {}", why.what));
        made.crew.close();
        Open { shut: true, ..made }
    }

    /// `begin(conversation, profile)`: a crew the person started, under `profile` and its budget, in place of any the
    /// conversation had. The person's start dialog is the only caller.
    ///
    /// # Errors
    ///
    /// Its budget is a number no log can hold.
    pub fn begin(&self, conversation: &str, profile: &RunProfile) -> Result<Crew, String> {
        self.stop(conversation);
        // What the last one wrote and the person left undecided is kept as it stands, and said so in the review.
        if let Err(why) = self.0.reviews.settle(conversation) {
            self.0.app.event(&format!("crew {conversation}: what waits for its Keep waits on: {why}"));
        }
        // The one it replaces stops its clock too, or it would run to its budget and stop in the old log.
        if let Some(old) = self.opened(conversation) {
            old.crew.close();
        }
        // Its log is there and it is open in one moment, for whoever looks for crews the app closed under ([`Self::reopen`]).
        let mut open = held(&self.0.open);
        let made = self.engine(conversation, Some(profile.sanitised()), Vec::new(), None).map_err(|why| why.what)?;
        open.insert(conversation.to_string(), made.clone());
        drop(open);
        // Nor is the one before it shown until this one's first agent.
        held(&self.0.shown).remove(conversation);
        Ok(made.crew)
    }

    /// Every crew looks again at what it waits for.
    fn ring(&self) {
        let crews = self.clone();
        self.0.keeper.put(move || {
            let all: Vec<Crew> = held(&crews.0.open).values().map(|open| open.crew.clone()).collect();
            all.iter().for_each(Crew::poke);
        });
    }

    fn engine(
        &self,
        conversation: &str,
        profile: Option<RunProfile>,
        history: Vec<CrewEntry>,
        into: Option<String>,
    ) -> Result<Open, Failure> {
        let (now, read) = (self.now(), !history.is_empty());
        let log = into.unwrap_or_else(|| format!("{}/{}", folder(conversation), crew_log::file(now)));
        let name = log.rsplit_once('/').map_or(log.as_str(), |(_, name)| name);
        let before = crew_fold::fold(&history, false);
        // What an earlier run of the app already said of it is not said again.
        let said = Said {
            tasks: before.tasks.iter().filter(|t| t.state.ended()).map(|t| t.id.clone()).collect(),
            crew: before.over || before.limit.is_some(),
            kept: None,
        };
        let hosting = Arc::new(Hosting {
            shared: Arc::downgrade(&self.0),
            conversation: conversation.to_string(),
            run: name.strip_suffix(".jsonl").unwrap_or(name).to_string(),
            log,
            era: self.0.era.load(Ordering::SeqCst),
            jobs: Mutex::default(),
            come: Condvar::new(),
            entries: Mutex::new(history.clone()),
            telling: AtomicBool::new(false),
            told: Mutex::new(said),
        });
        // The profile's depth and agents at once, within the engine's own bounds.
        let bounds = *held(&self.0.bounds);
        let (cli, api) = (bounds.at_once_cli, bounds.at_once_api);
        let parallel = profile.as_ref().map_or(i32::MAX, |p| p.parallel);
        let at_once = move |lane: &str| match lane {
            CHECKS | SLEEPS | STUDIES => 1,
            _ if lane.starts_with(CLI) => cli.min(parallel),
            _ => api.min(parallel),
        };
        let depth = profile.as_ref().map_or(bounds.depth, |p| bounds.depth.min(p.depth));
        let made = Made {
            id: conversation.to_string(),
            bounds: CrewBounds { depth, ..bounds },
            // No plan reader exists yet: a plan budget cannot be started, and reads as spent if it were.
            seams: Seams { at_once: Box::new(at_once), plan_now: Box::new(|| None) },
            budget: profile.as_ref().map(|p| CrewBudget::new(p.budget.clone(), now)),
            profile: profile.clone(),
            history,
            board: Some(self.0.board.clone()),
        };
        // Whoever waits for a claim another crew let go of looks again, on a thread of its own: the one that let go may be
        // in the middle of anything.
        let shared = Arc::downgrade(&self.0);
        let ring: Ring = Arc::new(move || {
            if let Some(shared) = shared.upgrade() {
                Self(shared).ring();
            }
        });
        let taken_up = !made.history.is_empty();
        let cut = self.owed(conversation, profile.is_some(), &made.history);
        let crew = Crew::again((made, cut), Arc::new(Host(hosting.clone())), self.0.traces.clock(), ring)?;
        // Shown as its log left it from the start, and not only once something more happens to it.
        if taken_up && !hosting.telling.swap(true, Ordering::SeqCst) {
            let (hosting, shared) = (hosting.clone(), self.0.clone());
            self.0.keeper.put(move || hosting.tell(&shared));
        }
        Ok(Open { crew, profile, hosting, shut: false, read })
    }
}
