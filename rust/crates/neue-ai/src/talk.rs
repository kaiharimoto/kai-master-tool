//! A conversation that runs (`AiRun.kt`, `AiQueue.kt` and `AiContext.kt`'s summary in `:neue`, without their look): a message
//! of the person's answered by a model that may call the app's tools, on a thread of its own, the conversation kept after
//! every change.
//!
//! - **It is stopped at once, whatever it is doing.** [`Talk::stop`] settles the conversation itself, from what was heard so
//!   far, and gives it back; the thread, wherever it waits, is told and says no more. So a stop never waits for a provider, a
//!   tool or a program.
//! - **What was sent stays as it was sent.** A conversation's instructions are frozen and its turns only added to; the oldest
//!   are folded into a summary past most of the model's window, and what a turn was sent with is never written again.
//! - **What the person queued** is taken between two steps, under the same lock a stop takes, so that nothing is taken after it.
//! - The model, the tools and what stands beside a summary are handed in, so each is tested against a made-up other.

use std::collections::{BTreeMap, VecDeque};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::ai::agent_loop::{
    self, AgentEvent, AgentLoop, BackendEvent, MAX_STEPS, ModelBackend, Spent, ToolRunner, TurnRequest,
};
use neue_core::ai::chat::{self, Activity, AiSession, ChatTurn, Part, Reasoning, Role, StopReason, ToolResult, Usage};
use neue_core::ai::cli::{self, CliWeb};
use neue_core::ai::course::study_chunks::{self, RetryKind};
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::crew::{crew_carry_on, study_claims, taint};
use neue_core::ai::providers::providers::{self, ConnectKind};
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::ai::vision::sight;
use neue_core::ai::wire::provider_trouble;
use neue_core::ai::{advisor, ai_tools, claude_tools, compaction, context_windows, providers::prices, tool_tiers};
use neue_core::duel::ai::strength;
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;

use crate::counted::{Calls, Counted};
use crate::crews::carry_on::Answered;
use crate::crews::running::Crews;
use crate::helper::Looking;
use crate::talks::Talks;
use crate::traces::{Traces, Tracing};

/// The messages the person sent while Ai works.
pub trait Inbox: Send + Sync {
    /// Those that may be read now, taken off the queue: from the front, up to the first with pictures. Called between two
    /// steps and never after [`Talk::stop`] has returned; it must not wait for whoever may be stopping.
    ///
    /// Whoever holds the queue keeps what it gave until an [`AgentEvent::Appended`] turn with queued words says that they
    /// stand in the conversation (Kotlin's `inFlight`): a command-line app may take seconds to say so, and a stop meanwhile
    /// gives them back to the person's box.
    fn take(&self) -> Vec<Queued>;

    /// Whether anything is on it that no step has told yet.
    fn waits(&self) -> bool {
        false
    }
}

/// What a conversation needs of the app beside its model and its tools.
pub trait Desk: Send {
    /// `standingContext(s)`: what of the turns a summary stands for must not leave with them (the deck's guide, the scope's
    /// notes), read afresh; empty when there is nothing.
    fn standing(&self, session: &AiSession) -> String;
}

/// What is asked of a conversation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Work {
    /// The person's message, the conversation's last turn, answered.
    #[default]
    Answer,
    /// The fact-check's correction asked for ([`crate::helper::kept`]). At the duel table it is a word to the player: it is
    /// offered only the tools that look and talk, and any other is refused though it be called (the red team's R11).
    Correction,
    /// `compactNow(focus)`: its start summarised now, all but the last few exchanges.
    Summary {
        /// What the summary must keep, in the person's words.
        focus: Option<String>,
    },
    /// `startFresh()`: all of it summed up, for a new conversation that holds that as its `summary` and this one's id as its
    /// `carried_from`; on the desk what this one read from outside the app is the new one's too (`CrewReviews.carry`), which
    /// whoever makes it sees to. It is told as [`Told::Summed`]; the conversation itself stays as it was, but for what the summary cost.
    Fresh,
}

/// How a conversation's run is begun.
pub struct Begin {
    /// The conversation as it stands.
    pub session: AiSession,
    /// The connection it runs on, to its end.
    pub connection: AiConnection,
    /// The settings as they stand now.
    pub prefs: AiPrefs,
    /// The model, its requests ended by [`Self::stop`].
    pub model: Box<dyn ModelBackend + Send>,
    /// Ends the model's requests and whatever the tools wait for.
    pub stop: Stop,
    /// Every tool there is; which are offered is worked out here.
    pub tools: Vec<ToolSpec>,
    /// What runs them. A stop waits for no tool, so one may still run when the next run begins: it holds the same
    /// [`Self::stop`], and looks at it before it changes anything.
    pub runner: Box<dyn ToolRunner + Send>,
    /// What stands beside a summary.
    pub desk: Box<dyn Desk>,
    /// What the person queues.
    pub inbox: Arc<dyn Inbox>,
    /// Called, from any thread, when [`Talk::next`] has something.
    pub wake: Arc<dyn Fn() + Send + Sync>,
    /// How strong Ai plays at the table (`DuelPrefs.aiStrength`).
    pub strength: String,
    /// The rounds a crew's profile gives its root, when the conversation has one.
    pub rounds: Option<usize>,
    /// What it is to do.
    pub work: Work,
    /// Whether it may send Claude at the desk a word: the panel's own run of a conversation Claude opened, and no other.
    pub tells_claude: bool,
}

/// Why a run ended short.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// In words, for the person.
    pub message: String,
    /// Whether the login or the key is what is wrong.
    pub auth: bool,
}

/// What a run tells, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    /// Something happened. An empty [`AgentEvent::Status`] says that the last one is over. A failure is not told here but at
    /// [`Told::Over`].
    Event(AgentEvent),
    /// The conversation, whole and kept, each time it changed.
    Session(Box<AiSession>),
    /// What a conversation asked for [`Work::Fresh`] comes to, none when it could not be summed up.
    Summed(Option<String>),
    /// The last of a run that was not stopped.
    Over {
        /// What went wrong, when something did.
        problem: Option<Problem>,
        /// It stopped at its cap of rounds.
        out_of_steps: bool,
    },
}

