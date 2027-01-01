//! `core/ai/AgentLoop.kt`: the loop every agent harness is. Ask the model; if it asked for tools, run them, hand back
//! every result in one turn, and ask again; stop when it answers without one, or after its cap of rounds. A backend that
//! runs its own loop (a command-line app) is a single round.
//!
//! The model and the app's tools are seams ([`ModelBackend`], [`ToolRunner`]), and so are the clock and the wait
//! before a retry ([`AgentLoop::now`], [`AgentLoop::sleep`]). Kotlin's flow becomes a sink: every event is pushed to
//! `emit`, which answers [`ControlFlow::Break`] when the person's Stop cancels the run there, exactly where Kotlin's
//! collector would have cancelled it. Calls of one round that may run [`AgentLoop::together`] are handed over
//! as one ([`ToolRunner::run_together`]): whoever can run them at once does, and their results stand in their order.
//!
//! Parity lane: `ai-loop`.

use std::collections::{BTreeSet, HashMap};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use super::chat::{ChatTurn, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use super::compaction;
use super::kept_numbers;
use super::queued::{self, Queued};
use super::tool_spec::ToolSpec;
use super::wire::provider_trouble;

/// `TurnRequest`: what one call to a model is asked.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnRequest {
    /// The instructions, frozen for the session.
    pub system: String,
    /// Every turn so far, the new user turn last.
    pub history: Vec<ChatTurn>,
    /// The tools offered.
    pub tools: Vec<ToolSpec>,
    /// The model's id, as the provider names it; empty for its default.
    pub model: String,
    /// The effort, where the provider has one; empty for its default.
    pub effort: String,
    /// The provider's own session to carry on, when it keeps the history itself.
    pub resume: Option<String>,
    /// Whether the provider may run the web on its own side.
    pub server_web: bool,
    /// The most turns a command-line app may take inside its own loop.
    pub max_turns: Option<i32>,
    /// Anthropic's advisor model to offer, the same on every request of a conversation.
    pub advisor: Option<String>,
}

impl TurnRequest {
    /// `TurnRequest(system, history, tools)`, the rest at their defaults.
    #[must_use]
    pub fn new(system: &str, history: Vec<ChatTurn>, tools: Vec<ToolSpec>) -> Self {
        Self {
            system: system.to_string(),
            history,
            tools,
            model: String::new(),
            effort: String::new(),
            resume: None,
            server_web: false,
            max_turns: None,
            advisor: None,
        }
    }
}

/// `BackendEvent`: what a backend reports while it answers.
#[derive(Debug, Clone, PartialEq)]
pub enum BackendEvent {
    /// Words as they arrive.
    TextDelta(String),
    /// The model's thinking as it arrives.
    ReasoningDelta(String),
    /// A tool the provider ran itself, or one of ours it called through the app's server.
    ToolSeen {
        /// The tool.
        name: String,
        /// Its line.
        summary: String,
    },
    /// A line of progress that is not the answer.
    Status(String),
    /// The provider's session, when it keeps one.
    Session(String),
    /// The provider, about to be said to have failed, asks for this many seconds before it is asked again.
    AsksToWait(i64),
    /// The provider has begun, and says what it has cost so far: only so that one cut off is counted by it (LATER 39). The last one
    /// told stands, and what ends the call says it all again.
    Begun(Usage),
    /// The answer is complete.
    Finished {
        /// Why it stopped.
        stop: StopReason,
        /// The assistant's turn to append, or none when the provider kept it.
        turn: Option<ChatTurn>,
        /// What it spent, when it says.
        usage: Option<Usage>,
        /// Its words, when the provider kept the turn.
        text: String,
        /// The model the provider says answered.
        served: String,
    },
    /// A plan's command-line app says whether an API key pays for what it runs, and not the plan.
    PaidByKey(bool),
    /// Words the person queued, taken in by a backend that runs its own loop.
    Delivered(ChatTurn),
    /// An app with a loop of its own has begun on what it was sent so far, the queued words too, but for this many of the last
    /// it was handed: it is never sent again.
    Taken(usize),
    /// What a run that then failed had used, where it says: spent all the same.
    Spent(Usage),
    /// What then failed had begun on an answer, its thinking or a call among it: it is paid for, and never asked again by itself.
    Lost {
        /// What the provider told of its cost.
        usage: Option<Usage>,
        /// Whether that is the whole of it, or only so far.
        whole: bool,
    },
    /// It could not answer.
    Failed {
        /// Why.
        message: String,
        /// The login or key is the problem.
        auth: bool,
        /// Worth trying again.
        retryable: bool,
    },
}

