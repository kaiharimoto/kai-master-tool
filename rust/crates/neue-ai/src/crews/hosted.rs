//! One crew's engine at work (`CrewEngine.kt`'s coroutines): a thread for each task under way, one that sleeps until the
//! engine next has something to do by itself, and nothing at all while no task runs and no clock ticks.
//!
//! - **The engine is asked under one lock**, and what it answers is done in its order; its log goes to whoever keeps it before
//!   what follows from it is done.
//! - **Nothing of anybody else's is called under that lock** but [`Works::written`]: a task's [`Stop`] is stopped once the
//!   lock is let go of, so what a tool does as it ends may ask the crew again.
//! - A task that breaks down in the app itself ends as one that failed, and takes nothing else with it.

use std::collections::BTreeMap;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::agent_loop::Thrown;
use neue_core::ai::chat::Usage;
use neue_core::ai::crew::agent_role::AgentRole;
use neue_core::ai::crew::crew_clock::LEAP_MS;
use neue_core::ai::crew::crew_engine::{
    Board, Call, CrewEngine, CutCall, Effect, End, Gate, Made, Outcome, Spawn, Spawned, Waiting, Work,
};
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskView};
use neue_core::ai::crew::crew_log::CrewEntry;
use neue_core::kotlinx::Failure;
use neue_net::live::Stop;

use crate::awake::BEAT;
use crate::traces::Clock;

use super::handing::Handing;

/// What a crew asks of whoever hosts it.
pub trait Works: Send + Sync {
    /// A task's work, on a thread of its own, to its end.
    ///
    /// # Errors
    ///
    /// It broke down, with these words: the task failed.
    fn work(&self, task: &Task) -> Result<Outcome, String>;

    /// The person asked whether to go on past most of the budget; `stop` takes the question back. Called on a thread of its
    /// own.
    fn ask(&self, question: &str, stop: &Stop) -> bool;

    /// New entries of its log, each once and in order. Called while the crew is held: it hands them on and asks nothing back.
    fn written(&self, entries: Vec<CrewEntry>);
}

/// Told that who holds what has changed, for the other crews that may wait for it.
pub type Ring = Arc<dyn Fn() + Send + Sync>;

/// It was stopped: whatever was asked for it is not done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopped;

/// One crew, for every thread that asks.
#[derive(Clone)]
pub struct Crew(Arc<Inner>);

struct Inner {
    clock: Arc<dyn Clock>,
    works: Arc<dyn Works>,
    board: Option<Board>,
    ring: Ring,
    held: Mutex<Held>,
    bell: Condvar,
}

struct Held {
    engine: CrewEngine,
    /// The stop of each task under way.
    tasks: BTreeMap<String, Stop>,
    /// Calls that may go on, or are refused with the budget's words, not yet heard by who waits.
    gone: BTreeMap<Call, Option<String>>,
    waited: BTreeMap<Call, Vec<TaskView>>,
    question: Option<Stop>,
    /// The thread that wakes for what is due runs.
    timed: bool,
    /// The clock as it was last looked at, by the wall and by the time that went by.
    looked: (i64, Instant),
    /// The board's changes the others were told of.
    rung: u64,
    /// What each of the crew was handed of the reports and messages for it.
    handing: BTreeMap<String, Handing>,
}

impl std::fmt::Debug for Crew {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Crew").finish_non_exhaustive()
    }
}