/// Where conversations are kept and their runs traced.
#[derive(Debug, Clone)]
pub struct Talker {
    talks: Talks,
    traces: Traces,
    crews: Option<Crews>,
    unsummed: Unsummed,
}

/// The conversations whose start a model would not sum up, each with that model and how many turns it had then: for as long as the app runs.
type Unsummed = Arc<Mutex<BTreeMap<String, (String, usize)>>>;

/// So many turns are said before such a model is asked for a summary again: each try is paid for.
const ASKED_AGAIN: usize = 6;

/// A run under way. Let go of, it is stopped.
pub struct Talk {
    shared: Arc<Shared>,
    stop: Stop,
    reads_queue: bool,
}

impl std::fmt::Debug for Talk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Talk").finish_non_exhaustive()
    }
}

struct Shared {
    talks: Talks,
    traces: Traces,
    crews: Option<Crews>,
    wake: Arc<dyn Fn() + Send + Sync>,
    inbox: Arc<dyn Inbox>,
    heard: Mutex<Heard>,
    /// Its calls to the model. Locked after what was heard, never before it.
    calls: Calls,
    unsummed: Unsummed,
}

/// What was heard of a run so far: enough to settle it at any moment.
#[allow(clippy::struct_excessive_bools)] // Each is asked alone.
struct Heard {
    session: AiSession,
    told: VecDeque<Told>,
    /// The words written since the last turn of Ai's.
    words: String,
    thought: String,
    seen: Vec<Activity>,
    /// What this round's tools answered, and the call that runs now.
    ran: Vec<ToolResult>,
    running: Option<String>,
    problem: Option<Problem>,
    /// What went wrong passes by itself, as a study judges it.
    passes: bool,
    out_of_steps: bool,
    over: bool,
    trace: Option<Tracing>,
    /// The connection that answers.
    on: Option<AiConnection>,
    /// It is a crew's root that answers.
    root: bool,
}

impl Talker {
    /// Conversations kept in `talks`, traced in `traces`.
    #[must_use]
    pub fn new(talks: Talks, traces: Traces) -> Self {
        Self { talks, traces, crews: None, unsummed: Unsummed::default() }
    }

    /// The same on a desk, where a conversation may have a crew: under a profile it is offered what that lets it reach and no
    /// more, what it spends is the crew's budget's, and once it has answered the supervisor cues it on or its crew's run is
    /// over. The person's Stop stops the crew too ([`Crews::stop`]), which whoever stops the conversation sees to.
    #[must_use]
    pub fn with_crews(mut self, crews: Crews) -> Self {
        self.crews = Some(crews);
        self
    }

    /// The conversations kept.
    #[must_use]
    pub fn talks(&self) -> &Talks {
        &self.talks
    }

    /// The runs traced.
    #[must_use]
    pub fn traces(&self) -> &Traces {
        &self.traces
    }

    /// `respond(start, connection)`: begins it.
    ///
    /// # Errors
    ///
    /// No thread could be begun.
    pub fn begin(&self, begin: Begin) -> Result<Talk, String> {
        self.talks.wakes(begin.wake.clone());
        // Before its thread begins: one stopped at once ends its crew's run as well.
        let root = matches!(begin.work, Work::Answer | Work::Correction);
        let root = self.crews.as_ref().filter(|_| root);
        if let Some(crews) = root {
            crews.root_begins(&begin.session.id);
        }
        let shared = Arc::new(Shared {
            talks: self.talks.clone(),
            traces: self.traces.clone(),
            crews: self.crews.clone(),
            wake: begin.wake.clone(),
            inbox: begin.inbox.clone(),
            heard: Mutex::new(Heard { root: root.is_some(), ..Heard::new(begin.session.clone()) }),
            calls: Calls::default(),
            unsummed: self.unsummed.clone(),
        });
        // As it was begun it is kept, so that the person's words are on the disk before anybody is asked.
        self.talks.save(&begin.session);
        let talk = Talk {
            shared: shared.clone(),
            stop: begin.stop.clone(),
            reads_queue: matches!(begin.work, Work::Answer | Work::Correction) && begin.model.takes_queue_mid_run(),
        };
        let running = Running { shared, stop: begin.stop.clone(), of_a_run: AtomicBool::new(false) };
        let run = thread::Builder::new().name("neue-ai-run".into()).spawn(move || running.all(begin));
        match run {
            Ok(_) => Ok(talk),
            Err(why) => Err(format!("Ai could not begin: {why}")),
        }
    }
}

impl Talk {
    /// What it has told since, the oldest first; none when there is nothing. It never waits.
    #[must_use]
    pub fn next(&self) -> Option<Told> {
        self.shared.heard().told.pop_front()
    }

    /// `queueMidRun`: whether what is queued is read at its next step; otherwise it is the next message.
    #[must_use]
    pub fn reads_queue(&self) -> bool {
        self.reads_queue
    }

    /// `stop()`: ends it now. The conversation as it is left, with the words so far and a result for every tool that was asked
    /// for; none when it was over already. [`Self::next`] gives nothing after it.
    pub fn stop(&self) -> Option<AiSession> {
        let left = {
            let mut heard = self.shared.heard();
            if heard.over {
                None
            } else {
                heard.told.clear();
                self.shared.settled(&mut heard, true);
                heard.told.clear();
                Some((heard.session.clone(), heard.ended(true)))
            }
        };
        self.stop.stop();
        left.map(|(session, root)| {
            self.shared.answered(&session, root);
            session
        })
    }