/// What a backend's or a tool's throw said: `t.message ?: t::class.simpleName`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thrown {
    /// Its message, when it has one.
    pub message: Option<String>,
    /// Its class's simple name.
    pub kind: String,
}

/// The budget an answer is given under, where it has one: how many of its calls were refused because that is spent, and whether the answer was
/// ended for it. Told so once, a model has one more round to write in; one that asks for tools again in it is asked no more.
#[derive(Debug, Clone, Default)]
pub struct Spent {
    refused: Arc<AtomicUsize>,
    ended: Arc<AtomicBool>,
    /// Why, each once, in the words the model is told.
    why: Arc<Mutex<BTreeSet<String>>>,
}

impl Spent {
    /// A call was refused for it, in words that hold `why`.
    pub fn refuse(&self, why: &str) {
        self.why.lock().unwrap_or_else(PoisonError::into_inner).insert(why.to_string());
        self.refused.fetch_add(1, Ordering::SeqCst);
    }

    /// Whether `answer`, what a program with a loop of its own says that a tool answered, is such a refusal.
    #[must_use]
    pub fn says(&self, answer: &str) -> bool {
        let all = self.why.lock().unwrap_or_else(PoisonError::into_inner);
        all.iter().any(|why| !why.is_empty() && answer.contains(why.as_str()))
    }

    /// How many were.
    #[must_use]
    pub fn refused(&self) -> usize {
        self.refused.load(Ordering::SeqCst)
    }

    /// The answer ends for it.
    pub fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
    }

    /// Whether it did.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::SeqCst)
    }
}

/// `ModelBackend`: a way to reach a model.
pub trait ModelBackend {
    /// `runsOwnLoop`: a command-line app that calls the tools itself.
    fn runs_own_loop(&self) -> bool;

    /// `takesQueueMidRun`: whether words the person queued reach the model before the run ends.
    fn takes_queue_mid_run(&self) -> bool {
        !self.runs_own_loop()
    }

    /// Its answers are held to `spent` from now on, where it runs its own loop. Every other's rounds are this loop's own to count.
    fn held_to(&mut self, _spent: &Spent) {}

    /// `turn(request)`: the answer's events, each pushed to `emit` as it comes; when `emit` answers
    /// [`ControlFlow::Break`] the run was stopped there, and the backend stops too and answers it. `inbox` is the
    /// request's queue (`TurnRequest.inbox`), handed only to a backend that runs its own loop and takes words mid-run.
    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()>;

    /// [`turn`](Self::turn), the run's own tools handed to it as well: a backend whose loop is its own may be asked for them while it
    /// works, where they are this run's alone and not the app's. Nobody else needs them, and by itself none is run.
    fn turn_with(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        _tools: &mut dyn ToolRunner,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.turn(request, inbox, emit)
    }
}

impl<B: ModelBackend + ?Sized> ModelBackend for &mut B {
    fn runs_own_loop(&self) -> bool {
        (**self).runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        (**self).takes_queue_mid_run()
    }

    fn held_to(&mut self, spent: &Spent) {
        (**self).held_to(spent);
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        (**self).turn(request, inbox, emit)
    }

    fn turn_with(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        tools: &mut dyn ToolRunner,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        (**self).turn_with(request, inbox, tools, emit)
    }
}

impl<B: ModelBackend + ?Sized> ModelBackend for Box<B> {
    fn runs_own_loop(&self) -> bool {
        (**self).runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        (**self).takes_queue_mid_run()
    }

    fn held_to(&mut self, spent: &Spent) {
        (**self).held_to(spent);
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        (**self).turn(request, inbox, emit)
    }

    fn turn_with(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        tools: &mut dyn ToolRunner,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        (**self).turn_with(request, inbox, tools, emit)
    }
}

/// `ToolRunner`: runs one of the app's tools; a failure is what it threw.
pub trait ToolRunner {
    /// `run(call)`.
    ///
    /// # Errors
    ///
    /// The tool threw.
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown>;

