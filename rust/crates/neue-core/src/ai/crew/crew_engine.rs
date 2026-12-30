//! `core/ai/crew/CrewEngine.kt`: one crew's supervisor, the part that is code and not a model. It starts tasks within the
//! crew's bounds, runs at most so many at once in one lane, keeps the log, and joins, cancels and watches tasks.
//!
//! Kotlin's engine is made of coroutines. This one holds no thread, no clock and no task: whoever hosts it hands it the
//! time with every call and does what [`CrewEngine::pump`] answers, one [`Effect`] at a time: begin a task's work, stop it,
//! ask the person, or let a call that waited go on. What Kotlin's dispatcher does in order, a queue of steps does here in
//! the same order, so under one clock and the same answers the log is the same, entry for entry. A host:
//!
//! 1. calls what happened ([`CrewEngine::spawn`], [`CrewEngine::spent`], [`CrewEngine::ended`]…);
//! 2. calls [`CrewEngine::pump`] until it answers none, doing each effect before it asks for the next;
//! 3. writes [`CrewEngine::take_written`] to the crew's file;
//! 4. sleeps until [`CrewEngine::next_due`], or until something happens.
//!
//! Parity lane: `crew-engine`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::agent_role::AgentRole;
use super::claim_board::{Blocker, Claim, ClaimBoard, RECHECK_MS};
use super::crew_budget::{self, CrewBudget, Measure};
use super::crew_clock;
use super::crew_fold::{self, CrewSnapshot, TaskState, TaskView};
use super::crew_log::{self, CrewEntry};
use super::crew_rules::{self, CrewBounds};
use super::run_profile::{self, RunProfile};
use super::slots::Slots;
use crate::ai::chat::Usage;
use crate::ai::{double_to_int, take};
use crate::kotlin;
use crate::kotlinx::Failure;

/// The board of claims every crew and the app's own learning jobs share.
pub type Board = Arc<Mutex<ClaimBoard>>;

/// What the engine asks of whoever hosts it.
pub struct Seams {
    /// `atOnce(lane)`: how many tasks a lane runs at once; asked once a lane.
    pub at_once: Box<dyn Fn(&str) -> i32 + Send>,
    /// `planNow()`: the plan's week used now, in percent; none when it cannot be read.
    pub plan_now: Box<dyn Fn() -> Option<f64> + Send>,
}

impl fmt::Debug for Seams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Seams").finish_non_exhaustive()
    }
}

/// A call that waits: [`Effect::Go`] says when it may go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Call(u64);

/// What a task's work is told as it begins (`CrewEngine.Work`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    /// Its id.
    pub task: String,
    /// Its role.
    pub role: AgentRole,
    /// Its brief.
    pub brief: String,
    /// The rounds of tools it may take.
    pub steps: i32,
    /// Who started it.
    pub parent: String,
    /// The part its work last began before the app closed under it; empty for a fresh start.
    pub last_part: String,
}

/// What the host is to do now.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Begin a task's work; its end comes back by [`CrewEngine::ended`].
    Begin(Box<Work>),
    /// Stop a task's work, and say how it ended by [`CrewEngine::ended`]: [`End::Cancelled`], or what it had just done.
    Stop(String),
    /// Ask the person whether to go on; the answer comes back by [`CrewEngine::answer`].
    Ask(String),
    /// The question is no longer asked: who asked it was stopped.
    Unasked,
    /// A call that waited may go on, or is refused with the budget's words.
    Go(Call, Option<String>),
    /// A wait is over: its tasks as they stand.
    Waited(Call, Vec<TaskView>),
}

/// The answer to a call that may have to wait for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gate {
    /// Go on.
    Go,
    /// Not done, and why: the budget is spent.
    Refused(String),
    /// Wait for [`Effect::Go`].
    Wait(Call),
    /// The task was stopped: its work ends here, as Kotlin's would by its cancellation.
    Stopped,
}

/// A wait for tasks' ends.
#[derive(Debug, Clone, PartialEq)]
pub enum Waiting {
    /// They have ended.
    Over(Vec<TaskView>),
    /// Wait for [`Effect::Waited`].
    Wait(Call),
}

/// `Outcome`: what a task's work ends with.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// Its report.
    pub report: String,
    /// Why it failed.
    pub failed: Option<String>,
    /// The model the provider last said answered; empty when unsaid.
    pub served: String,
}

/// How a task's work ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// It returned.
    Outcome(Outcome),
    /// It threw, with these words.
    Threw(String),
    /// It was stopped.
    Cancelled,
}

/// `Spawned`: a spawn granted, or refused with why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spawned {
    /// The task.
    pub task: Option<String>,
    /// Why not.
    pub refused: Option<String>,
}

impl Spawned {
    fn refused(why: impl Into<String>) -> Self {
        Self { task: None, refused: Some(why.into()) }
    }
}

/// A spawn as asked for (`spawn`'s arguments; its work is the host's).
#[derive(Debug, Clone)]
pub struct Spawn<'a> {
    /// The root, or the task that asks.
    pub parent: &'a str,
    /// The asking task's role; none for the root.
    pub parent_role: Option<&'a AgentRole>,
    /// The role asked for; none when there is no such role.
    pub role: Option<&'a AgentRole>,
    /// The brief.
    pub brief: &'a str,
    /// The rounds asked for.
    pub steps: Option<i32>,
    /// The lane it runs in.
    pub lane: &'a str,
    /// The model its route resolved to.
    pub model: &'a str,
    /// What it may write or read.
    pub claims: Vec<Claim>,
    /// Whether it waits for a claim another holds, or is refused.
    pub wait_claims: bool,
}

/// How far a task has come, between its launch and its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Launched, not yet dispatched.
    Launched,
    /// It waits for a claim, having seen this many changes of the board.
    Claiming(u64),
    /// It waits its turn in its lane.
    Queued,
    /// Its work is under way.
    Working,
}

/// One task's coroutine.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
struct Run {
    work: Work,
    lane: String,
    claims: Vec<Claim>,
    resumed: bool,
    stage: Stage,
    /// A step of it stands in the queue.
    pending: bool,
    cancelled: bool,
    claimed: bool,
    /// It has said what claim it waits for.
    said: bool,
    last_active: i64,
    /// When its watch last looked.
    watched: i64,
    last_progress: Option<i64>,
    calls: Vec<String>,
    busy: i32,
    /// Why the watchdog ended it.
    why: Option<String>,
    /// Its model calls since the budget's stop.
    rounds_after: i32,
    draft: Option<String>,
    /// The words of its cut, once the grace after the budget's stop is over.
    cut: Option<String>,
}

#[derive(Debug, Default)]
struct Lane {
    limit: usize,
    held: usize,
    queue: VecDeque<String>,
}

/// What a call was, to finish it once it may go on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    /// A task's tool: `busy` counts it once it goes on.
    Tool(String),
    /// A task's model call, counted: nothing is left but the reading of the budget.
    Spent(String),
    /// One of the root's tools.
    RootTool,
    /// One of the root's model calls.
    RootSpent,
}

/// Who reads the budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    Call(Call),
    Ticker,
}

/// One wait for tasks' ends.
#[derive(Debug, Clone)]
struct Wait {
    /// The task that waits; none for the root.
    task: Option<String>,
    known: Vec<String>,
    all: bool,
    marks: bool,
    queued: bool,
}

/// What a dispatcher would run next.
#[derive(Debug, Clone, PartialEq)]
enum Step {
    Start(String),
    Claim(String),
    Granted(String),
    Unwind(String),
    /// A task cancelled before it began.
    NeverBegan(String),
    /// The ticker was stopped as it asked: its question is taken back.
    TakeBack,
    /// The crew is no longer parked: a call that waited for that reads the budget.
    Unparked(Call),
    /// The reading of the budget is this reader's now.
    Read(Reader),
    Look(Call),
    TimedOut(Call),
    /// The clock of the ticker or of a watch, which is set as its own coroutine begins.
    Set(Timer),
    Tell(Effect),
}

/// What happens by itself after a time.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Timer {
    Tick,
    Watch(String),
    Recheck(String),
    WaitOver(Call),
}