    /// The app closes: what was written is kept, as by [`Self::stop`]. The root of a swarm at work is left as an end by force leaves it: it is
    /// cut off, which is no Stop of the person's, and it is cued again as the app opens.
    pub fn leave(&self) -> Option<AiSession> {
        let left = {
            let mut heard = self.shared.heard();
            let swarm = |crews: &Crews| crews.budgeted(&heard.session.id).is_some();
            let cut = !heard.over && heard.root && self.shared.crews.as_ref().is_some_and(swarm);
            cut.then(|| {
                heard.over = true;
                heard.told.clear();
                if self.shared.counts_left(&mut heard) {
                    self.shared.talks.save(&heard.session);
                }
                if let Some(trace) = heard.trace.take() {
                    trace.end(true);
                }
                heard.session.clone()
            })
        };
        if left.is_none() {
            return self.stop();
        }
        self.stop.stop();
        left
    }
}

impl Talk {
    /// Changes the conversation under way (`clearToolResults`), as nobody else may: the run writes its own over any other.
    /// Its turns so far are kept as they were for the model, which is sent what it was sent. Whether it is still under way.
    pub fn change(&self, what: impl FnOnce(&mut AiSession)) -> bool {
        let changed = self.shared.on(|shared, heard| {
            what(&mut heard.session);
            shared.commit(heard);
        });
        changed.is_continue()
    }
}

impl Drop for Talk {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}

/// Said where a summary was cut off, refused or failed: the turns it was to stand for are all still sent.
const UNSUMMED: &str = "The start of the conversation could not be summarised whole, so it stays as it was.";

/// Why a night's page says an answer ended, where "in an error" would leave the person to find out what to do about it.
fn kind_of(problem: &Problem) -> Option<&'static str> {
    if problem.auth {
        return Some(crew_carry_on::LOCKED_OUT);
    }
    provider_trouble::says_no_credit(&problem.message).then_some(crew_carry_on::EMPTY)
}

impl Heard {
    /// How a crew's root ended its answer; none when it is no crew's.
    fn ended(&self, stopped: bool) -> Option<Answered> {
        self.root.then_some(Answered {
            out_of_steps: self.out_of_steps,
            stopped,
            failed: self.problem.is_some(),
            passes: self.passes,
            waits: false,
            error: self.problem.as_ref().and_then(kind_of),
        })
    }

    fn new(session: AiSession) -> Self {
        Self {
            session,
            told: VecDeque::new(),
            words: String::new(),
            thought: String::new(),
            seen: Vec::new(),
            ran: Vec::new(),
            running: None,
            problem: None,
            passes: false,
            out_of_steps: false,
            over: false,
            trace: None,
            on: None,
            root: false,
        }
    }
}