    /// Calls of one round that may run at once, each one's answer in its place: here one after another.
    fn run_together(&mut self, calls: &[ToolUse]) -> Vec<Result<ToolResult, Thrown>> {
        calls.iter().map(|call| self.run(call)).collect()
    }
}

/// `AgentEvent`: what the chat hears while Ai answers.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// Words.
    Text(String),
    /// Thinking.
    Reasoning(String),
    /// Progress.
    Status(String),
    /// Something the person should still read once the answer is done.
    Notice(String),
    /// The provider's session.
    Session(String),
    /// A turn is final and belongs in the history.
    Appended(ChatTurn),
    /// The round is asked again after a stumble.
    Retrying,
    /// What the person said so far has been taken up, but for this many of their last messages.
    Taken(usize),
    /// A tool is being run.
    ToolRunning(ToolUse),
    /// A tool has run, and this is what it said.
    ToolDone(ToolResult),
    /// A tool the command-line app ran or called.
    ToolSeen {
        /// The tool.
        name: String,
        /// Its line.
        summary: String,
    },
    /// One call to the model is done.
    Round {
        /// What it read and wrote.
        usage: Usage,
        /// False when the numbers are a whole run's.
        measured: bool,
        /// The model the provider said answered.
        served: String,
    },
    /// The run is over.
    Done {
        /// Why.
        stop: StopReason,
        /// What the run spent.
        usage: Usage,
        /// Stopped at its cap of rounds.
        out_of_steps: bool,
        /// The model the provider last said answered.
        served: String,
    },
    /// It failed.
    Failed {
        /// Why.
        message: String,
        /// The login or key.
        auth: bool,
        /// Worth trying again later.
        retryable: bool,
    },
}

/// `AgentLoop.MAX_STEPS`.
pub const MAX_STEPS: usize = 24;
/// `AgentLoop.PRUNE_AT`: past this share of the window old tool results are shortened.
pub const PRUNE_AT: f64 = 0.8;
/// `AgentLoop.PRUNE_KEEP`: the newest turns kept whole.
pub const PRUNE_KEEP: usize = 6;
/// `AgentLoop.TOGETHER`: the most calls of one round run at the same time.
pub const TOGETHER: usize = 4;
/// `AgentLoop.CUT_ANSWER`.
pub const CUT_ANSWER: &str = "The answer was cut off, at the model's length limit or by the connection: it is not complete. Say \u{201c}go on\u{201d} for the rest.";
/// `AgentLoop.CUT_CALLS`.
pub const CUT_CALLS: &str = "The answer was cut off at the model's length limit while asking for tools: they were not run. Say \u{201c}go on\u{201d} to try again.";

/// A backend's finished answer: why it stopped, its turn, its usage, its words and the model said to answer.
type Answered = (StopReason, Option<ChatTurn>, Option<Usage>, String, String);

/// `AgentLoop`: the loop's settings and seams.
#[allow(clippy::type_complexity)]
pub struct AgentLoop {
    /// `maxSteps`.
    pub max_steps: usize,
    /// `now`: the clock, epoch ms.
    pub now: Box<dyn FnMut() -> i64>,
    /// `retryDelays`: the waits before trying a failed call again that may work.
    pub retry_delays: Vec<i64>,
    /// `delay`: Kotlin's wait, a seam.
    pub sleep: Box<dyn FnMut(i64)>,
    /// `budget`: the model's window in tokens; 0 never shortens.
    pub budget: i32,
    /// `together`: calls of one round that may run beside their neighbours.
    pub together: Box<dyn Fn(&ToolUse) -> bool>,
    /// `inbox`: what the person queued while the run works, taken as read; none takes nothing.
    pub inbox: Option<Box<dyn FnMut() -> Vec<Queued>>>,
    /// `resultCap`: any one tool result's characters before it joins the history.
    pub result_cap: usize,
    /// `pruneAt`.
    pub prune_at: f64,
    /// `pruneKeep`.
    pub prune_keep: usize,
    /// `pruneTo`.
    pub prune_to: usize,
    /// `shorten`: the history edited before each round, the harness lab's alone.
    pub shorten: Option<Box<dyn FnMut(Vec<ChatTurn>) -> Vec<ChatTurn>>>,
    /// The budget it runs under; none where it has none, and it is Kotlin's loop then, call for call.
    pub spent: Option<Spent>,
}