/// The question under way.
#[derive(Debug, Clone)]
struct Asking {
    reader: Reader,
    used: f64,
}

/// `CrewEngine`.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)]
pub struct CrewEngine {
    /// The crew's id.
    pub id: String,
    bounds: CrewBounds,
    seams: Seams,
    budget: Option<CrewBudget>,
    board: Option<Board>,
    log: Vec<CrewEntry>,
    written: usize,
    runs: BTreeMap<String, Run>,
    /// Cancelled before they began: Kotlin still counts their jobs.
    ghosts: BTreeSet<String>,
    lanes: BTreeMap<String, Lane>,
    read_to: BTreeMap<String, i32>,
    asked: bool,
    /// Whether it is asked at all: not on Overnight.
    asks_near_end: bool,
    stopped: Option<String>,
    stopped_at: i64,
    parked: bool,
    /// The budget is being read, or was handed to the next reader.
    reading: bool,
    readers: VecDeque<Reader>,
    asking: Option<Asking>,
    over: bool,
    /// Its clock was stopped for good: nothing more is written of it.
    closed: bool,
    root_idle: bool,
    root_seen: bool,
    /// Read from its log, and its root has done nothing since.
    left: bool,
    /// The root was cut off in its answer and is to carry on: the run is not over before it has.
    root_owed: bool,
    ended_why: Option<String>,
    ticking: bool,
    /// The clock as the ticker or an entry last had it, none while none beats: what is past it by far, the computer slept through.
    looked: Option<i64>,
    beat: i32,
    steps: VecDeque<Step>,
    /// What the call under way led to without waiting: before anything else.
    inline: VecDeque<Effect>,
    /// The timers due now, each done where it fires.
    fired: VecDeque<Timer>,
    timers: Vec<(i64, u64, Timer)>,
    set: u64,
    made: u64,
    calls: BTreeMap<Call, Kind>,
    parked_calls: Slots<Call>,
    waits: BTreeMap<Call, Wait>,
    waiters: Slots<Call>,
}

/// `CrewEngine(id, scope, bounds, now, …)`'s arguments that have no default the caller would keep.
#[derive(Debug)]
pub struct Made {
    /// The crew's id.
    pub id: String,
    /// Its limits.
    pub bounds: CrewBounds,
    /// What it asks of its host.
    pub seams: Seams,
    /// What it may spend; none for the panel's own scouts.
    pub budget: Option<CrewBudget>,
    /// The profile it runs under, the log's first entry.
    pub profile: Option<RunProfile>,
    /// Its log as an earlier run of the app left it.
    pub history: Vec<CrewEntry>,
    /// Who holds what; none where nothing is claimed.
    pub board: Option<Board>,
}

impl Made {
    /// A crew with nothing but its id: the default bounds and lanes, no budget, no profile, no history and no board.
    #[must_use]
    pub fn new(id: &str) -> Self {
        let bounds = CrewBounds::default();
        Self {
            id: id.to_string(),
            seams: Seams { at_once: Box::new(move |_| bounds.at_once_api), plan_now: Box::new(|| None) },
            bounds,
            budget: None,
            profile: None,
            history: Vec::new(),
            board: None,
        }
    }
}

fn held(board: &Board) -> MutexGuard<'_, ClaimBoard> {
    board.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `takeIf { it.isNotBlank() }`, for a field that is null when it says nothing.
fn said(text: &str) -> Option<String> {
    (!kotlin::is_blank(text)).then(|| text.to_string())
}

fn percent(used: f64) -> i32 {
    double_to_int(used * 100.0)
}

/// A call to a model that was cut off, as the log has it.
#[derive(Debug, Clone, PartialEq)]
pub struct CutCall {
    /// The task, or the root.
    pub from: String,
    /// What it cost, known or reckoned.
    pub used: Usage,
    /// What is said of it; empty where all of it is known.
    pub words: String,
}

impl CutCall {
    fn entry(self, now: i64) -> CrewEntry {
        CrewEntry { text: self.words, ..spend(&self.from, &self.used, None, now) }
    }
}

impl CrewEngine {
    /// The engine at its start: a profile written first, or the log of an earlier run taken up again, with what the app
    /// closed under marked.
    ///
    /// # Errors
    ///
    /// A profile that cannot be written, as Kotlin throws.
    pub fn new(made: Made, now: i64) -> Result<Self, Failure> {
        Self::again(made, Vec::new(), now)
    }

    /// The same, with the calls to a model the app ended under, each by whose it was: written before its task is marked stopped, so
    /// that an app that ends between the two finds it there.
    ///
    /// # Errors
    ///
    /// As [`Self::new`]'s.
    pub fn again(made: Made, cut: Vec<CutCall>, now: i64) -> Result<Self, Failure> {
        let Made { id, bounds, seams, budget, profile, history, board } = made;
        let mut engine = Self {
            id,
            bounds,
            seams,
            budget,
            board,
            log: Vec::new(),
            written: 0,
            runs: BTreeMap::new(),
            ghosts: BTreeSet::new(),
            lanes: BTreeMap::new(),
            read_to: BTreeMap::new(),
            asked: false,
            asks_near_end: profile.as_ref().is_none_or(RunProfile::asks_near_end),
            stopped: None,
            stopped_at: 0,
            parked: false,
            reading: false,
            readers: VecDeque::new(),
            asking: None,
            over: false,
            closed: false,
            root_idle: false,
            root_seen: false,
            left: false,
            root_owed: false,
            ended_why: None,
            ticking: false,
            looked: None,
            beat: 0,
            steps: VecDeque::new(),
            inline: VecDeque::new(),
            fired: VecDeque::new(),
            timers: Vec::new(),
            set: 0,
            made: 0,
            calls: BTreeMap::new(),
            parked_calls: Slots::default(),
            waits: BTreeMap::new(),
            waiters: Slots::default(),
        };
        if !history.is_empty() {
            engine.take_up(history, cut, now);
        } else if let Some(profile) = &profile {
            engine.append(CrewEntry {
                text: run_profile::encode(profile)?,
                ..CrewEntry::new(now, crew_log::SUPERVISOR, crew_log::PROFILE)
            });
        }
        if !engine.over && engine.budgeted() {
            engine.ticking = true;
            engine.steps.push_back(Step::Set(Timer::Tick));
        }
        Ok(engine)
    }

    /// `init` with a history: what was working is marked stopped, what waited its turn cancelled, and the root's turn and
    /// the budget's question closed.
    fn take_up(&mut self, mut history: Vec<CrewEntry>, cut: Vec<CutCall>, now: i64) {
        history.sort_by_key(|e| e.seq);
        // Folded as if live: what was working had no end written, and the app closed under it.
        let was = crew_fold::fold(&history, true);
        let state = |e: &CrewEntry, word: &str| e.kind == crew_log::BUDGET && e.state.as_deref() == Some(word);
        self.asked = history.iter().any(|e| state(e, crew_log::GOING_ON));
        self.root_seen = history.iter().any(|e| e.kind == crew_log::ROOT_BUSY);
        self.root_idle = true;
        self.left = true;
        let of_root = |e: &&CrewEntry| e.kind == crew_log::ROOT_BUSY || e.kind == crew_log::ROOT_IDLE;
        let root_open = history.iter().rev().find(of_root).is_some_and(|e| e.kind == crew_log::ROOT_BUSY);
        let ask_open =
            history.iter().rev().find(|e| e.kind == crew_log::BUDGET).is_some_and(|e| state(e, crew_log::ASKED));
        self.written = history.len();
        self.log = history;
        let ended = |t: &TaskView, state: &str, text: &str| CrewEntry {
            to: t.parent.clone(),
            state: Some(state.to_string()),
            text: text.to_string(),
            ..CrewEntry::new(now, &t.id, crew_log::ENDED)
        };
        // Told as of when the app was last heard of: at `now` the night it was closed would count as worked.
        let alive = crew_clock::last_alive(&self.log).unwrap_or(now);
        for call in cut {
            self.cut_call(call, alive);
        }
        for t in was.tasks.iter().filter(|t| t.state == TaskState::Running) {
            self.append(ended(t, crew_log::STOPPED, "The app closed while it worked."));
        }
        // Tasks waiting their turn were never begun: cancelled, never resumed.
        for t in was.tasks.iter().filter(|t| t.state == TaskState::Queued) {
            self.append(ended(t, crew_log::CANCELLED, crew_clock::CLOSED_BEFORE));
        }
        // What else the app left open is closed where it was last alive (`CrewClock`).
        if root_open {
            self.append(CrewEntry {
                text: crew_clock::CLOSED.to_string(),
                ..CrewEntry::new(now, crew_log::ROOT, crew_log::ROOT_IDLE)
            });
        }
        if ask_open {
            self.append(CrewEntry {
                state: Some(crew_log::CLOSED.to_string()),
                text: crew_clock::CLOSED.to_string(),
                ..CrewEntry::new(now, crew_log::SUPERVISOR, crew_log::BUDGET)
            });
        }
        self.stopped = was.limit;
        self.over = was.over;
    }