impl Shared {
    /// What the call under way used, or one whose use nobody took yet, put into the trace and into the conversation's own count; whether
    /// there was any. Never twice: [`Calls`] hands it out once.
    fn counts_left(&self, heard: &mut Heard) -> bool {
        let Some(left) = self.calls.left() else { return false };
        if let Some(trace) = &heard.trace {
            trace.cut(left.clone());
        }
        let costed = heard.session.usage.cost_usd.is_some();
        heard.session.usage = heard.session.usage.plus(&left.beside(costed));
        true
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Its end told to its crew, once nobody holds what was heard.
    fn answered(&self, session: &AiSession, root: Option<Answered>) {
        if let (Some(crews), Some(how)) = (&self.crews, root) {
            crews.root_answered(session, how);
        }
    }

    /// `commit(next)`: the conversation as it is now, kept and told.
    fn commit(&self, heard: &mut Heard) {
        self.talks.save(&heard.session);
        heard.told.push_back(Told::Session(Box::new(heard.session.clone())));
    }

    /// What a run that is not over does to what was heard; whether it goes on.
    fn on(&self, what: impl FnOnce(&Self, &mut Heard)) -> ControlFlow<()> {
        let mut heard = self.heard();
        if heard.over {
            return ControlFlow::Break(());
        }
        what(self, &mut heard);
        drop(heard);
        (self.wake)();
        ControlFlow::Continue(())
    }

    fn tell(&self, event: AgentEvent) -> ControlFlow<()> {
        self.on(|_, heard| heard.told.push_back(Told::Event(event)))
    }

    fn now(&self) -> i64 {
        self.traces.clock().now()
    }

    /// `finish(token, runSession)`: what was written is kept, and no tool call is left without its result: the real one for a
    /// call that ran, "interrupted" for the one running, "not run" for the rest. Once a run.
    fn settled(&self, heard: &mut Heard, stopped: bool) {
        let mut turns = Vec::new();
        let partial = kotlin::trim(&heard.words).to_string();
        if !partial.is_empty() {
            let mut parts: Vec<Part> = heard.seen.drain(..).map(Part::Activity).collect();
            parts.push(Part::of_text(&format!("{partial} \u{2026}")));
            let said = ChatTurn::new(Role::Assistant, parts, self.now());
            cli::answered(&mut heard.session.turns, said);
        }
        let last = heard.session.turns.last();
        let asked = last.filter(|t| t.role == Role::Assistant).map(|t| t.tool_uses()).unwrap_or_default();
        if !asked.is_empty() {
            let answered = asked.into_iter().map(|call| {
                let ran = heard.ran.iter().rev().find(|r| r.id == call.id);
                let running = heard.running.as_deref() == Some(call.id.as_str());
                Part::ToolResult(agent_loop::unanswered(call, ran, running, stopped))
            });
            let answered = ChatTurn::new(Role::User, answered.collect(), 0);
            turns.push(answered);
        }
        // One stopped before its first word is counted, and has nothing else to keep.
        let counted = self.counts_left(heard);
        if counted || !turns.is_empty() || !partial.is_empty() {
            heard.session.turns.extend(turns);
            self.commit(heard);
        }
        heard.over = true;
        if let Some(trace) = heard.trace.take() {
            trace.end(stopped);
        }
    }

    /// The loop's events, as `respond` collects them.
    fn event(&self, event: AgentEvent) -> ControlFlow<()> {
        self.on(|this, heard| {
            if let Some(trace) = &heard.trace {
                trace.event(&event);
            }
            let now = this.now();
            match &event {
                AgentEvent::Text(words) => heard.words += words,
                AgentEvent::Reasoning(thought) => heard.thought += thought,
                AgentEvent::Retrying => heard.thought.clear(),
                AgentEvent::Session(id) => {
                    heard.session.resume = Some(id.clone());
                    this.commit(heard);
                    return;
                }
                // Kept at once: a Stop, or the app's end, a moment later must find it so.
                AgentEvent::Taken(left) => {
                    cli::taken(&mut heard.session.turns, *left);
                    this.commit(heard);
                    return;
                }
                AgentEvent::ToolRunning(call) => heard.running = Some(call.id.clone()),
                AgentEvent::ToolDone(result) => {
                    heard.ran.push(result.clone());
                    heard.running = None;
                }
                AgentEvent::ToolSeen { name, summary } => {
                    heard.seen.push(Activity { name: name.clone(), summary: summary.clone(), is_error: false });
                }
                AgentEvent::Appended(turn) => {
                    if turn.is_tool_results() {
                        // A provider may give a later call an id it used before: its answer is not that one's.
                        heard.ran.clear();
                    }
                    let turn = heard.appended(turn.clone());
                    heard.told.push_back(Told::Event(AgentEvent::Appended(turn.clone())));
                    if turn.role == Role::Assistant {
                        cli::answered(&mut heard.session.turns, turn);
                    } else {
                        heard.session.turns.push(turn);
                    }
                    heard.session.updated_at = now;
                    this.commit(heard);
                    return;
                }
                AgentEvent::Round { usage, measured, .. } => {
                    // Counted as it is spent: a run stopped or failed used what it used (B460).
                    heard.session.usage = match &heard.on {
                        Some(on) => prices::with(&heard.session.usage, usage, on),
                        None => heard.session.usage.plus(usage),
                    };
                    if *measured {
                        heard.session.context = usage.window();
                    }
                    this.commit(heard);
                }
                AgentEvent::Done { out_of_steps, .. } => {
                    heard.out_of_steps = *out_of_steps;
                    this.commit(heard);
                }
                AgentEvent::Failed { message, auth, retryable } => {
                    heard.passes = study_chunks::kind(message, *auth, *retryable) == RetryKind::Wait;
                    // A model that cannot see, sent a picture, says so in its own words: said plainly.
                    let shown = heard.session.turns.iter().any(|t| !t.images().is_empty()) && sight::refused(message);
                    let message = if shown { sight::REFUSED.to_string() } else { message.clone() };
                    heard.problem = Some(Problem { message, auth: *auth });
                    return;
                }
                AgentEvent::Status(_) | AgentEvent::Notice(_) => {}
            }
            heard.told.push_back(Told::Event(event));
        })
    }
}

impl Heard {
    /// A turn as the conversation keeps it: what Ai thought, and what it did on the provider's side, before what it said.
    fn appended(&mut self, mut turn: ChatTurn) -> ChatTurn {
        let assistant = turn.role == Role::Assistant;
        if assistant {
            let thought = kotlin::trim(&self.thought).to_string();
            let mut parts = Vec::new();
            if !thought.is_empty() {
                parts.push(Part::Reasoning(Reasoning { text: thought }));
            }
            parts.extend(self.seen.iter().cloned().map(Part::Activity));
            parts.append(&mut turn.parts);
            turn.parts = parts;
            self.words.clear();
            self.thought.clear();
        }
        // The person's words a command-line app read meanwhile leave its lines for the answer they lead to.
        if assistant || turn.is_tool_results() {
            self.seen.clear();
        }
        turn
    }
}

/// `tuneCrew(start)`: a Fine Tuning self-study run as a crew, behind the person's switch: its conversation's crew holds it to
/// Study's profile for its deck, and each run holds the study's claims on the board, so that a sleep, an exam or a worker on
/// the deck never writes beside it. Let go of as it ends: this run's own claims, never a newer one's.
struct Studies(Crews, String);

impl Studies {
    fn begin(crews: &Crews, session: &AiSession, prefs: &AiPrefs) -> Result<Option<Self>, String> {
        static RUNS: AtomicU64 = AtomicU64::new(0);
        let deck = session.deck_id.as_deref().filter(|deck| !kotlin::is_blank(deck));
        let studies = prefs.study_as_crew && matches!(session.mode.as_str(), chat::MODE_STUDY | chat::MODE_PRINCIPLES);
        let Some(deck) = deck.filter(|_| studies) else { return Ok(None) };
        if crews.profile_of(&session.id).is_none() {
            crews.begin(&session.id, &study_claims::tune_profile(deck))?;
        }
        let run = RUNS.fetch_add(1, Ordering::Relaxed);
        let holder = format!("{}#{run}", study_claims::tune_holder(&session.id));
        crews.job_began(&holder);
        let held = Self(crews.clone(), holder);
        let mut board = crews.board().lock().unwrap_or_else(PoisonError::into_inner);
        let taken = board.look(&held.1, &study_claims::study(deck), &[]);
        drop(board);
        taken.map(|()| Some(held))
    }
}

impl Drop for Studies {
    fn drop(&mut self) {
        self.0.release(&self.1);
        self.0.job_ended(&self.1);
    }
}

/// The run's own thread. However it ends, what it was heard of is settled.
struct Running {
    shared: Arc<Shared>,
    stop: Stop,
    /// It answers for its crew's run, as it was when it began: what the person asks there once that is over is theirs, stopped or not.
    of_a_run: AtomicBool,
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut heard = self.shared.heard();
        if heard.over {
            return;
        }
        if thread::panicking() {
            let message = "Ai's answer broke off in the app itself. What was said so far is kept.".to_string();
            heard.problem = Some(Problem { message, auth: false });
        }
        self.shared.settled(&mut heard, false);
        // Said where it stays: at night nobody sees a word that passes.
        let ended = |crews: &Crews| crews.ended_for_budget(&heard.session.id);
        if heard.root && self.shared.crews.as_ref().is_some_and(ended) {
            let words = ChatTurn::user(&crew_carry_on::ended_there(), None, self.shared.now(), Vec::new());
            heard.session.turns.push(ChatTurn { by: crew_carry_on::BY.to_string(), ..words });
            self.shared.commit(&mut heard);
        }
        let (session, root) = (heard.session.clone(), heard.ended(false));
        let over = Told::Over { problem: heard.problem.take(), out_of_steps: heard.out_of_steps };
        drop(heard);
        // Before the window hears of it, which sends on at once what waits: an answer begun then is in the run, or after it (B1302).
        let waits = self.shared.inbox.waits();
        self.shared.answered(&session, root.map(|how| Answered { waits, ..how }));
        self.shared.heard().told.push_back(over);
        (self.shared.wake)();
    }
}