/// Who waits, and how it is heard that they were stopped.
#[derive(Clone, Copy)]
enum Who<'a> {
    /// The conversation's own run.
    Root(&'a Stop),
    /// A task of this crew: the engine knows.
    Task(&'a str),
}

impl Crew {
    /// The crew at its start, or taken up again from its log.
    ///
    /// # Errors
    ///
    /// Its profile cannot be written.
    pub fn new(made: Made, works: Arc<dyn Works>, clock: Arc<dyn Clock>, ring: Ring) -> Result<Self, Failure> {
        Self::again((made, Vec::new()), works, clock, ring)
    }

    /// The same, with the calls to a model the app ended under.
    ///
    /// # Errors
    ///
    /// As [`Self::new`]'s.
    pub fn again(
        (made, cut): (Made, Vec<CutCall>),
        works: Arc<dyn Works>,
        clock: Arc<dyn Clock>,
        ring: Ring,
    ) -> Result<Self, Failure> {
        let board = made.board.clone();
        let now = clock.now();
        let engine = CrewEngine::again(made, cut, now)?;
        let held = Held {
            engine,
            tasks: BTreeMap::new(),
            gone: BTreeMap::new(),
            waited: BTreeMap::new(),
            question: None,
            timed: false,
            looked: (now, Instant::now()),
            rung: 0,
            handing: BTreeMap::new(),
        };
        let crew = Self(Arc::new(Inner { clock, works, board, ring, held: Mutex::new(held), bell: Condvar::new() }));
        crew.with(|_, _| ());
        Ok(crew)
    }

    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The engine asked, and all that follows from it done.
    fn with<R>(&self, ask: impl FnOnce(&mut CrewEngine, i64) -> R) -> R {
        let mut held = self.held();
        let now = self.looks(&mut held);
        let answer = ask(&mut held.engine, now);
        let stops = self.drive(&mut held);
        drop(held);
        self.after(stops);
        answer
    }

    /// Does what the engine answers until it has nothing more to do now; the stops to stop once it is let go of.
    fn drive(&self, held: &mut Held) -> Vec<Stop> {
        let mut stops = Vec::new();
        loop {
            // Before what follows from them: that a task is there is known before the board is asked for its claims.
            self.written(held);
            let effect = held.engine.pump(self.0.clock.now());
            self.written(held);
            match effect {
                None => break,
                Some(Effect::Begin(work)) => self.begin(held, *work),
                Some(Effect::Stop(task)) => stops.extend(held.tasks.get(&task).cloned()),
                Some(Effect::Ask(question)) => {
                    let stop = Stop::new();
                    held.question = Some(stop.clone());
                    let crew = self.clone();
                    let asking = thread::Builder::new().name("neue-crew-ask".into()).spawn(move || {
                        let yes = crew.0.works.ask(&question, &stop);
                        if !stop.stopped() {
                            crew.with(|engine, now| engine.answer(yes, now));
                        }
                    });
                    if asking.is_err() {
                        // Nobody could be asked: a question that failed is a no.
                        held.engine.answer(false, self.0.clock.now());
                    }
                }
                Some(Effect::Unasked) => stops.extend(held.question.take()),
                Some(Effect::Go(call, refused)) => {
                    held.gone.insert(call, refused);
                }
                Some(Effect::Waited(call, views)) => {
                    held.waited.insert(call, views);
                }
            }
        }
        if !held.timed && held.engine.next_due().is_some() {
            let crew = self.clone();
            held.timed = thread::Builder::new().name("neue-crew-clock".into()).spawn(move || crew.keeps_time()).is_ok();
        }
        self.0.bell.notify_all();
        stops
    }

    fn written(&self, held: &mut Held) {
        let new = held.engine.take_written();
        if !new.is_empty() {
            self.0.works.written(new);
        }
    }

    fn begin(&self, held: &mut Held, work: Work) {
        let id = work.task.clone();
        let stop = Stop::new();
        held.tasks.insert(id.clone(), stop.clone());
        let ending = Ending { task: Task { crew: self.clone(), work, stop }, outcome: None };
        let begun = thread::Builder::new().name("neue-crew-task".into()).spawn(move || {
            let mut ending = ending;
            ending.outcome = Some(ending.task.crew.0.works.work(&ending.task));
        });
        if let Err(why) = begun {
            // Its end was said by the thread's own things let go of, had there been one: here it is said by hand, below.
            held.tasks.remove(&id);
            held.engine.ended(&id, End::Threw(format!("The agent could not begin: {why}")), self.0.clock.now());
        }
    }

    /// What is done once the crew is let go of.
    fn after(&self, stops: Vec<Stop>) {
        for stop in stops {
            stop.stop();
        }
        let Some(board) = &self.0.board else { return };
        let changed = board.lock().unwrap_or_else(PoisonError::into_inner).changed();
        if std::mem::replace(&mut self.held().rung, changed) != changed {
            (self.0.ring)();
        }
    }

    /// The time. One that went by more than a beat of [`Self::keeps_time`] can account for, the computer slept through; one that
    /// went back, or on by more than time did, was set. What the engine waits for is waited for as long as before it (B1224).
    fn looks(&self, held: &mut Held) -> i64 {
        let (was, since) = std::mem::replace(&mut held.looked, (self.0.clock.now(), Instant::now()));
        let now = held.looked.0;
        let wall = now.wrapping_sub(was);
        let went = i64::try_from(since.elapsed().as_millis()).unwrap_or(i64::MAX);
        let by = if held.timed && went >= LEAP_MS { wall } else { wall.wrapping_sub(went) };
        if by.abs() >= LEAP_MS {
            held.engine.leapt(by);
        }
        now
    }

    /// The thread that wakes when something is due, and ends when nothing is.
    fn keeps_time(&self) {
        let mut held = self.held();
        while let Some(due) = held.engine.next_due() {
            let now = self.looks(&mut held);
            // What it waits for may be later now.
            let due = held.engine.next_due().unwrap_or(due);
            if due > now {
                let time = Duration::from_millis(u64::try_from(due.saturating_sub(now)).unwrap_or(0)).min(BEAT);
                held = self.0.bell.wait_timeout(held, time).unwrap_or_else(PoisonError::into_inner).0;
                continue;
            }
            let stops = self.drive(&mut held);
            drop(held);
            self.after(stops);
            held = self.held();
        }
        held.timed = false;
    }

    /// Looks again at what it waits for: another crew let go of a claim.
    pub fn poke(&self) {
        self.with(|_, _| ());
    }

    // ---- what is read of it ---------------------------------------------------------------------

    /// `snapshot()`.
    #[must_use]
    pub fn snapshot(&self) -> CrewSnapshot {
        self.held().engine.snapshot()
    }

    /// `entries`: its log so far.
    #[must_use]
    pub fn entries(&self) -> Vec<CrewEntry> {
        self.held().engine.entries().to_vec()
    }

    /// What `read` makes of its log so far.
    pub(super) fn reads<T>(&self, read: impl FnOnce(&[CrewEntry]) -> T) -> T {
        read(self.held().engine.entries())
    }

    /// `ended`: its run is over.
    #[must_use]
    pub fn is_over(&self) -> bool {
        self.held().engine.is_over()
    }

    /// `limited`: the budget's words once it is spent.
    #[must_use]
    pub fn limited(&self) -> Option<String> {
        self.held().engine.limited().map(str::to_string)
    }

    /// `shownUsed()`: the share of its budget used now.
    #[must_use]
    pub fn shown_used(&self) -> Option<f64> {
        self.held().engine.shown_used(self.0.clock.now())
    }

    // ---- starting, waiting for and stopping tasks ---------------------------------------------------

    /// `spawn(…)`. Whoever asks may have been stopped as it waited here, by its own `stop`: it starts nothing. It is looked at
    /// where a Stop of the crew has to wait, so that one finds what was begun before it.
    pub fn spawn(&self, ask: Spawn<'_>, stop: Option<&Stop>) -> Spawned {
        self.with(|engine, now| {
            if stop.is_some_and(Stop::stopped) {
                let why = format!("{} was stopped. Nothing more is started.", ask.parent);
                return Spawned { task: None, refused: Some(why) };
            }
            engine.spawn(ask, now)
        })
    }

    /// `resume(task, role)`: why not, or none.
    pub fn resume(&self, task: &str, role: Option<&AgentRole>) -> Option<String> {
        self.with(|engine, now| engine.resume(task, role, now))
    }

    /// `cancel(ids)`: how many were still running.
    pub fn cancel(&self, ids: &[String]) -> usize {
        self.with(|engine, _| engine.cancel(ids))
    }

    /// `cancelAll()`.
    pub fn cancel_all(&self) -> usize {
        self.with(|engine, _| engine.cancel_all())
    }

    /// `close()`: its clock stopped for good.
    pub fn close(&self) {
        self.with(|engine, _| engine.close());
    }

    /// `wait(ids, all, timeoutMs, waiter)`, ended by `stop`: for the conversation's own run or a task of the crew's, whose
    /// messages it marks read, or for the app, which is no `waiter`.
    ///
    /// # Errors
    ///
    /// Whoever waits was stopped.
    pub fn wait(
        &self,
        ids: &[String],
        all: bool,
        timeout_ms: i64,
        waiter: Option<&str>,
        stop: &Stop,
    ) -> Result<Vec<TaskView>, Stopped> {
        self.waited(ids, (all, timeout_ms), waiter, Who::Root(stop))
    }

    fn waited(
        &self,
        ids: &[String],
        (all, timeout_ms): (bool, i64),
        waiter: Option<&str>,
        who: Who<'_>,
    ) -> Result<Vec<TaskView>, Stopped> {
        match self.with(|engine, now| engine.wait(ids, all, timeout_ms, waiter, now)) {
            // One stopped as it asks hears that, though what it asks for ended by the same stop.
            Waiting::Over(views) => {
                if Self::goes_on(&self.held(), who) {
                    Ok(views)
                } else {
                    Err(Stopped)
                }
            }
            Waiting::Wait(call) => self.until(call, who, |held| held.waited.remove(&call)),
        }
    }

    /// Whether who asks has not been stopped.
    fn goes_on(held: &Held, who: Who<'_>) -> bool {
        match who {
            Who::Root(stop) => !stop.stopped(),
            Who::Task(task) => held.engine.goes_on(task),
        }
    }

    /// Waits until `has` something, or who waits is stopped.
    fn until<R>(&self, call: Call, who: Who<'_>, mut has: impl FnMut(&mut Held) -> Option<R>) -> Result<R, Stopped> {
        // The conversation's stop is told under the crew's lock, so that none falls between a look and a wait.
        let _also = match who {
            Who::Root(stop) => {
                let crew = self.clone();
                Some(stop.also(move || {
                    let _held = crew.held();
                    crew.0.bell.notify_all();
                }))
            }
            Who::Task(_) => None,
        };
        let mut held = self.held();
        loop {
            // One stopped hears that first, though what it waited for ended by the same stop.
            if !Self::goes_on(&held, who) {
                drop(held);
                self.with(|engine, now| engine.give_up(call, now));
                let _ = has(&mut self.held());
                return Err(Stopped);
            }
            if let Some(found) = has(&mut held) {
                return Ok(found);
            }
            held = self.0.bell.wait(held).unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// What a call's gate comes to: none to go on, or the budget's words.
    fn through(&self, gate: Gate, who: Who<'_>) -> Result<Option<String>, Stopped> {
        match gate {
            Gate::Go => Ok(None),
            Gate::Refused(why) => Ok(Some(why)),
            Gate::Stopped => Err(Stopped),
            Gate::Wait(call) => self.until(call, who, |held| held.gone.remove(&call)),
        }
    }

    // ---- the root -------------------------------------------------------------------------------

    /// `rootBusy()`.
    pub fn root_busy(&self) {
        self.with(CrewEngine::root_busy);
    }

    /// `rootDone(why)`.
    pub fn root_done(&self, why: Option<&str>) {
        self.with(|engine, now| engine.root_done(why, now));
    }

    /// It was taken up again, its root cut off in its answer or done with it.
    pub fn taken_up(&self, cut_off: bool) {
        self.with(|engine, now| engine.taken_up(cut_off, now));
    }

    /// `rootSpent(u)`: it waits while the person is asked about the budget.
    ///
    /// # Errors
    ///
    /// The conversation was stopped meanwhile.
    pub fn root_spent(&self, spent: &Usage, stop: &Stop) -> Result<(), Stopped> {
        let gate = self.with(|engine, now| engine.root_spent(spent, now));
        self.through(gate, Who::Root(stop)).map(|_| ())
    }

    /// A model call of `from`'s that nobody took to its end ([`super::cut_calls`]).
    pub(super) fn cut_call(&self, from: &str, used: &Usage, words: &str) {
        let call = CutCall { from: from.to_string(), used: used.clone(), words: words.to_string() };
        self.with(|engine, now| engine.cut_call(call, now));
    }

    /// `beforeRootTool()`: the budget's words once it is spent, else none.
    ///
    /// # Errors
    ///
    /// The conversation was stopped meanwhile.
    pub fn before_root_tool(&self, stop: &Stop) -> Result<Option<String>, Stopped> {
        let gate = self.with(CrewEngine::before_root_tool);
        self.through(gate, Who::Root(stop))
    }

    // ---- notes, the tray and transcripts ------------------------------------------------------------

    /// `send(from, to, text)`: why not, or none when sent.
    pub fn send(&self, from: &str, to: &str, text: &str) -> Option<String> {
        self.with(|engine, now| engine.send(from, to, text, now))
    }

    /// The notes to `task` from `sender` that it has not read.
    #[must_use]
    pub fn unread_from(&self, task: &str, sender: &str) -> usize {
        let held = self.held();
        held.engine.unread_from(task, sender) + held.handing.get(task).map_or(0, |all| all.left_from(sender))
    }

    /// `inbox(task)`: its messages not yet read, marked read.
    pub fn inbox(&self, task: &str) -> Vec<CrewEntry> {
        self.with(|engine, _| engine.inbox(task))
    }

    /// What `task` was handed of the reports and messages for it, looked at or added to.
    pub(super) fn handing<R>(&self, task: &str, what: impl FnOnce(&mut Handing) -> R) -> R {
        what(self.held().handing.entry(task.to_string()).or_default())
    }

    /// `waiting(task, question)`: it waits on the person in the Questions tray.
    pub fn waiting(&self, task: &str, question: &str) {
        self.with(|engine, now| engine.waiting(task, question, now));
    }

    /// `answered(task, yes)`.
    pub fn answered(&self, task: &str, yes: bool) {
        self.with(|engine, now| engine.answered(task, yes, now));
    }

    /// `unresumable(task, why)`.
    pub fn unresumable(&self, task: &str, why: &str) {
        self.with(|engine, now| engine.unresumable(task, why, now));
    }
}

/// `CrewEngine.Work`: a task under way, as its own work sees it.
#[derive(Debug, Clone)]
pub struct Task {
    crew: Crew,
    /// What it is told as it begins.
    pub work: Work,
    /// Ends whatever it waits for.
    pub stop: Stop,
}

/// Says a task's end however its thread ends.
struct Ending {
    task: Task,
    outcome: Option<Result<Outcome, String>>,
}

impl Drop for Ending {
    fn drop(&mut self) {
        let id = self.task.work.task.as_str();
        let outcome = self.outcome.take();
        if outcome.is_none() && !thread::panicking() {
            // The thread never began: whoever tried says so, and holds the crew.
            return;
        }
        // Before it is told: taken up again from then on, it has a stop of its own.
        self.task.crew.held().tasks.remove(id);
        self.task.crew.with(|engine, now| {
            let end = match outcome {
                _ if !engine.goes_on(id) => End::Cancelled,
                Some(Ok(outcome)) => End::Outcome(outcome),
                Some(Err(why)) => End::Threw(why),
                None => End::Threw("The agent broke off in the app itself.".to_string()),
            };
            engine.ended(id, end, now);
        });
    }
}

impl Task {
    /// The crew it is of.
    #[must_use]
    pub fn crew(&self) -> &Crew {
        &self.crew
    }

    fn id(&self) -> &str {
        &self.work.task
    }

    fn on(on: bool) -> Result<(), Stopped> {
        if on { Ok(()) } else { Err(Stopped) }
    }

    /// `ensureActive()`.
    ///
    /// # Errors
    ///
    /// It was stopped, as for all that follow.
    pub fn goes_on(&self) -> Result<(), Stopped> {
        Self::on(self.crew.held().engine.goes_on(self.id()))
    }

    /// `limited`: the crew's budget is spent, and in what words.
    #[must_use]
    pub fn limited(&self) -> Option<String> {
        self.crew.limited()
    }

    /// `part(name)`: its work begins a part.
    ///
    /// # Errors
    ///
    /// It was stopped.
    pub fn part(&self, name: &str) -> Result<(), Stopped> {
        Self::on(self.crew.with(|engine, now| engine.part(self.id(), name, now)))
    }

    /// `progress(text)`.
    ///
    /// # Errors
    ///
    /// It was stopped.
    pub fn progress(&self, text: &str) -> Result<(), Stopped> {
        Self::on(self.crew.with(|engine, now| engine.progress(self.id(), text, now)))
    }

    /// `draft(text)`: what it has written so far.
    ///
    /// # Errors
    ///
    /// It was stopped.
    pub fn draft(&self, text: &str) -> Result<(), Stopped> {
        Self::on(self.crew.with(|engine, _| engine.draft(self.id(), text)))
    }

    /// `spent(u, served)`: one model call's use; it waits while the person is asked about the budget.
    ///
    /// # Errors
    ///
    /// It was stopped.
    pub fn spent(&self, spent: &Usage, served: &str) -> Result<(), Stopped> {
        let gate = self.crew.with(|engine, now| {
            // Called off as it was answered: it is paid for all the same.
            if !engine.goes_on(self.id()) {
                let call = CutCall { from: self.id().to_string(), used: spent.clone(), words: String::new() };
                engine.cut_call(call, now);
                return Gate::Stopped;
            }
            engine.spent(self.id(), spent, served, now)
        });
        self.crew.through(gate, Who::Task(self.id())).map(|_| ())
    }

    /// `called(signature)`: whether it has called the very same thing three times running.
    #[must_use]
    pub fn called(&self, signature: &str) -> bool {
        self.crew.with(|engine, now| engine.called(self.id(), signature, now))
    }

    /// `tool { … }`: `run` as one tool call. It waits while the person is asked about the budget, and is not run once that is
    /// spent; the watchdog never takes the task for stalled while it runs.
    ///
    /// # Errors
    ///
    /// The budget's words, as Kotlin throws them; or that it was stopped.
    pub fn tool<R>(&self, run: impl FnOnce() -> R) -> Result<R, Thrown> {
        struct Busy<'a>(&'a Task);
        impl Drop for Busy<'_> {
            fn drop(&mut self) {
                self.0.crew.with(|engine, now| engine.tool_done(self.0.id(), now));
            }
        }
        let gate = self.crew.with(|engine, now| engine.tool(self.id(), now));
        match self.crew.through(gate, Who::Task(self.id())) {
            Ok(None) => {
                let _busy = Busy(self);
                Ok(run())
            }
            Ok(Some(why)) => Err(Thrown { message: Some(why), kind: "IllegalStateException".to_string() }),
            Err(Stopped) => Err(Thrown {
                message: Some("The agent was stopped.".to_string()),
                kind: "CancellationException".to_string(),
            }),
        }
    }

    /// `transcriptFull()`.
    pub fn transcript_full(&self) {
        self.crew.with(|engine, now| engine.transcript_full(self.id(), now));
    }

    /// `unread()`: how many of its messages it has not read.
    #[must_use]
    pub fn unread(&self) -> usize {
        let held = self.crew.held();
        held.engine.unread(self.id()) + held.handing.get(self.id()).map_or(0, Handing::left)
    }

    /// `inbox()`: them, marked read.
    #[must_use]
    pub fn inbox(&self) -> Vec<CrewEntry> {
        self.crew.inbox(self.id())
    }

    /// `wait(ids, …, waiter = task)`: for tasks it started.
    ///
    /// # Errors
    ///
    /// It was stopped.
    pub fn wait(&self, ids: &[String], all: bool, timeout_ms: i64) -> Result<Vec<TaskView>, Stopped> {
        self.crew.waited(ids, (all, timeout_ms), Some(self.id()), Who::Task(self.id()))
    }
}