impl Default for AgentLoop {
    fn default() -> Self {
        Self {
            max_steps: MAX_STEPS,
            now: Box::new(|| 0),
            retry_delays: vec![1_000, 4_000],
            sleep: Box::new(|_| {}),
            budget: 0,
            together: Box::new(|_| false),
            inbox: None,
            result_cap: compaction::RESULT_CAP,
            prune_at: PRUNE_AT,
            prune_keep: PRUNE_KEEP,
            prune_to: compaction::PRUNED,
            shorten: None,
            spent: None,
        }
    }
}

impl AgentLoop {
    /// `run(request)`: the run's events, pushed to `emit`; it answers [`ControlFlow::Break`] when `emit` stopped it.
    #[allow(clippy::too_many_lines)]
    pub fn run(
        &mut self,
        backend: &mut dyn ModelBackend,
        tools: &mut dyn ToolRunner,
        request: &TurnRequest,
        emit: &mut dyn FnMut(AgentEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let mut history = request.history.clone();
        let mut usage = Usage::default();
        let mut served = String::new();
        let own_loop = backend.runs_own_loop();
        let handed = own_loop && backend.takes_queue_mid_run();
        let mut resume = request.resume.clone();
        let mut pruned = false;
        // Its last round was told that the budget is spent.
        let mut told = false;
        for step in 0..self.max_steps {
            // A long run of tools grows the history fast; old results are the first to go.
            if let Some(shorten) = self.shorten.as_mut() {
                history = shorten(history);
            }
            if self.budget > 0
                && !own_loop
                && f64::from(compaction::estimate(&request.system, &history, &request.tools))
                    > f64::from(self.budget) * self.prune_at
            {
                let shorter = compaction::prune(&history, self.prune_keep, self.prune_to);
                if shorter != history {
                    history = shorter;
                    if !pruned {
                        emit(AgentEvent::Notice(
                            "Old tool results were shortened to fit the model's memory.".to_string(),
                        ))?;
                    }
                    pruned = true;
                }
            }
            let mut finished: Option<Answered>;
            let mut failed: Option<(String, bool, bool)>;
            let mut attempt = 0;
            let mut overflow_retried = false;
            loop {
                finished = None;
                failed = None;
                let mut said = false;
                let mut asks = 0;
                let (mut lost, mut uncounted) = (false, None);
                let asked = TurnRequest { history: history.clone(), resume: resume.clone(), ..request.clone() };
                let mut inbox = if handed { self.inbox.as_deref_mut() } else { None };
                let inbox: Option<&mut dyn FnMut() -> Vec<Queued>> = match inbox.as_mut() {
                    Some(f) => Some(&mut **f),
                    None => None,
                };
                backend.turn_with(&asked, inbox, tools, &mut |event| match event {
                    BackendEvent::TextDelta(text) => {
                        said = true;
                        emit(AgentEvent::Text(text))
                    }
                    BackendEvent::ReasoningDelta(text) => emit(AgentEvent::Reasoning(text)),
                    BackendEvent::Status(text) => emit(AgentEvent::Status(text)),
                    BackendEvent::ToolSeen { name, summary } => emit(AgentEvent::ToolSeen { name, summary }),
                    BackendEvent::Session(id) => {
                        resume = Some(id.clone());
                        emit(AgentEvent::Session(id))
                    }
                    BackendEvent::AsksToWait(seconds) => {
                        asks = seconds;
                        ControlFlow::Continue(())
                    }
                    BackendEvent::Finished { stop, turn, usage, text, served } => {
                        finished = Some((stop, turn, usage, text, served));
                        ControlFlow::Continue(())
                    }
                    BackendEvent::Failed { message, auth, retryable } => {
                        failed = Some((message, auth, retryable));
                        ControlFlow::Continue(())
                    }
                    BackendEvent::Begun(_) | BackendEvent::PaidByKey(_) => ControlFlow::Continue(()),
                    BackendEvent::Taken(left) => emit(AgentEvent::Taken(left)),
                    BackendEvent::Lost { usage: None, .. } => {
                        (lost, uncounted) = (true, Some(provider_trouble::UNCOUNTED));
                        ControlFlow::Continue(())
                    }
                    BackendEvent::Spent(ref used) | BackendEvent::Lost { usage: Some(ref used), .. } => {
                        if let BackendEvent::Lost { whole, .. } = event {
                            (lost, uncounted) = (true, (!whole).then_some(provider_trouble::COUNTED_IN_PART));
                        }
                        usage = usage.plus(used);
                        let measured = !own_loop;
                        emit(AgentEvent::Round { usage: used.clone(), measured, served: String::new() })
                    }
                    BackendEvent::Delivered(turn) => {
                        history.push(turn.clone());
                        emit(AgentEvent::Appended(turn))
                    }
                })?;
                let Some((message, _, retryable)) = failed.as_mut() else { break };
                // Too long: the history, shortened hard, once, and only if it really got shorter.
                if !overflow_retried && !said && !lost && !own_loop && compaction::overflowed(message) {
                    let shorter = compaction::prune(&history, 2, 300);
                    overflow_retried = true;
                    if shorter != history {
                        history = shorter;
                        emit(AgentEvent::Notice(
                            "The conversation was too long for the model; old tool results were shortened.".to_string(),
                        ))?;
                        continue;
                    }
                }
                // A busy or broken moment on the provider's side: try again, but never after words went out, nor after thinking
                // or a call that is paid for.
                // An app with a loop of its own has run its tools already: asked again, it would run them again.
                // One that says for how long is waited for (B1175), unless that is too long to be left waiting without a word.
                if *retryable
                    && !said
                    && !lost
                    && !own_loop
                    && attempt < self.retry_delays.len()
                    && asks <= provider_trouble::PATIENCE
                {
                    let own = self.retry_delays[attempt];
                    let pause = own.max(asks * 1_000);
                    emit(AgentEvent::Retrying)?;
                    emit(AgentEvent::Status(if pause == own {
                        "The provider stumbled; trying again\u{2026}".to_string()
                    } else {
                        format!("The provider asks to wait {asks} seconds; then it is asked again\u{2026}")
                    }))?;
                    (self.sleep)(pause);
                    attempt += 1;
                    continue;
                }
                // What a person can do about it: a wait the provider named, or a conversation it cannot read.
                let advice = if *retryable && asks > provider_trouble::PATIENCE {
                    Some(provider_trouble::asks(asks))
                } else {
                    let long = !own_loop && compaction::overflowed(message);
                    long.then(|| provider_trouble::TOO_LONG.to_string())
                };
                for more in advice.iter().map(String::as_str).chain(uncounted) {
                    let said = crate::kotlin::trim_end(message);
                    *message = format!("{}. {more}", said.strip_suffix('.').unwrap_or(said));
                }
                break;
            }
            if let Some((message, auth, retryable)) = failed {
                emit(AgentEvent::Failed { message, auth, retryable })?;
                return ControlFlow::Continue(());
            }
            let Some((stop, turn, round, text, said_served)) = finished else {
                emit(AgentEvent::Failed {
                    message: "The model stopped without an answer.".to_string(),
                    auth: false,
                    retryable: false,
                })?;
                return ControlFlow::Continue(());
            };
            if !crate::kotlin::is_blank(&said_served) {
                served.clone_from(&said_served);
            }
            if let Some(round) = round {
                usage = usage.plus(&round);
                emit(AgentEvent::Round { usage: round, measured: !own_loop, served: said_served.clone() })?;
            }
            let turn =
                turn.or_else(|| (!crate::kotlin::is_blank(&text)).then(|| ChatTurn::assistant(&text, (self.now)())));
            // What no document could hold is kept as text, and its call is told so and not run (B1097).
            let (turn, refused) = turn.map_or_else(Default::default, writable);
            if let Some(turn) = &turn {
                history.push(turn.clone());
                emit(AgentEvent::Appended(turn.clone()))?;
            }
            // Told that its budget is spent it had this round to write in, and asks for more: nothing is sent after it.
            if let Some(spent) = self.spent.as_ref().filter(|_| told && !own_loop) {
                let calls = turn.as_ref().is_some_and(|t| !t.tool_uses().is_empty());
                if stop == StopReason::Paused || stop == StopReason::ToolUse && calls {
                    spent.end();
                    emit(AgentEvent::Done { stop, usage, out_of_steps: false, served })?;
                    return ControlFlow::Continue(());
                }
            }
            // Paused mid-way through the provider's own tools: sent back as it is, it carries on.
            if stop == StopReason::Paused && !own_loop {
                continue;
            }
            let calls: Vec<ToolUse> =
                turn.as_ref().map(|t| t.tool_uses().into_iter().cloned().collect()).unwrap_or_default();
            // Cut off, at the model's length limit or by the connection: said, so a cut answer never passes for a whole one.
            if stop == StopReason::MaxTokens && !own_loop {
                emit(AgentEvent::Notice(if calls.is_empty() { CUT_ANSWER } else { CUT_CALLS }.to_string()))?;
            }
            // Refused after it began: what came before that is there, and does not pass for the whole of it.
            let began = |t: &ChatTurn| {
                let said = t.text();
                !crate::kotlin::is_blank(&said) && said != provider_trouble::REFUSED
            };
            if stop == StopReason::Refusal && !own_loop && turn.as_ref().is_some_and(began) {
                emit(AgentEvent::Notice(provider_trouble::REFUSED_MIDWAY.to_string()))?;
            }
            // An app with a loop of its own came to the turns it was given: out of steps, as this loop's own end is.
            if own_loop && stop == StopReason::MaxTokens {
                let rounds = request.max_turns.map_or_else(|| self.max_steps.to_string(), |n| n.to_string());
                emit(AgentEvent::Notice(format!(
                    "Stopped after {rounds} rounds of tools. Say \u{201c}go on\u{201d} to continue."
                )))?;
                emit(AgentEvent::Done { stop, usage, out_of_steps: true, served })?;
                return ControlFlow::Continue(());
            }
            // Nothing at all, to the person's own words: said, or the question seems never to have been heard (B1172).
            let silent = turn.as_ref().is_none_or(|t| crate::kotlin::is_blank(&t.text()));
            if step == 0 && !own_loop && stop == StopReason::End && calls.is_empty() && silent {
                emit(AgentEvent::Notice(provider_trouble::NOTHING.to_string()))?;
            }
            if own_loop || stop != StopReason::ToolUse || calls.is_empty() {
                emit(AgentEvent::Done { stop, usage, out_of_steps: false, served })?;
                return ControlFlow::Continue(());
            }
            // One after another, on purpose: tools change the one deck on screen, in the order the model wrote them.
            let mut results: Vec<ToolResult> = Vec::with_capacity(calls.len());
            let refusals = self.spent.as_ref().map_or(0, Spent::refused);
            for batch in self.batches(&calls, &refused) {
                for call in &batch {
                    emit(AgentEvent::ToolRunning(call.clone()))?;
                }
                let done = match batch.as_slice() {
                    [call] if refused.contains_key(&call.id) => {
                        let mut told = ToolResult::new(&call.id, &call.name, &refused[&call.id]);
                        told.is_error = true;
                        vec![Ok(told)]
                    }
                    [call] => vec![tools.run(call)],
                    calls => tools.run_together(calls),
                };
                for result in batch.iter().zip(done).map(|(call, done)| self.held(call, done)) {
                    emit(AgentEvent::ToolDone(result.clone()))?;
                    results.push(result);
                }
            }
            told = self.spent.as_ref().is_some_and(|spent| spent.refused() > refusals);
            // Every result in one turn, the pictures a result brings after them, and words the person queued while
            // the tools ran on the last result.
            let words = self.inbox.as_mut().map(|inbox| inbox()).unwrap_or_default();
            let pictures: Vec<Part> =
                results.iter().flat_map(|r| r.pictures.iter().cloned().map(Part::Image)).collect();
            let mut parts: Vec<Part> = queued::on_results(results, &words).into_iter().map(Part::ToolResult).collect();
            parts.extend(pictures);
            let answer = ChatTurn::new(Role::User, parts, (self.now)());
            history.push(answer.clone());
            emit(AgentEvent::Appended(answer))?;
        }
        emit(AgentEvent::Notice(format!(
            "Stopped after {} rounds of tools. Say \u{201c}go on\u{201d} to continue.",
            self.max_steps
        )))?;
        emit(AgentEvent::Done { stop: StopReason::MaxTokens, usage, out_of_steps: true, served })
    }

    /// `runOne(call)`'s end: one call's result held to the cap and its failure said, never thrown.
    fn held(&self, call: &ToolUse, done: Result<ToolResult, Thrown>) -> ToolResult {
        match done {
            Ok(mut r) => {
                // No one result may crowd out the conversation: head and tail kept.
                if crate::kotlin::length(&r.content) > self.result_cap {
                    r.content = compaction::cut(&r.content, self.result_cap);
                }
                r
            }
            Err(t) => {
                let why = t.message.unwrap_or(t.kind);
                let mut r =
                    ToolResult::new(&call.id, &call.name, &format!("The app failed running {}: {why}", call.name));
                r.is_error = true;
                r
            }
        }
    }

    /// `batches(calls)`: the calls in order, cut into runs, a call that must run alone on its own.
    fn batches(&self, calls: &[ToolUse], refused: &HashMap<String, String>) -> Vec<Vec<ToolUse>> {
        let together = |call: &ToolUse| (self.together)(call) && !refused.contains_key(&call.id);
        let mut out: Vec<Vec<ToolUse>> = Vec::new();
        for call in calls {
            match out.last_mut() {
                Some(last) if together(call) && last.len() < TOGETHER && last.last().is_some_and(together) => {
                    last.push(call.clone());
                }
                _ => out.push(vec![call.clone()]),
            }
        }
        out
    }
}

/// `turn` with every number of its calls that no document can hold as text, and what each such call is told, by its id.
fn writable(mut turn: ChatTurn) -> (Option<ChatTurn>, HashMap<String, String>) {
    let mut refused = HashMap::new();
    turn.extra = turn.extra.as_ref().map(kept_numbers::as_text);
    for part in &mut turn.parts {
        let Part::ToolUse(call) = part else { continue };
        call.extra = call.extra.as_ref().map(kept_numbers::as_text);
        if let Some(why) = kept_numbers::refusal(&call.input) {
            refused.insert(call.id.clone(), why);
            call.input = kept_numbers::as_text(&call.input);
        }
    }
    (Some(turn), refused)
}

const NOT_RUN: &str = "Not run: the answer ended before it ran.";
const STOPPED: &str = "Stopped by the person before it ran.";
const BY_STOP: &str = "Interrupted while it ran, by the person's Stop";

/// `AgentLoop.endedThere(r)`: whether `r` is what a call was told whose answer the model or the person ended: nothing broke off, and
/// there is no rest.
#[must_use]
pub fn ended_there(r: &ToolResult) -> bool {
    ended_by_hand(r) || r.is_error && r.content == NOT_RUN
}

/// The same, by the person's Stop alone.
#[must_use]
pub fn ended_by_hand(r: &ToolResult) -> bool {
    r.is_error && (r.content == STOPPED || r.content.starts_with(BY_STOP))
}

/// `AgentLoop.unanswered(call, ran, running, stopped)`: what a call that never got its result is told.
#[must_use]
pub fn unanswered(call: &ToolUse, ran: Option<&ToolResult>, running: bool, stopped: bool) -> ToolResult {
    if let Some(ran) = ran {
        return ran.clone();
    }
    let content = if running {
        format!(
            "{}: some of its effect may have happened. Check the app's state before doing it again.",
            if stopped { BY_STOP } else { "Interrupted while it ran" }
        )
    } else if stopped {
        STOPPED.to_string()
    } else {
        NOT_RUN.to_string()
    };
    let mut r = ToolResult::new(&call.id, &call.name, &content);
    r.is_error = true;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::chat::SESSION_JSON;
    use crate::json;
    use crate::kotlinx;

    /// A provider's own fields go back to it, and into the saved conversation: such a number in them is kept as text too.
    #[test]
    fn a_provider_s_own_field_with_a_number_no_document_holds_is_kept_as_text() {
        let extra = json::parse(r#"{"mark":-1e400}"#).expect("JSON").as_object().cloned();
        let call = ToolUse {
            id: "a".into(),
            name: "app_state".into(),
            input: json::Object::default(),
            extra: extra.clone(),
            extra_from: "made-up".into(),
        };
        let turn = ChatTurn { extra, ..ChatTurn::new(Role::Assistant, vec![Part::ToolUse(call)], 1) };
        assert!(kotlinx::encode(&turn, &SESSION_JSON).is_err());
        let (kept, refused) = writable(turn);
        assert!(refused.is_empty(), "its call is run");
        let text = kotlinx::encode(&kept.expect("a turn"), &SESSION_JSON).expect("written");
        assert_eq!(text.matches(r#""mark":"-1e400""#).count(), 2);
    }

    /// A model that answers with `rounds`, one after another, and how often it was asked.
    struct Rounds(Vec<(StopReason, Vec<Part>)>, usize);

    impl ModelBackend for Rounds {
        fn runs_own_loop(&self) -> bool {
            false
        }

        fn turn(
            &mut self,
            _: &TurnRequest,
            _: Option<&mut dyn FnMut() -> Vec<Queued>>,
            emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
        ) -> ControlFlow<()> {
            let (stop, parts) = self.0[self.1].clone();
            self.1 += 1;
            let turn = Some(ChatTurn::new(Role::Assistant, parts, 1));
            emit(BackendEvent::Finished { stop, turn, usage: None, text: String::new(), served: String::new() })
        }
    }

    /// Tools that are refused for the budget from the call `from` on.
    struct Refuses(Spent, usize, usize);

    impl ToolRunner for Refuses {
        fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
            self.2 += 1;
            if self.2 >= self.1 {
                self.0.refuse("It is spent.");
            }
            Ok(ToolResult::new(&call.id, &call.name, "So."))
        }
    }

    fn calls(ids: &[&str]) -> (StopReason, Vec<Part>) {
        let call = |id: &&str| {
            let (id, name) = ((*id).to_string(), "app_state".to_string());
            Part::ToolUse(ToolUse { id, name, input: json::Object::default(), extra: None, extra_from: String::new() })
        };
        (StopReason::ToolUse, ids.iter().map(call).collect())
    }

    /// How often the model was asked, whether the answer was ended for its budget, and how many calls ran.
    fn asked(rounds: Vec<(StopReason, Vec<Part>)>, budget: bool, from: usize) -> (usize, bool, usize) {
        let (spent, mut model) = (Spent::default(), Rounds(rounds, 0));
        let mut tools = Refuses(spent.clone(), from, 0);
        let mut agent = AgentLoop { spent: budget.then(|| spent.clone()), max_steps: 6, ..AgentLoop::default() };
        let request = TurnRequest::new("", vec![ChatTurn::user("Go", None, 1, Vec::new())], Vec::new());
        let mut done = 0;
        let end = agent.run(&mut model, &mut tools, &request, &mut |event| {
            // Its budget is not its rounds: only the loop that came to the last of those is out of them.
            done += usize::from(matches!(event, AgentEvent::Done { out_of_steps, .. } if out_of_steps != budget));
            ControlFlow::Continue(())
        });
        assert_eq!((end, done), (ControlFlow::Continue(()), 1));
        (model.1, spent.ended(), tools.2)
    }

    /// Told that its budget is spent, a model has one round to write in: one that asks for tools again in it is asked no more, however many
    /// calls of the round before were refused. Without a budget the loop goes on as it always did.
    #[test]
    fn a_model_told_that_its_budget_is_spent_has_one_round_more() {
        let words = || (StopReason::End, vec![Part::of_text("What I have.")]);
        let asks = |n: usize| vec![calls(&["a", "b", "c"]); n];
        // Its first round goes through; one call of its second is refused, or all of them.
        assert_eq!(asked(asks(6), true, 6), (3, true, 6));
        assert_eq!(asked(asks(6), true, 4), (3, true, 6));
        // It writes in the round it has: that is its answer, and nothing cut it off.
        assert_eq!(asked([asks(2), vec![words()]].concat(), true, 4), (3, false, 6));
        // A round of the provider's own tools is a round as well.
        let paused = (StopReason::Paused, vec![Part::of_text("I look.")]);
        assert_eq!(asked([asks(1), vec![paused], asks(4)].concat(), true, 1), (2, true, 3));
        // Words that end as if they called, and calls cut off before they were whole, ask for nothing more.
        let (_, called) = calls(&["d"]);
        for last in [(StopReason::ToolUse, words().1), (StopReason::MaxTokens, called)] {
            assert_eq!(asked([asks(1), vec![last]].concat(), true, 1), (2, false, 3));
        }
        assert_eq!(asked(asks(6), false, 4), (6, false, 18));
    }
}