/// `windowOf(connection)`: how much its model can read, in tokens.
#[must_use]
pub fn window(connection: &AiConnection) -> i32 {
    let said = connection.window.filter(|w| *w > 0);
    let local = providers::by_id(Some(&connection.provider)).is_some_and(|p| p.kind == ConnectKind::Local);
    said.unwrap_or_else(|| context_windows::of(&connection.provider, &connection.model, local))
}

/// How hard a run thinks and how many rounds of tools it may take, by the conversation's mode (`respond`).
#[must_use]
pub fn pace(
    session: &AiSession,
    prefs: &AiPrefs,
    connection: &AiConnection,
    at_the_table: &str,
    rounds: Option<usize>,
) -> (String, usize) {
    let provider = providers::by_id(Some(&connection.provider));
    let intensity = TuneIntensity::of(Some(&prefs.tune_intensity));
    let mode = session.mode.as_str();
    let usual =
        if kotlin::is_blank(&prefs.effort) { provider.map_or("", |p| p.default_effort) } else { prefs.effort.as_str() };
    let effort = match mode {
        chat::MODE_STUDY | chat::MODE_PRINCIPLES | chat::MODE_REFACTOR | chat::MODE_WRITE | chat::MODE_SEMINAR => {
            intensity.effort()
        }
        chat::MODE_DUEL => strength::effort(at_the_table, provider.map_or(&[][..], |p| p.efforts), usual),
        _ => usual,
    };
    let many = |n: i32| usize::try_from(n).unwrap_or(0);
    let steps = match mode {
        chat::MODE_STUDY | chat::MODE_PRINCIPLES | chat::MODE_REFACTOR => many(intensity.steps()),
        // A book, or an hour's seminar, is many parts, each read up on first.
        chat::MODE_WRITE | chat::MODE_SEMINAR => many(intensity.steps()) * 2,
        chat::MODE_TUNE | chat::MODE_PROFILE => many(intensity.questions()) * 3 + 8,
        chat::MODE_WORLD => MAX_STEPS * 2,
        chat::MODE_EFFECTS => MAX_STEPS * 3,
        chat::MODE_DUEL => strength::steps(at_the_table, MAX_STEPS),
        _ => rounds.unwrap_or(MAX_STEPS),
    };
    // A matchup learned with the deck is a second study in the same run: half as many rounds again.
    let matchup = match mode {
        _ if session.against_id.is_none() || !chat::DECK_MODES.contains(&mode) => 0,
        chat::MODE_TUNE => many(intensity.questions()) * 2,
        _ => many(intensity.steps()) / 2,
    };
    (effort.to_string(), steps + matchup)
}

/// The tools a conversation of `mode` is offered: what its mode closes and what the person turned off left out, and Ai's word to
/// Claude but where the run `tells_claude`.
#[must_use]
pub fn offered(
    tools: &[ToolSpec],
    mode: &str,
    prefs: &AiPrefs,
    connection: &AiConnection,
    tells_claude: bool,
) -> Vec<ToolSpec> {
    let claudes = if tells_claude { Vec::new() } else { claude_tools::names() };
    let named = |names: &[String], spec: &ToolSpec| names.contains(&spec.name);
    let open: Vec<ToolSpec> = if mode == chat::MODE_DUEL {
        // At the table, the table's alone: the rest cost every round thousands of tokens.
        let table = ai_tools::duel();
        tools.iter().filter(|t| named(&table, t) && !named(&claudes, t)).cloned().collect()
    } else {
        let barred = ai_tools::barred_in(mode);
        tools.iter().filter(|t| !named(&barred, t) && !named(&claudes, t)).cloned().collect()
    };
    tool_tiers::offered(&open, prefs, Some(connection)).into_iter().cloned().collect()
}

/// The rounds the profile of `conversation`'s crew gives its root: for a run that counts them.
fn of_its_profile(crews: Option<&Crews>, conversation: &str, profile: Option<&RunProfile>) -> Option<usize> {
    let counted = |crews: &Crews| crews.budgeted(conversation).is_some_and(|crew| crew.limited().is_none());
    let profile = profile.filter(|_| crews.is_some_and(counted))?;
    Some(usize::try_from(profile.sanitised().root_rounds()).unwrap_or(0))
}

impl Running {
    fn all(self, begin: Begin) {
        // Whether it was stopped is known by its end: nothing is told after a stop.
        let _ = match begin.work.clone() {
            Work::Answer | Work::Correction => self.answer(begin),
            Work::Summary { focus } => self.compact(begin, focus.as_deref()),
            Work::Fresh => self.fresh(begin),
        };
    }