    // ---- what is read of it -------------------------------------------------------------------

    /// `limited`: the budget's words once it is spent.
    #[must_use]
    pub fn limited(&self) -> Option<&str> {
        self.stopped.as_deref()
    }

    /// `ended`: the crew's run is over.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.over
    }

    /// `entries`: the log so far.
    #[must_use]
    pub fn entries(&self) -> &[CrewEntry] {
        &self.log
    }

    /// The entries `persist` has not been handed, each once.
    pub fn take_written(&mut self) -> Vec<CrewEntry> {
        let new = self.log[self.written..].to_vec();
        self.written = self.log.len();
        new
    }

    /// `snapshot()`.
    #[must_use]
    pub fn snapshot(&self) -> CrewSnapshot {
        crew_fold::fold(&self.log, true)
    }

    /// `shownUsed()`: the share of its budget used now, for the crew's line; a plan's share is not shown.
    #[must_use]
    pub fn shown_used(&self, now: i64) -> Option<f64> {
        let budget = self.budget.as_ref()?;
        if budget.budget.sanitised().kind == run_profile::PLAN {
            return None;
        }
        budget.measure(&self.log, self.clock(budget, now), None).used
    }

    /// A minutes budget reads the clock as its start and the working time folded from the log, never the night.
    fn clock(&self, budget: &CrewBudget, now: i64) -> i64 {
        if budget.budget.sanitised().kind == run_profile::CLOCK {
            budget.started.wrapping_add(crew_clock::worked(&self.log, now, true))
        } else {
            now
        }
    }

    fn budgeted(&self) -> bool {
        self.budget.as_ref().is_some_and(|b| b.budget.sanitised().kind != run_profile::NONE)
    }

    fn working(&self) -> bool {
        self.snapshot().active().next().is_some()
    }

    // ---- the root -----------------------------------------------------------------------------

    /// `close()`: its clock stopped for good.
    pub fn close(&mut self) {
        self.over = true;
        self.closed = true;
        self.stop_ticking();
    }

    /// `leaps()`: whether the clock leapt since it was last looked at ([`crew_clock::LEAP_MS`]): said in the log, and its stop's
    /// grace goes on from it.
    fn leaps(&mut self, now: i64) {
        let Some(before) = self.looked.filter(|_| !self.over) else { return };
        self.looked = Some(now);
        let by = now.wrapping_sub(before);
        if (-crew_clock::LEAP_MS..=crew_clock::LEAP_MS).contains(&by) {
            return;
        }
        if self.stopped.is_some() {
            self.stopped_at = self.stopped_at.wrapping_add(by);
        }
        self.write(CrewEntry::new(before, crew_log::SUPERVISOR, crew_log::ALIVE));
        self.write(CrewEntry {
            text: crew_clock::LEAPT.to_string(),
            ..CrewEntry::new(now, crew_log::SUPERVISOR, crew_log::ALIVE)
        });
    }

    /// The computer's clock went by `by` more than time did: the computer slept, or its clock was set. What is waited for is
    /// waited for as long as before it (B1224).
    pub fn leapt(&mut self, by: i64) {
        for (at, _, _) in &mut self.timers {
            *at = at.saturating_add(by);
        }
    }

    fn stop_ticking(&mut self) {
        self.ticking = false;
        self.timers.retain(|(_, _, t)| *t != Timer::Tick);
        self.readers.retain(|r| *r != Reader::Ticker);
        if self.asking.as_ref().is_some_and(|a| a.reader == Reader::Ticker) {
            self.steps.push_back(Step::TakeBack);
        }
    }

    /// `rootBusy()`: the root is answering, said once a turn.
    pub fn root_busy(&mut self, now: i64) {
        if self.over {
            return;
        }
        (self.left, self.root_owed) = (false, false);
        let was = std::mem::replace(&mut self.root_idle, false);
        if was || !self.root_seen {
            self.append(CrewEntry::new(now, crew_log::ROOT, crew_log::ROOT_BUSY));
        }
        self.root_seen = true;
    }

    /// `rootDone(why)`: the root's answer is in and nothing cues it again.
    pub fn root_done(&mut self, why: Option<&str>, now: i64) {
        if !self.root_idle {
            self.append(CrewEntry {
                why: why.map(str::to_string),
                ..CrewEntry::new(now, crew_log::ROOT, crew_log::ROOT_IDLE)
            });
        }
        self.root_idle = true;
        (self.left, self.root_owed) = (false, false);
        if why.is_some() {
            self.ended_why = why.map(str::to_string);
        }
        self.end_if_idle(now);
    }

    /// `takenUp(cutOff)`: what the app closed under is taken up again, and nothing of its root was heard since. One cut off in its answer is owed a
    /// turn, and the run does not end with its agents' before it; one that had answered is done, and the run ends with them.
    pub fn taken_up(&mut self, cut_off: bool, now: i64) {
        if self.left {
            // Done, it waits for nobody's Go on.
            (self.root_owed, self.left) = (cut_off, cut_off);
            self.end_if_idle(now);
        }
    }

    fn end_if_idle(&mut self, now: i64) {
        if self.over || self.budget.is_none() || !self.root_idle || self.root_owed || self.working() {
            return;
        }
        // Left by the app and silent since: an agent that still waits for the person's Go on keeps the run open.
        let waits = |t: &TaskView| t.state == TaskState::Stopped && t.resumable;
        if self.left && self.snapshot().tasks.iter().any(waits) {
            return;
        }
        self.over = true;
        self.stop_ticking();
        self.append(CrewEntry {
            text: "The swarm's run is over.".to_string(),
            state: Some(crew_log::OVER.to_string()),
            why: self.ended_why.clone(),
            ..CrewEntry::new(now, crew_log::SUPERVISOR, crew_log::BUDGET)
        });
    }

    /// `rootSpent(u)`: one of the root's model calls.
    pub fn root_spent(&mut self, spent: &Usage, now: i64) -> Gate {
        self.root_busy(now);
        self.append(spend(crew_log::ROOT, spent, None, now));
        self.read_for(Kind::RootSpent, now)
    }

    /// A model call nobody took to its end, of a task that was called off too, or of a root whose run is over: in the log, with what is
    /// said of it, and nothing follows from it but that the budget has it when it is next read. Nothing once the crew is closed.
    pub fn cut_call(&mut self, call: CutCall, now: i64) {
        if !self.closed {
            self.append(call.entry(now));
        }
    }

    /// `beforeRootTool()`: before one of the root's tools; refused with the budget's words once it is spent.
    pub fn before_root_tool(&mut self, now: i64) -> Gate {
        self.root_busy(now);
        if self.over {
            return Gate::Go;
        }
        self.gated(Kind::RootTool, now)
    }

    // ---- a task's work ------------------------------------------------------------------------

    /// `ensureActive()`: whether the task's work goes on.
    #[must_use]
    pub fn goes_on(&self, task: &str) -> bool {
        self.runs.get(task).is_some_and(|r| !r.cancelled)
    }

    fn active(&mut self, task: &str, now: i64) {
        if let Some(run) = self.runs.get_mut(task) {
            run.last_active = now;
        }
    }

    /// `Work.part(name)`: its work begins a part. False when it was stopped.
    pub fn part(&mut self, task: &str, name: &str, now: i64) -> bool {
        if !self.goes_on(task) {
            return false;
        }
        self.active(task, now);
        self.append(CrewEntry { text: take(name, 120), ..CrewEntry::new(now, task, crew_log::PART) });
        true
    }

    /// `Work.transcriptFull()`.
    pub fn transcript_full(&mut self, task: &str, now: i64) {
        self.append(CrewEntry::new(now, task, crew_log::TRANSCRIPT_FULL));
    }

    /// `Work.progress(text)`: at most one line every [`CrewBounds::progress_ms`]. False when it was stopped.
    pub fn progress(&mut self, task: &str, text: &str, now: i64) -> bool {
        if !self.goes_on(task) {
            return false;
        }
        self.active(task, now);
        let every = self.bounds.progress_ms;
        let Some(run) = self.runs.get_mut(task) else { return false };
        if run.last_progress.is_some_and(|last| now.wrapping_sub(last) < every) {
            return true;
        }
        run.last_progress = Some(now);
        self.append(CrewEntry { text: take(text, 200), ..CrewEntry::new(now, task, crew_log::PROGRESS) });
        true
    }

    /// `Work.spent(u, served)`: one model call's use. Past the budget's stop, the third call after it cuts the task.
    pub fn spent(&mut self, task: &str, spent: &Usage, served: &str, now: i64) -> Gate {
        if !self.goes_on(task) {
            return Gate::Stopped;
        }
        self.active(task, now);
        // The call that reaches the stop is not one after it.
        let after = self.stopped.is_some();
        self.append(spend(task, spent, said(served), now));
        let gate = self.read_for(Kind::Spent(task.to_string()), now);
        if after && let Some(run) = self.runs.get_mut(task) {
            run.rounds_after = run.rounds_after.wrapping_add(1);
            if run.rounds_after > crew_budget::GRACE_ROUNDS {
                self.cut_off(task);
            }
        }
        gate
    }

    /// `Work.draft(text)`: what it has written so far. False when it was stopped.
    pub fn draft(&mut self, task: &str, text: &str) -> bool {
        if !self.goes_on(task) {
            return false;
        }
        if !kotlin::is_blank(text)
            && let Some(run) = self.runs.get_mut(task)
        {
            run.draft = Some(text.to_string());
        }
        true
    }

    /// `Work.called(signature)`: true when it has called the very same thing three times running.
    pub fn called(&mut self, task: &str, signature: &str, now: i64) -> bool {
        self.active(task, now);
        let Some(run) = self.runs.get_mut(task) else { return false };
        run.calls.push(signature.to_string());
        if run.calls.len() > 3 {
            run.calls.remove(0);
        }
        crew_rules::circling(&run.calls)
    }

    /// `Work.tool { … }`, before the tool: parked while the person is asked, refused once the budget is spent. After
    /// [`Gate::Go`], or an [`Effect::Go`] that does not refuse, the tool runs and [`Self::tool_done`] follows.
    pub fn tool(&mut self, task: &str, now: i64) -> Gate {
        if !self.goes_on(task) {
            return Gate::Stopped;
        }
        self.gated(Kind::Tool(task.to_string()), now)
    }

    /// `Work.tool { … }`, after the tool, however it ended.
    pub fn tool_done(&mut self, task: &str, now: i64) {
        if let Some(run) = self.runs.get_mut(task) {
            run.busy = run.busy.wrapping_sub(1);
        }
        self.active(task, now);
    }

    // ---- starting, resuming and ending tasks ----------------------------------------------------

    /// `spawn(…)`: a task granted and launched, or refused with why.
    pub fn spawn(&mut self, ask: Spawn<'_>, now: i64) -> Spawned {
        if let Some(words) = &self.stopped {
            return Spawned::refused(format!("{words} Nothing more is started."));
        }
        let crew = self.snapshot();
        if let Some(why) = crew_rules::refusal(&crew, ask.parent, ask.parent_role, ask.role, &self.bounds) {
            return Spawned::refused(why);
        }
        if kotlin::is_blank(ask.brief) {
            return Spawned::refused("A brief is needed: what to find, and how to report it.");
        }
        if let Some(c) = ask.claims.iter().find(|c| !Claim::valid(&c.resource)) {
            return Spawned::refused(format!("\u{201c}{}\u{201d} is not a thing a task can claim.", c.resource));
        }
        if !ask.claims.is_empty() && self.board.is_none() {
            return Spawned::refused("This swarm holds no claims: it can only look.");
        }
        let Some(role) = ask.role else { return Spawned::refused("") };
        let task = format!("t{}", crew.tasks.len() + 1);
        let steps = crew_rules::steps(role, ask.steps);
        if !ask.claims.is_empty()
            && let Some(board) = &self.board
            && let Some(Blocker { resource, holder }) =
                held(board).blocker(&self.holder(&task), &ask.claims, &self.shares(ask.parent))
        {
            // A task further up its line holding one: queued, it would wait on a task that waits on it.
            if ancestors(&crew, ask.parent).iter().any(|t| self.holder(t) == holder) {
                return Spawned::refused(format!(
                    "{resource} is held by a task that started this one: it would wait on itself. Claim it from that task's own work instead."
                ));
            }
            if !ask.wait_claims {
                return Spawned::refused(format!("{resource} is being written by {holder}, and this was not to wait."));
            }
        }
        let brief = kotlin::trim(ask.brief).to_string();
        self.append(CrewEntry {
            to: ask.parent.to_string(),
            text: brief.clone(),
            role: Some(role.name.clone()),
            parent: Some(ask.parent.to_string()),
            steps: Some(steps),
            lane: Some(ask.lane.to_string()),
            model: said(ask.model),
            claims: (!ask.claims.is_empty()).then(|| ask.claims.iter().map(ToString::to_string).collect()),
            ..CrewEntry::new(now, &task, crew_log::SPAWNED)
        });
        let work = Work {
            task: task.clone(),
            role: role.clone(),
            brief,
            steps,
            parent: ask.parent.to_string(),
            last_part: String::new(),
        };
        self.launch(work, ask.lane, ask.claims, false);
        Spawned { task: Some(task), refused: None }
    }

    /// A task's name on the claim board: this crew's and its own.
    fn holder(&self, task: &str) -> String {
        format!("{}/{task}", self.id)
    }

    /// Its starter's claim is shared: one line of work.
    fn shares(&self, parent: &str) -> Vec<String> {
        if parent == crew_log::ROOT { Vec::new() } else { vec![self.holder(parent)] }
    }

    /// `resume(task, role)`: a task the app closed under, running again under its own id; why not, else none.
    pub fn resume(&mut self, task: &str, role: Option<&AgentRole>, now: i64) -> Option<String> {
        if self.over {
            return Some("This swarm's run is over: start a new one.".to_string());
        }
        if let Some(words) = &self.stopped {
            return Some(format!("{words} Nothing more is started."));
        }
        let crew = self.snapshot();
        let Some(v) = crew.task(task) else { return Some(format!("There is no task {task} in this swarm.")) };
        if v.state != TaskState::Stopped {
            return Some(format!("{task} is not stopped: it is {}.", v.state.word()));
        }
        if !v.resumable {
            return Some(format!(
                "{task}'s transcript passed its cap: it cannot be taken up again, only started anew."
            ));
        }
        let Some(role) = role.filter(|r| r.name == v.role) else {
            return Some(format!("{task}'s role, {}, is not one this version knows.", v.role));
        };
        // Said before it is launched, so nothing reads it as still stopped meanwhile.
        self.append(CrewEntry::new(now, task, crew_log::RESUMED));
        let work = Work {
            task: task.to_string(),
            role: role.clone(),
            brief: v.brief.clone(),
            steps: v.steps,
            parent: v.parent.clone(),
            last_part: v.part.clone(),
        };
        let claims = v.claims.iter().filter_map(|c| Claim::parse(c)).collect();
        self.launch(work, &v.lane, claims, true);
        None
    }

    fn launch(&mut self, work: Work, lane: &str, claims: Vec<Claim>, resumed: bool) {
        let task = work.task.clone();
        let run = Run {
            work,
            lane: lane.to_string(),
            claims,
            resumed,
            stage: Stage::Launched,
            pending: true,
            cancelled: false,
            claimed: false,
            said: false,
            last_active: 0,
            watched: 0,
            last_progress: None,
            calls: Vec::new(),
            busy: 0,
            why: None,
            rounds_after: 0,
            draft: None,
            cut: None,
        };
        self.runs.insert(task.clone(), run);
        // Whoever a claim was let go for woke before this task was asked for.
        self.hear_the_board();
        self.steps.push_back(Step::Start(task));
    }

    /// A task's claims before its lane: a task waiting for a writer to finish holds no lane meanwhile.
    fn claim(&mut self, task: &str, now: i64) {
        let holder = self.holder(task);
        let Some(run) = self.runs.get(task) else { return };
        let (Some(board), false) = (self.board.clone(), run.claims.is_empty()) else { return self.queue_up(task, now) };
        let claims = run.claims.clone();
        let shares = self.shares(&run.work.parent);
        let looked = held(&board).look(&holder, &claims, &shares);
        let changed = held(&board).changed();
        match looked {
            Ok(()) => {
                if let Some(run) = self.runs.get_mut(task) {
                    run.claimed = true;
                }
                self.append(CrewEntry { text: list_of(&claims), ..CrewEntry::new(now, task, crew_log::CLAIMED) });
                self.queue_up(task, now);
            }
            Err(why) => {
                if let Some(run) = self.runs.get_mut(task) {
                    run.stage = Stage::Claiming(changed);
                    if !std::mem::replace(&mut run.said, true) {
                        self.append(CrewEntry { text: why, ..CrewEntry::new(now, task, crew_log::CONFLICT) });
                    }
                }
                held(&board).join(&holder);
                self.after(now, RECHECK_MS, Timer::Recheck(task.to_string()));
            }
        }
        // A leaked claim let go of is news to whoever waits.
        self.hear_the_board();
    }

    /// Those of this crew that wait for a claim look again, when the board has changed since they looked.
    fn hear_the_board(&mut self) {
        let Some(board) = self.board.clone() else { return };
        let board = held(&board);
        for holder in board.waiting() {
            let Some(task) = holder.strip_prefix(&self.id).and_then(|rest| rest.strip_prefix('/')) else { continue };
            if let Some(run) = self.runs.get_mut(task)
                && matches!(run.stage, Stage::Claiming(seen) if seen != board.changed())
                && !std::mem::replace(&mut run.pending, true)
            {
                self.steps.push_back(Step::Claim(task.to_string()));
            }
        }
    }

    fn leave_the_board(&mut self, task: &str) {
        let holder = self.holder(task);
        if let Some(board) = &self.board {
            held(board).leave(&holder);
        }
        self.timers.retain(|(_, _, t)| !matches!(t, Timer::Recheck(r) if r == task));
    }

    fn queue_up(&mut self, task: &str, now: i64) {
        let Some(run) = self.runs.get_mut(task) else { return };
        run.stage = Stage::Queued;
        let at_once = &self.seams.at_once;
        let lane = self.lanes.entry(run.lane.clone()).or_insert_with_key(|name| Lane {
            limit: usize::try_from(at_once(name).max(1)).unwrap_or(1),
            ..Lane::default()
        });
        if lane.held < lane.limit {
            lane.held += 1;
            self.begin(task, now);
        } else {
            lane.queue.push_back(task.to_string());
        }
    }

    fn begin(&mut self, task: &str, now: i64) {
        let Some(run) = self.runs.get_mut(task) else { return };
        run.stage = Stage::Working;
        run.last_active = now;
        let work = run.work.clone();
        if !run.resumed {
            self.append(CrewEntry::new(now, task, crew_log::STARTED));
        }
        // The watch is a coroutine of its own: its first pause begins once the work has first paused.
        self.steps.push_back(Step::Set(Timer::Watch(task.to_string())));
        self.inline.push_front(Effect::Begin(Box::new(work)));
    }

    /// A lane's place given back: to the next in its queue, else free.
    fn leave_lane(&mut self, task: &str) {
        let Some(lane) = self.runs.get(task).and_then(|r| self.lanes.get_mut(&r.lane)) else { return };
        // One stopped while it queued is out of the queue already, though its end is still to be said.
        while lane.queue.front().is_some_and(|next| self.runs.get(next).is_none_or(|r| r.cancelled)) {
            lane.queue.pop_front();
        }
        match lane.queue.pop_front() {
            Some(next) => {
                if let Some(run) = self.runs.get_mut(&next) {
                    run.pending = true;
                }
                self.steps.push_back(Step::Granted(next));
            }
            None => lane.held = lane.held.saturating_sub(1),
        }
    }

    /// The host's word that a task's work ended, and how.
    pub fn ended(&mut self, task: &str, end: End, now: i64) {
        if self.runs.get(task).is_none_or(|r| r.stage != Stage::Working) {
            return;
        }
        self.timers.retain(|(_, _, t)| !matches!(t, Timer::Watch(w) if w == task));
        self.drop_calls_of(task, now);
        self.leave_lane(task);
        let outcome = match end {
            End::Outcome(outcome) => Some(outcome),
            End::Threw(why) => Some(Outcome { failed: Some(why), ..Outcome::default() }),
            End::Cancelled => None,
        };
        self.unwind(task, outcome, now);
    }

    /// The `finally` of a task: its claims let go, its report and its end said.
    fn unwind(&mut self, task: &str, outcome: Option<Outcome>, now: i64) {
        let Some(run) = self.runs.remove(task) else { return };
        if run.claimed
            && let Some(board) = self.board.clone()
        {
            held(&board).release(&self.holder(task));
            self.hear_the_board();
            self.append(CrewEntry { text: list_of(&run.claims), ..CrewEntry::new(now, task, crew_log::RELEASED) });
        }
        let ended = |state: &str, text: String, served: Option<String>| CrewEntry {
            to: run.work.parent.clone(),
            state: Some(state.to_string()),
            text,
            served,
            ..CrewEntry::new(now, task, crew_log::ENDED)
        };
        let (report, end) = match (outcome, run.cut, run.why) {
            (Some(Outcome { report, failed: None, served }), _, _) => {
                (Some(report), ended(crew_log::DONE, String::new(), said(&served)))
            }
            (Some(Outcome { report, failed: Some(why), served }), _, _) => {
                (Some(report), ended(crew_log::FAILED, why, said(&served)))
            }
            (None, Some(cut), _) => {
                let draft = run.draft.filter(|d| !kotlin::is_blank(d));
                let state = if draft.is_some() { crew_log::DONE } else { crew_log::CANCELLED };
                (draft, ended(state, cut, None))
            }
            (None, None, Some(stalled)) => (None, ended(crew_log::FAILED, stalled, None)),
            (None, None, None) => (None, ended(crew_log::CANCELLED, "Cancelled.".to_string(), None)),
        };
        if let Some(report) = report.filter(|r| !kotlin::is_blank(r)) {
            self.append(CrewEntry {
                to: run.work.parent.clone(),
                text: report,
                ..CrewEntry::new(now, task, crew_log::REPORT)
            });
        }
        self.append(end);
        self.end_if_idle(now);
    }

    /// `cancel(ids)`: them and every task they started, deepest first; how many were still running.
    pub fn cancel(&mut self, ids: &[String]) -> usize {
        fn add(crew: &CrewSnapshot, id: &str, all: &mut Vec<String>) {
            for child in crew.children(id) {
                add(crew, &child.id, all);
            }
            if !all.iter().any(|a| a == id) {
                all.push(id.to_string());
            }
        }
        self.hear_the_board();
        let crew = self.snapshot();
        let mut all = Vec::new();
        for id in ids {
            add(&crew, id, &mut all);
        }
        all.retain(|id| self.runs.contains_key(id) || self.ghosts.contains(id));
        for id in &all {
            self.cancel_one(id);
        }
        all.len()
    }

    /// `cancelAll()`.
    pub fn cancel_all(&mut self) -> usize {
        let ids: Vec<String> = self.snapshot().active().map(|t| t.id.clone()).collect();
        self.cancel(&ids)
    }

    fn cancel_one(&mut self, task: &str) {
        let Some(run) = self.runs.get_mut(task) else { return };
        if std::mem::replace(&mut run.cancelled, true) {
            return;
        }
        match run.stage {
            Stage::Working => self.steps.push_back(Step::Tell(Effect::Stop(task.to_string()))),
            _ if run.pending => {}
            _ => {
                run.pending = true;
                self.steps.push_back(Step::Unwind(task.to_string()));
            }
        }
    }

    // ---- waiting, notes and the tray ------------------------------------------------------------

    /// `wait(ids, all, timeoutMs, waiter)`: until the tasks have ended, all of them or any one, or the time passes.
    pub fn wait(&mut self, ids: &[String], all: bool, timeout_ms: i64, waiter: Option<&str>, now: i64) -> Waiting {
        let crew = self.snapshot();
        let known: Vec<String> = ids.iter().filter(|id| crew.task(id).is_some()).cloned().collect();
        if known.is_empty() {
            return Waiting::Over(Vec::new());
        }
        // The root waiting on its agents is not working on its own: its wait is marked, and the clock follows them.
        let marks = waiter == Some(crew_log::ROOT) && self.budget.is_some() && !self.over;
        if marks {
            self.append(CrewEntry::new(now, crew_log::ROOT, crew_log::ROOT_WAITING));
        }
        let call = self.new_call();
        let task = waiter.filter(|w| self.runs.contains_key(*w)).map(str::to_string);
        let wait = Wait { task, known, all, marks, queued: false };
        let over = timeout_ms <= 0 || self.is_met(&wait);
        self.waiters.join(call);
        self.waits.insert(call, wait);
        if over {
            return Waiting::Over(self.stop_waiting(call, now));
        }
        self.after(now, timeout_ms, Timer::WaitOver(call));
        Waiting::Wait(call)
    }

    fn is_met(&self, wait: &Wait) -> bool {
        let crew = self.snapshot();
        let mut ended = wait.known.iter().map(|id| crew.task(id).is_some_and(|t| t.state.ended()));
        if wait.all { ended.all(|e| e) } else { ended.any(|e| e) }
    }

    /// A wait over, met or not, or its waiter stopped: the root is awake again, and its tasks as they stand.
    fn stop_waiting(&mut self, call: Call, now: i64) -> Vec<TaskView> {
        self.waiters.leave(&call);
        self.timers.retain(|(_, _, t)| *t != Timer::WaitOver(call));
        let Some(wait) = self.waits.remove(&call) else { return Vec::new() };
        if wait.marks {
            self.append(CrewEntry::new(now, crew_log::ROOT, crew_log::ROOT_WOKE));
        }
        let crew = self.snapshot();
        wait.known.iter().filter_map(|id| crew.task(id).cloned()).collect()
    }

    /// `send(from, to, text)`: a note; why not, or none when sent.
    pub fn send(&mut self, from: &str, to: &str, text: &str, now: i64) -> Option<String> {
        if kotlin::is_blank(text) {
            return Some("An empty note is not sent.".to_string());
        }
        if to != crew_log::ROOT && self.snapshot().task(to).is_none() {
            return Some(format!("There is no task {to} in this swarm."));
        }
        if to == from {
            return Some("A note to yourself is not sent.".to_string());
        }
        self.append(CrewEntry {
            to: to.to_string(),
            text: kotlin::trim(text).to_string(),
            ..CrewEntry::new(now, from, crew_log::NOTE)
        });
        None
    }

    /// `unread(task)`: its messages not yet read.
    #[must_use]
    pub fn unread(&self, task: &str) -> usize {
        crew_fold::inbox(&self.log, task, self.read_to.get(task).copied().unwrap_or(0)).len()
    }

    /// The notes to `task` from `sender` that it has not read.
    #[must_use]
    pub fn unread_from(&self, task: &str, sender: &str) -> usize {
        let unread = crew_fold::inbox(&self.log, task, self.read_to.get(task).copied().unwrap_or(0));
        unread.into_iter().filter(|e| e.kind == crew_log::NOTE && e.from == sender).count()
    }

    /// `inbox(task)`: its messages not yet read, marked read.
    pub fn inbox(&mut self, task: &str) -> Vec<CrewEntry> {
        let after = self.read_to.get(task).copied().unwrap_or(0);
        let got = crew_fold::inbox(&self.log, task, after).into_iter().cloned().collect();
        self.read_to.insert(task.to_string(), self.log.last().map_or(after, |e| e.seq));
        got
    }

    /// `unresumable(task, why)`: its transcript is gone or torn.
    pub fn unresumable(&mut self, task: &str, why: &str, now: i64) {
        self.append(CrewEntry { text: why.to_string(), ..CrewEntry::new(now, task, crew_log::TRANSCRIPT_FULL) });
    }

    /// `waiting(task, question)`: it waits on the person in the Questions tray.
    pub fn waiting(&mut self, task: &str, question: &str, now: i64) {
        self.append(CrewEntry {
            to: crew_log::PERSON.to_string(),
            text: take(question, 500),
            ..CrewEntry::new(now, task, crew_log::WAITING)
        });
    }

    /// `answered(task, yes)`: the person answered in the tray.
    pub fn answered(&mut self, task: &str, yes: bool, now: i64) {
        self.append(CrewEntry {
            to: task.to_string(),
            text: if yes { "yes" } else { "no" }.to_string(),
            ..CrewEntry::new(now, crew_log::PERSON, crew_log::ANSWERED)
        });
    }

    // ---- the budget -----------------------------------------------------------------------------

    /// Whether `task` has been told to stop. From that moment what it waited for never comes back to it, even what is due
    /// at the same one: only the stop does ([`Effect::Stop`]). One that cannot be stopped where it waits still gets it.
    #[must_use]
    pub fn is_stopped(&self, task: &str) -> bool {
        self.runs.get(task).is_some_and(|run| run.cancelled)
    }

    fn new_call(&mut self) -> Call {
        self.made += 1;
        Call(self.made)
    }

    /// A tool's way in: it waits while the crew is parked, then reads the budget.
    fn gated(&mut self, kind: Kind, now: i64) -> Gate {
        if self.parked {
            let call = self.new_call();
            self.calls.insert(call, kind);
            self.parked_calls.join(call);
            return Gate::Wait(call);
        }
        self.read_for(kind, now)
    }

    fn read_for(&mut self, kind: Kind, now: i64) -> Gate {
        let call = self.new_call();
        if self.check(Reader::Call(call), now) {
            return match self.goes(&kind, now) {
                Some(why) => Gate::Refused(why),
                None => Gate::Go,
            };
        }
        self.calls.insert(call, kind);
        Gate::Wait(call)
    }

    /// What follows a reading of the budget in the call that asked for it; the words of its refusal.
    fn goes(&mut self, kind: &Kind, now: i64) -> Option<String> {
        match kind {
            Kind::Tool(task) => {
                if self.stopped.is_none()
                    && let Some(run) = self.runs.get_mut(task)
                {
                    run.busy = run.busy.wrapping_add(1);
                    run.last_active = now;
                }
                self.stopped.clone()
            }
            Kind::RootTool => self.stopped.clone(),
            Kind::Spent(_) | Kind::RootSpent => None,
        }
    }

    /// `check()`: reads the budget, and asks or stops by it. False when the reader has to wait: for the person, or for its
    /// turn.
    fn check(&mut self, reader: Reader, now: i64) -> bool {
        if self.over || self.stopped.is_some() || !self.budgeted() {
            return true;
        }
        self.leaps(now);
        if self.reading {
            self.readers.push_back(reader);
            return false;
        }
        self.reading = true;
        self.read(reader, now)
    }

    /// The reading, `checking` held.
    fn read(&mut self, reader: Reader, now: i64) -> bool {
        if let Some(budget) = self.budget.as_ref().filter(|_| !self.over && self.stopped.is_none()) {
            let plan = (budget.budget.sanitised().kind == run_profile::PLAN).then(|| (self.seams.plan_now)()).flatten();
            let measure: Measure = budget.measure(&self.log, self.clock(budget, now), plan);
            match measure.used {
                Some(used) if (crew_budget::ASK_AT..1.0).contains(&used) && !self.asked && self.asks_near_end => {
                    let question = budget.ask_words(&measure);
                    self.asked = true;
                    self.parked = true;
                    // The beat waits with it: how long the person takes is no leap.
                    self.looked = None;
                    self.append(CrewEntry {
                        to: crew_log::PERSON.to_string(),
                        text: question.clone(),
                        state: Some(crew_log::ASKED.to_string()),
                        ..CrewEntry::new(now, crew_log::SUPERVISOR, crew_log::BUDGET)
                    });
                    self.asking = Some(Asking { reader, used });
                    self.inline.push_front(Effect::Ask(question));
                    return false;
                }
                Some(used) if used < 1.0 || used.is_nan() => {}
                _ => {
                    let words = budget.spent_words(&measure);
                    self.stop(words, now);
                }
            }
        }
        self.read_next();
        true
    }

    /// `checking` let go: the next reader's.
    fn read_next(&mut self) {
        match self.readers.pop_front() {
            Some(next) => self.steps.push_back(Step::Read(next)),
            None => self.reading = false,
        }
    }

    /// The crew is parked no longer: whoever waited for that hears it.
    fn unpark(&mut self) {
        if std::mem::replace(&mut self.parked, false) {
            self.steps.extend(self.parked_calls.all().into_iter().map(Step::Unparked));
        }
    }

    /// The person's answer to the budget's question; a question that failed is a no.
    pub fn answer(&mut self, yes: bool, now: i64) {
        let Some(Asking { reader, used }) = self.asking.take() else { return };
        self.unpark();
        self.looked = Some(now);
        if self.over {
            // The run ended, or was let go of, while it was asked: there is nothing left to go on with or to stop (B93).
        } else if yes {
            self.append(CrewEntry {
                text: "Go on.".to_string(),
                state: Some(crew_log::GOING_ON.to_string()),
                ..CrewEntry::new(now, crew_log::PERSON, crew_log::BUDGET)
            });
        } else if let Some(budget) = &self.budget {
            let of = budget.budget.words();
            self.stop(format!("The person stopped it at {} % of its budget of {of}.", percent(used)), now);
        }
        self.read_next();
        self.has_read(reader, now);
    }

    /// A reader goes on: a call by its answer, the ticker to its next beat.
    fn has_read(&mut self, reader: Reader, now: i64) {
        match reader {
            Reader::Ticker => self.ticked(now),
            Reader::Call(call) => {
                let Some(kind) = self.calls.remove(&call) else { return };
                let effect = Effect::Go(call, self.goes(&kind, now));
                self.inline.push_front(effect);
            }
        }
    }

    /// `stop(words)`: nothing more starts, and those still waiting their turn are cancelled.
    fn stop(&mut self, words: String, now: i64) {
        self.stopped = Some(words.clone());
        self.stopped_at = now;
        let waiting: Vec<String> =
            self.snapshot().tasks.iter().filter(|t| t.state == TaskState::Queued).map(|t| t.id.clone()).collect();
        self.unpark();
        self.append(CrewEntry {
            text: words,
            state: Some(crew_log::STOPPED.to_string()),
            ..CrewEntry::new(now, crew_log::SUPERVISOR, crew_log::BUDGET)
        });
        for task in waiting {
            self.cancel_one(&task);
        }
    }

    fn cut_off(&mut self, task: &str) {
        let words = format!("Stopped: {}", self.stopped.as_deref().unwrap_or("its budget is spent."));
        let Some(run) = self.runs.get_mut(task) else { return };
        if run.cut.is_none() {
            run.cut = Some(words);
            self.cancel_one(task);
        }
    }

    /// The ticker once its reading is done: what is past its grace is cut, and it beats again.
    fn ticked(&mut self, now: i64) {
        if !self.ticking {
            return;
        }
        if self.stopped.is_some() && now.wrapping_sub(self.stopped_at) >= crew_budget::GRACE_MS {
            let late: Vec<String> = self.snapshot().active().map(|t| t.id.clone()).collect();
            for task in late {
                self.cut_off(&task);
            }
        }
        // Spent, and every task ended: nothing is left to watch.
        if self.over || (self.stopped.is_some() && !self.working()) {
            self.ticking = false;
            self.looked = None;
        } else {
            self.after(now, crew_budget::TICK_MS, Timer::Tick);
        }
    }

    /// Whether a woken call is still waited for. A task stopped after it was woken ends now, where it would have gone on.
    fn hears(&mut self, call: Call) -> bool {
        let task = match self.calls.get(&call) {
            Some(Kind::Tool(task) | Kind::Spent(task)) => task.clone(),
            Some(Kind::RootTool | Kind::RootSpent) => return true,
            None => return false,
        };
        let on = self.goes_on(&task);
        if !on {
            self.stop_now(&task);
        }
        on
    }

    /// A cancelled task's stop, the next thing done.
    fn stop_now(&mut self, task: &str) {
        let stop = Effect::Stop(task.to_string());
        self.steps.retain(|s| !matches!(s, Step::Tell(e) if *e == stop));
        self.inline.push_front(stop);
    }

    /// The calls of a stopped task go no further; a question one of them asked is taken back.
    fn drop_calls_of(&mut self, task: &str, now: i64) {
        let of = |kind: &Kind| matches!(kind, Kind::Tool(t) | Kind::Spent(t) if t == task);
        let calls: Vec<Call> = self.calls.iter().filter(|(_, k)| of(k)).map(|(c, _)| *c).collect();
        for call in calls {
            self.give_up(call, now);
        }
    }

    /// A waiting call whose caller was stopped (the root's, by the person's Stop): it is waited for no longer.
    pub fn give_up(&mut self, call: Call, now: i64) {
        if self.waits.contains_key(&call) {
            self.stop_waiting(call, now);
        }
        if self.calls.remove(&call).is_none() {
            return;
        }
        self.parked_calls.leave(&call);
        self.readers.retain(|r| *r != Reader::Call(call));
        self.take_back(Reader::Call(call));
    }

    /// The question of a reader stopped as it asked is asked no longer.
    fn take_back(&mut self, reader: Reader) {
        if self.asking.as_ref().is_some_and(|a| a.reader == reader) {
            self.asking = None;
            self.unpark();
            self.read_next();
            self.inline.push_front(Effect::Unasked);
        }
    }

    // ---- the queue ------------------------------------------------------------------------------

    fn after(&mut self, now: i64, ms: i64, timer: Timer) {
        let place = self.place();
        self.timers.push((now.saturating_add(ms.max(0)), place, timer));
    }

    /// When the engine next has something to do by itself.
    #[must_use]
    pub fn next_due(&self) -> Option<i64> {
        self.timers.iter().map(|(at, _, _)| *at).min()
    }

    fn append(&mut self, entry: CrewEntry) {
        self.leaps(entry.at);
        self.write(entry);
    }

    fn write(&mut self, entry: CrewEntry) {
        let seq = self.log.last().map_or(0, |e| e.seq).wrapping_add(1);
        self.log.push(CrewEntry { seq, ..entry });
        for call in self.waiters.all() {
            if let Some(wait) = self.waits.get_mut(&call)
                && !std::mem::replace(&mut wait.queued, true)
            {
                self.steps.push_back(Step::Look(call));
            }
        }
    }

    /// What the engine has to do now, a step at a time, until something is the host's to do: that, or none when all is
    /// done until [`Self::next_due`]. The host does each effect before it asks for the next.
    pub fn pump(&mut self, now: i64) -> Option<Effect> {
        self.hear_the_board();
        loop {
            if let Some(effect) = self.at_once(now) {
                return Some(effect);
            }
            match self.steps.pop_front()? {
                Step::Tell(effect) => return Some(effect),
                step => self.run(step, now),
            }
        }
    }

    /// The part of [`Self::pump`] that waits for nothing: what the last call led to by itself, and what is due by the
    /// clock. Kotlin does all that is due at one moment before anything a resumed coroutine does; a host with timers of
    /// its own keeps that order by taking [`Self::at_once_before`] each of them that is due, this after the last, and
    /// [`Self::pump`] once they are done.
    pub fn at_once(&mut self, now: i64) -> Option<Effect> {
        self.at_once_before(now, u64::MAX)
    }

    /// The place, among the engine's own timers, of one its host sets now: of two due at one moment, Kotlin's clock goes
    /// by the one set first.
    pub fn place(&mut self) -> u64 {
        self.set += 1;
        self.set
    }

    /// [`Self::at_once`], of the engine's timers only those set before `place`.
    pub fn at_once_before(&mut self, now: i64, place: u64) -> Option<Effect> {
        let is_due = |(at, set, _): &(i64, u64, Timer)| *at <= now && *set < place;
        let mut due: Vec<(i64, u64, Timer)> = self.timers.iter().filter(|t| is_due(t)).cloned().collect();
        self.timers.retain(|t| !is_due(t));
        due.sort_by_key(|(at, set, _)| (*at, *set));
        self.fired.extend(due.into_iter().map(|(_, _, timer)| timer));
        loop {
            if let Some(effect) = self.inline.pop_front() {
                return Some(effect);
            }
            match self.fired.pop_front()? {
                Timer::Tick => self.tick(now),
                Timer::Watch(task) => self.watch(&task, now),
                Timer::WaitOver(call) => self.steps.push_back(Step::TimedOut(call)),
                Timer::Recheck(task) => {
                    if let Some(run) = self.runs.get_mut(&task)
                        && !std::mem::replace(&mut run.pending, true)
                    {
                        self.steps.push_back(Step::Claim(task));
                    }
                }
            }
        }
    }

    fn run(&mut self, step: Step, now: i64) {
        match step {
            Step::Start(task) => {
                if self.unpend(&task) {
                    // Cancelled before it ever began: its end is said by a job of its own.
                    self.runs.remove(&task);
                    self.ghosts.insert(task.clone());
                    self.steps.push_back(Step::NeverBegan(task));
                } else {
                    self.claim(&task, now);
                }
            }
            Step::NeverBegan(task) => {
                let to = self.snapshot().task(&task).map_or_else(String::new, |t| t.parent.clone());
                self.append(CrewEntry {
                    to,
                    state: Some(crew_log::CANCELLED.to_string()),
                    text: "Cancelled before it began.".to_string(),
                    ..CrewEntry::new(now, &task, crew_log::ENDED)
                });
                // The last of them, and the root done: the run is over with it.
                self.end_if_idle(now);
            }
            Step::Claim(task) => {
                self.leave_the_board(&task);
                if self.unpend(&task) { self.unwind(&task, None, now) } else { self.claim(&task, now) }
            }
            Step::Granted(task) => {
                if self.unpend(&task) {
                    self.leave_lane(&task);
                    self.unwind(&task, None, now);
                } else {
                    self.begin(&task, now);
                }
            }
            Step::Unwind(task) => {
                self.leave_the_board(&task);
                if let Some(lane) = self.runs.get(&task).and_then(|r| self.lanes.get_mut(&r.lane)) {
                    lane.queue.retain(|t| *t != task);
                }
                self.unwind(&task, None, now);
            }
            Step::TakeBack => self.take_back(Reader::Ticker),
            Step::Unparked(call) => {
                self.parked_calls.leave(&call);
                if self.hears(call) && self.check(Reader::Call(call), now) {
                    self.has_read(Reader::Call(call), now);
                }
            }
            Step::Read(reader) => {
                let gone = match reader {
                    Reader::Call(call) => !self.hears(call),
                    Reader::Ticker => !self.ticking,
                };
                if gone {
                    self.read_next();
                } else if self.read(reader, now) {
                    self.has_read(reader, now);
                }
            }
            Step::Look(call) => {
                let Some(wait) = self.waits.get_mut(&call) else { return };
                wait.queued = false;
                let wait = wait.clone();
                if let Some(task) = wait.task.as_deref().filter(|t| !self.goes_on(t)) {
                    self.stop_now(task);
                } else if self.is_met(&wait) {
                    self.woken(call, now);
                }
            }
            Step::TimedOut(call) => {
                if self.waits.contains_key(&call) {
                    self.woken(call, now);
                }
            }
            Step::Set(timer) => {
                let (ms, on) = match &timer {
                    Timer::Watch(task) => {
                        let working = self.runs.get(task).is_some_and(|r| r.stage == Stage::Working);
                        (self.bounds.stall_ms / 4, working)
                    }
                    _ => (crew_budget::TICK_MS, self.ticking),
                };
                if on && !self.timers.iter().any(|(_, _, t)| *t == timer) {
                    match &timer {
                        Timer::Watch(task) => {
                            if let Some(run) = self.runs.get_mut(task) {
                                run.watched = now;
                            }
                        }
                        _ => self.looked = Some(now),
                    }
                    self.after(now, ms, timer);
                }
            }
            Step::Tell(_) => {}
        }
    }

    fn woken(&mut self, call: Call, now: i64) {
        let views = self.stop_waiting(call, now);
        self.inline.push_front(Effect::Waited(call, views));
    }

    /// A task's step is taken from the queue: whether it was cancelled meanwhile.
    fn unpend(&mut self, task: &str) -> bool {
        self.runs.get_mut(task).is_some_and(|run| {
            run.pending = false;
            run.cancelled
        })
    }

    fn tick(&mut self, now: i64) {
        if !self.ticking {
            return;
        }
        self.leaps(now);
        // Once a minute while it works, a sign of life: the clock's evidence that the app was running (`CrewClock`).
        self.beat = self.beat.wrapping_add(1);
        if self.beat % 4 == 0 && self.working() {
            self.append(CrewEntry::new(now, crew_log::SUPERVISOR, crew_log::ALIVE));
        }
        if self.check(Reader::Ticker, now) {
            self.ticked(now);
        }
    }

    /// `watchdog(task)`: ends a task that has written nothing to the log for [`CrewBounds::stall_ms`]; a crew parked on the
    /// person's answer waits, and is not stalled. The watch ends with its task's cancel, however long the task takes to go.
    fn watch(&mut self, task: &str, now: i64) {
        let stall = self.bounds.stall_ms;
        let parked = self.parked;
        let watched = |r: &&mut Run| r.stage == Stage::Working && !r.cancelled;
        let Some(run) = self.runs.get_mut(task).filter(watched) else { return };
        // What the computer slept through, or its clock was set by, is no quiet of the task's.
        let gone = now.wrapping_sub(std::mem::replace(&mut run.watched, now));
        if !(0..=stall / 4 + crew_clock::LEAP_MS).contains(&gone) {
            let more = if gone > 0 { gone.wrapping_sub(stall / 4) } else { 0 };
            run.last_active = run.last_active.wrapping_add(more).min(now);
        }
        if parked {
            run.last_active = now;
        } else if run.busy <= 0 && now.wrapping_sub(run.last_active) >= stall {
            run.why = Some(format!("Stalled: nothing for {} minutes.", stall / 60_000));
            self.cancel_one(task);
            return;
        }
        self.after(now, stall / 4, Timer::Watch(task.to_string()));
    }
}

/// One model call's use, as an entry.
fn spend(from: &str, u: &Usage, served: Option<String>, now: i64) -> CrewEntry {
    CrewEntry {
        input: u.input,
        output: u.output,
        cache_read: u.cache_read,
        cache_write: u.cache_write,
        cost_usd: u.cost_usd,
        served,
        ..CrewEntry::new(now, from, crew_log::SPENT)
    }
}

/// `claims.joinToString(", ")`.
fn list_of(claims: &[Claim]) -> String {
    claims.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

/// `ancestors(task)`: it and every task above it in its line, up to the root.
fn ancestors(crew: &CrewSnapshot, task: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut at = task.to_string();
    while at != crew_log::ROOT && !at.is_empty() && !out.contains(&at) {
        out.push(at.clone());
        let Some(view) = crew.task(&at) else { break };
        at.clone_from(&view.parent);
    }
    out
}