    /// `respond(…)`'s job.
    fn answer(&self, begin: Begin) -> ControlFlow<()> {
        let Begin {
            session,
            connection,
            prefs,
            mut model,
            tools,
            mut runner,
            desk,
            strength,
            rounds,
            work,
            tells_claude,
            ..
        } = begin;
        // A correction at the table looks and talks: it moves, peeks and watches nothing.
        let words_only = work == Work::Correction && session.mode == chat::MODE_DUEL;
        let budget = if model.runs_own_loop() { 0 } else { window(&connection) };
        let crews = self.shared.crews.clone();
        let _studies = match crews.as_ref().map(|crews| Studies::begin(crews, &session, &prefs)) {
            Some(Err(why)) => {
                let message = format!("The study waits: {why}.");
                return self.shared.on(|_, heard| heard.problem = Some(Problem { message, auth: false }));
            }
            Some(Ok(studies)) => studies,
            None => None,
        };
        let profile = crews.as_ref().and_then(|crews| crews.profile_of(&session.id));
        if let Some(crews) = &crews {
            self.is_busy(crews, &session.id);
        }
        let rounds = of_its_profile(crews.as_ref(), &session.id, profile.as_ref()).or(rounds);
        let (effort, steps) = pace(&session, &prefs, &connection, &strength, rounds);
        if budget > 0 {
            let mut model = self.counted(&mut *model, (crews.as_ref(), &session.id, &connection));
            self.summarised(&connection, &mut model, &*desk, &tools, budget, None)?;
        }
        // Set once: the same advisor on every later request of the conversation.
        let answered = session.turns.iter().any(|t| t.role == Role::Assistant);
        let priced = |m: &str| prices::of_connection(&connection.provider, connection.base_url.as_deref(), m).is_some();
        let advisor = advisor::offer(
            (&connection.provider, &connection.model),
            &connection.advisor,
            session.advisor.as_deref(),
            &session.mode,
            answered,
            &priced,
        );
        if advisor.is_some() && advisor != session.advisor {
            self.shared.on(|shared, heard| {
                heard.session.advisor.clone_from(&advisor);
                shared.commit(heard);
            })?;
        }
        let ready = self.shared.heard().session.clone();
        let words = ai_tools::duel_words();
        let mut open = offered(&tools, &session.mode, &prefs, &connection, tells_claude);
        open.retain(|t| !words_only || words.contains(&t.name));
        // A crew's root is offered what its profile lets it reach: nothing outward where that tier is off, nothing that brings
        // outside words in where it reads from inside alone. The host refuses the rest besides.
        open.retain(|t| profile.as_ref().is_none_or(|p| p.offers_outward(t, &prefs, Some(&connection))));
        let mut request = TurnRequest::new(&ready.system, self.shared.talks.hydrated(ready.sent()), open);
        request.model.clone_from(&connection.model);
        request.effort = effort;
        request.resume = ready.resume;
        request.server_web = profile.as_ref().map_or_else(
            || tool_tiers::server_web(&prefs, Some(&connection)),
            |profile| profile.server_web(&prefs, Some(&connection)),
        );
        request.advisor = advisor;

        // A model that searches by itself says nothing of it: its crew's root is marked from its start, as an agent is.
        if let Some(crews) = crews.as_ref().filter(|_| CliWeb::by_itself(&connection.model)) {
            let web = [taint::PROVIDER_WEB.to_string()];
            self.marked(crews.reviews().outside().taint(&session.id, ROOT, &web))?;
        }

        let mode = if session.mode.is_empty() { chat::MODE_CHAT } else { &session.mode };
        self.traced(mode, &session.id, &connection)?;
        let clock = self.shared.traces.clock();
        let (inbox, waits) = (self.shared.clone(), self.stop.clone());
        let spent = crews.as_ref().and_then(|crews| crews.holds_to_budget(&session.id));
        let mut agent = AgentLoop {
            spent: spent.inspect(|spent| model.held_to(spent)),
            max_steps: steps,
            now: Box::new(move || clock.now()),
            sleep: Box::new(move |ms| {
                // One stopped meanwhile finds it out at its next word.
                let _ = waits.wait(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
            }),
            budget,
            inbox: Some(Box::new(move || {
                let heard = inbox.heard();
                if heard.over { Vec::new() } else { inbox.inbox.take() }
            })),
            ..AgentLoop::default()
        };
        let mut counted = self.counted(&mut *model, (crews.as_ref(), &session.id, &connection));
        let mut model = Unstopped { model: &mut counted, shared: &self.shared };
        let root = (crews.as_ref(), session.id.as_str(), &connection);
        let mut emit = |event| self.root_event(root, event);
        if words_only {
            let refusal = |_: &str| {
                "A correction is a word to the player: it moves, peeks and watches nothing on the table.".into()
            };
            let mut runner = Looking { runner: &mut *runner, open: words, refusal: &refusal, heard: &mut |_, _| {} };
            return agent.run(&mut model, &mut runner, &request, &mut emit);
        }
        agent.run(&mut model, &mut *runner, &request, &mut emit)
    }

    /// `model`, its calls counted for the crew it is the root of though the run is stopped under them.
    fn counted<'a>(
        &'a self,
        model: &'a mut dyn ModelBackend,
        (crews, session, connection): (Option<&'a Crews>, &'a str, &'a AiConnection),
    ) -> Counted<'a, &'a mut dyn ModelBackend> {
        let counted = Counted::new(model, connection, self.shared.traces.clock(), self.shared.calls.clone());
        let counted = counted.telling(|| {
            // Stopped, it is counted already.
            let _ = self.shared.on(|shared, heard| {
                if shared.counts_left(heard) {
                    shared.commit(heard);
                }
            });
        });
        let Some(crews) = crews else { return counted };
        counted.for_a_crew(move |used, words| self.root_cut(crews, session, used, words))
    }

    /// It begins to answer: working time on its crew's clock, and for its run where that goes on.
    fn is_busy(&self, crews: &Crews, session: &str) {
        crews.root_busy(session);
        self.of_a_run.store(crews.of_a_run(session), Ordering::SeqCst);
    }

    /// A call nobody took to its end, in the log of the crew whose run it was asked for, over by now or not.
    fn root_cut(&self, crews: &Crews, session: &str, used: &Usage, words: &str) {
        if self.of_a_run.load(Ordering::SeqCst) {
            crews.root_cut(session, used, words);
        }
    }

    /// An event of a conversation's own run, with what its crew hears of it.
    fn root_event(
        &self,
        (crews, session, connection): (Option<&Crews>, &str, &AiConnection),
        event: AgentEvent,
    ) -> ControlFlow<()> {
        let Some(crews) = crews else { return self.shared.event(event) };
        let mut spent = None;
        match &event {
            // The provider's own web, or a command-line app's own reach, never passes through the app: the root that ran it is
            // tainted by it, as an agent offered the provider's web is from its start.
            AgentEvent::ToolSeen { name, summary } => {
                self.marked(crews.reviews().outside().provider_ran(session, ROOT, name, summary))?;
            }
            AgentEvent::Round { usage, .. } => spent = Some(usage.clone()),
            _ => {}
        }
        if self.shared.event(event).is_break() {
            // Stopped in the moment it was answered: it is paid for all the same.
            if let Some(spent) = spent {
                self.root_cut(crews, session, &crate::crews::running::priced(&spent, connection), "");
            }
            return ControlFlow::Break(());
        }
        // It spends from its crew's budget, read before its next tool: here, never on a thread of its own.
        match spent.map(|spent| crews.root_spent(session, &spent, connection, &self.stop)) {
            Some(Err(_)) => ControlFlow::Break(()),
            _ => ControlFlow::Continue(()),
        }
    }

    /// What its root read from outside is written down; where it could not be, what it writes after would be taken for its own,
    /// so it goes no further.
    fn marked(&self, done: Result<(), String>) -> ControlFlow<()> {
        let Err(why) = done else { return ControlFlow::Continue(()) };
        let message = format!("What it read from outside could not be written down. {why}");
        self.shared.event(AgentEvent::Failed { message, auth: false, retryable: true })?;
        ControlFlow::Break(())
    }

    fn traced(&self, mode: &str, session: &str, connection: &AiConnection) -> ControlFlow<()> {
        let trace = self.shared.traces.begin(mode, session, connection).of(&self.shared.calls);
        self.shared.on(|_, heard| (heard.trace, heard.on) = (Some(trace), Some(connection.clone())))
    }

    /// `startFresh()`'s job. A command-line app keeps its own history, which nothing here can sum up.
    fn fresh(&self, begin: Begin) -> ControlFlow<()> {
        let Begin { session, connection, mut model, .. } = begin;
        let summary = if model.runs_own_loop() || session.turns.is_empty() {
            None
        } else {
            let from = usize::try_from(session.summarized).unwrap_or(0);
            {
                let mut model = self.counted(&mut *model, (None, &session.id, &connection));
                self.summary(&session, &connection, &mut model, (from, session.turns.len()), None, false)?
            }
        };
        self.shared.on(|_, heard| heard.told.push_back(Told::Summed(summary)))
    }

    /// `compactNow(focus)`'s job.
    fn compact(&self, begin: Begin, focus: Option<&str>) -> ControlFlow<()> {
        let Begin { session, connection, mut model, tools, desk, .. } = begin;
        if model.runs_own_loop() {
            let provider = providers::by_id(Some(&connection.provider)).map_or("The command-line app", |p| p.label);
            return self
                .shared
                .tell(AgentEvent::Notice(format!("{provider} keeps its own history and compacts it itself.")));
        }
        let mut model = self.counted(&mut *model, (None, &session.id, &connection));
        let keep = Some(focus.unwrap_or_default());
        let unmade = self.summarised(&connection, &mut model, &*desk, &tools, window(&connection), keep)?;
        let summarised = self.shared.heard().session.summarized;
        self.shared.tell(AgentEvent::Notice(if summarised > session.summarized {
            format!("The start of the conversation was summarised: {summarised} messages in a few paragraphs.")
        } else if unmade {
            UNSUMMED.to_string()
        } else {
            "There was not enough to summarise yet.".to_string()
        }))
    }

    /// `summarizedIfLong(…)`: the conversation's oldest turns folded into a summary the model writes, once they no longer fit;
    /// or now, with `forced`: what the person asked that it keep, if anything. Whether one was asked for and did not come whole.
    fn summarised(
        &self,
        connection: &AiConnection,
        model: &mut dyn ModelBackend,
        desk: &dyn Desk,
        tools: &[ToolSpec],
        budget: i32,
        forced: Option<&str>,
    ) -> ControlFlow<(), bool> {
        let session = self.shared.heard().session.clone();
        let sent = session.sent();
        // What the provider counted last, and the newest turns since, where there is a count.
        let used = if session.context > 0 {
            let newest = &sent[sent.len().saturating_sub(2)..];
            i32::try_from(session.context).unwrap_or(i32::MAX).saturating_add(compaction::estimate("", newest, &[]))
        } else {
            compaction::estimate(&session.system, &sent, tools)
        };
        if forced.is_none() && f64::from(used) <= f64::from(budget) * compaction::SUMMARIZE_AT {
            return ControlFlow::Continue(false);
        }
        // As `toInt()` cuts it: a window is far within an `Int`.
        let most = (f64::from(budget) * 0.3) as i32;
        let keep = if forced.is_some() { most.min(used / 4) } else { most };
        // What the turns take of it: the instructions and the tools are as long after a summary as before. Where the turns fit in what one would
        // leave of them nothing is gained, and a small window lost all but the last of them at every message.
        let fixed = compaction::estimate(&session.system, &[], tools);
        let turns = compaction::estimate("", &sent, &[]).max(used.saturating_sub(fixed));
        if forced.is_none() && turns <= most {
            return ControlFlow::Continue(false);
        }
        // Beside them even what a summary leaves is past that share: it leaves less then, so that it stands for a while and is not made again
        // with the next message.
        let beside = f64::from(fixed.saturating_add(most)) > f64::from(budget) * compaction::SUMMARIZE_AT;
        let keep = if forced.is_none() && beside { keep / 2 } else { keep };
        let from = usize::try_from(session.summarized).unwrap_or(0);
        let asked = self.shared.unsummed.lock().unwrap_or_else(PoisonError::into_inner).get(&session.id).cloned();
        let lately = |(model, turns): (String, usize)| {
            model == connection.model && session.turns.len() < turns.saturating_add(ASKED_AGAIN)
        };
        if forced.is_none() && asked.is_some_and(lately) {
            return ControlFlow::Continue(false);
        }
        let Some(cut) = compaction::cut_at(&session.turns, keep, from).filter(|cut| *cut > from) else {
            return ControlFlow::Continue(false);
        };
        let Some(summary) = self.summary(&session, connection, model, (from, cut), forced, forced.is_none())? else {
            if forced.is_none() {
                self.shared.tell(AgentEvent::Notice(UNSUMMED.to_string()))?;
            }
            return ControlFlow::Continue(true);
        };
        let standing = desk.standing(&session);
        self.shared.on(|shared, heard| {
            heard.session.summary = summary + &standing;
            heard.session.summarized = i32::try_from(cut).unwrap_or(i32::MAX);
            heard.session.context = 0;
            shared.commit(heard);
        })?;
        ControlFlow::Continue(false)
    }

    /// `summarise(…)`: the turns `from..to` with what was summarised before, in the model's own words, a piece at a time with
    /// the summary carried along; none when a piece could not be, or was cut off or refused by the model, rather than one with a hole in it. As `root`, made inside the
    /// conversation's own answer, its crew's budget is spent by it as by a round (B443).
    fn summary(
        &self,
        session: &AiSession,
        connection: &AiConnection,
        model: &mut dyn ModelBackend,
        (from, to): (usize, usize),
        focus: Option<&str>,
        root: bool,
    ) -> ControlFlow<(), Option<String>> {
        const DOING: &str = "Summarising the start of this conversation to fit";
        let status = |words: String| self.shared.tell(AgentEvent::Status(words));
        status(DOING.to_string())?;
        let keep = focus.map(kotlin::trim).filter(|f| !f.is_empty());
        let keep = keep.map(|f| format!("\n\nThe person asked that the summary keep: {f}")).unwrap_or_default();
        let pieces = compaction::chunks(&session.turns[from.min(to)..to], compaction::TRANSCRIPT_MAX);
        let mut carried = kotlin::trim(&session.summary).to_string();
        for (n, piece) in pieces.iter().enumerate() {
            if pieces.len() > 1 {
                status(format!("{DOING} ({} of {})", n + 1, pieces.len()))?;
            }
            let earlier =
                if kotlin::is_blank(&carried) { String::new() } else { format!("Summary so far: {carried}\n\n") };
            let lines = compaction::transcript(piece, compaction::TRANSCRIPT_MAX);
            let ask =
                ChatTurn::user(&format!("{}{keep}\n\n{earlier}{lines}", compaction::SUMMARY_ASK), None, 0, Vec::new());
            let mut request = TurnRequest::new(&session.system, vec![ask], Vec::new());
            request.model.clone_from(&connection.model);
            request.effort = "low".to_string();
            // A run of its own in the traces: a summary costs time and tokens too.
            self.traced("compact", &session.id, connection)?;
            let (mut said, mut ended, mut spent) = (String::new(), None, None::<Usage>);
            let mut over = model.turn(&request, None, &mut |event| {
                // Told of before its answer, it is this one's to count, stopped in the same moment or not.
                if let BackendEvent::Spent(usage) | BackendEvent::Lost { usage: Some(usage), .. } = &event {
                    spent = Some(spent.take().unwrap_or_default().plus(usage));
                }
                self.shared.on(|shared, heard| {
                    if let Some(trace) = &heard.trace {
                        trace.turn_event(&event);
                    }
                    // One that was lost is paid for too.
                    let usage = match event {
                        BackendEvent::Finished { stop, turn, usage, text, .. } => {
                            ended = Some(stop);
                            said = turn.map(|t| t.text()).filter(|t| !kotlin::is_blank(t)).unwrap_or(text);
                            if let Some(usage) = &usage {
                                spent = Some(spent.take().unwrap_or_default().plus(usage));
                            }
                            usage
                        }
                        BackendEvent::Spent(usage) => Some(usage),
                        BackendEvent::Lost { usage, .. } => usage,
                        _ => None,
                    };
                    if let Some(usage) = usage {
                        heard.session.usage =
                            heard.session.usage.plus(&prices::beside(usage, &heard.session.usage, connection));
                        shared.commit(heard);
                    }
                })
            });
            if over.is_continue() {
                over = self.shared.on(|_, heard| {
                    if let Some(trace) = heard.trace.take() {
                        trace.end(false);
                    }
                });
            }
            let spent = spent.filter(|_| root).zip(self.shared.crews.as_ref());
            if over.is_break() {
                if let Some((spent, crews)) = spent {
                    self.root_cut(crews, &session.id, &crate::crews::running::priced(&spent, connection), "");
                }
                return over.map_continue(|()| None);
            }
            if let Some(Err(_)) =
                spent.map(|(spent, crews)| crews.root_spent(&session.id, &spent, connection, &self.stop))
            {
                return ControlFlow::Break(());
            }
            if ended != Some(StopReason::End) || kotlin::is_blank(&said) {
                // The model's own doing, where it answered at all: a line that broke down is asked again with the next message.
                if root && ended.is_some() {
                    let of = (connection.model.clone(), session.turns.len());
                    self.shared.unsummed.lock().unwrap_or_else(PoisonError::into_inner).insert(session.id.clone(), of);
                }
                status(String::new())?;
                return ControlFlow::Continue(None);
            }
            carried = kotlin::trim(&said).to_string();
        }
        status(String::new())?;
        ControlFlow::Continue(Some(carried).filter(|c| !c.is_empty()))
    }
}

/// A model that is not asked once the run was stopped, as in the wait before another try.
struct Unstopped<'a> {
    model: &'a mut dyn ModelBackend,
    shared: &'a Shared,
}

impl ModelBackend for Unstopped<'_> {
    fn runs_own_loop(&self) -> bool {
        self.model.runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.model.takes_queue_mid_run()
    }

    fn held_to(&mut self, spent: &Spent) {
        self.model.held_to(spent);
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        if self.shared.heard().over {
            return ControlFlow::Break(());
        }
        self.model.turn(request, inbox, emit)
    }
}
