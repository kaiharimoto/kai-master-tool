//! One agent of a crew at work (`Crews.run`): a model of its own, its role's tools as the person's tiers, its crew's profile
//! and its conversation's mode allow them, the loop, its report. What a role is not served it cannot call: the refusal is
//! here and in the tool server a command-line app is given, never in a prompt.
//!
//! - **Its transcript is on the disk before its calls run**: a turn that asks for tools is waited for, so that taken up again
//!   it never decides a call again that it already made. A call cut off half way is answered as interrupted.
//! - **What it read from outside** is written down as it is read, and with it what its starter had read.
//! - Its calls that only read run at once; the rest one after another, in the order the model wrote them.

use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::ai::agent_loop::{AgentEvent, AgentLoop, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{ChatTurn, Part, Role, ToolResult, ToolUse, Usage};
use neue_core::ai::cli::CliWeb;
use neue_core::ai::crew::agent_role::AgentRole;
use neue_core::ai::crew::claims;
use neue_core::ai::crew::crew_engine::Outcome;
use neue_core::ai::crew::crew_failure;
use neue_core::ai::crew::{assumptions, crew_fold, scope_targets, taint};
use neue_core::ai::held::{HeldBackend, held_now};
use neue_core::ai::memory::ai_memory;
use neue_core::ai::prompt::prompt_builder;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::tool_tiers::{self, OFF, ToolTier};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use super::cut_calls;
use super::hosted::{Stopped, Task};
use super::running::{Agent, Crews, folder, held, priced, runs_as_cli};
use crate::helper::{Ending, UNREPORTED, Unstopped};
use crate::mcp_desk;
use crate::talk::window;

/// What an agent is at as it calls what the app has no name for.
const NO_TOOL: &str = "A tool there is none of";

/// `CIRCLING`.
pub const CIRCLING: &str = "You have called this tool with this input three times running: your run ends here. Write your report now, with what you found.";
/// `ENDED`.
pub const ENDED: &str = "Your run has ended: write your report now, with no more tools.";
/// `REPORT_NOW`.
pub const REPORT_NOW: &str = "Write your report now, in a few lines, with what you found: no more tools.";
/// `INTERRUPTED`: what a call cut off by the app closing is answered with on resume.
pub const INTERRUPTED: &str =
    "This call was interrupted when the app closed; whether it took effect is unknown. Check before repeating it.";
/// `TRANSCRIPT`: a task's transcript in its folder.
pub const TRANSCRIPT: &str = "session.json";
/// The waits, in milliseconds, before an agent asks its provider again that is busy or out of reach, each about twice the last: the
/// first two as everybody's, and a quarter of an hour in all (LATER 41).
pub(super) const TRIES: [i64; 9] = [1_000, 4_000, 8_000, 16_000, 32_000, 64_000, 128_000, 256_000, 391_000];

/// What is said of an agent whose provider is asked again in so many milliseconds.
fn busy(ms: i64) -> String {
    let seconds = ms / 1_000;
    let time = if seconds < 90 { format!("{seconds} seconds") } else { format!("{} minutes", (seconds + 30) / 60) };
    format!("The provider is busy or out of reach: asked again in {time}")
}

const NO_REPORT: &str = "It ended without a report.";
/// `TRANSCRIPT_CAP`: past this many characters a transcript is no longer kept, and its task no longer resumable.
pub const TRANSCRIPT_CAP: usize = 2_000_000;

/// `TRANSCRIPT_JSON`.
const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// Told what a round of a model spent: whether the task still goes on. It waits while the person is asked about the budget.
pub type Told = Arc<dyn Fn(&Usage) -> bool + Send + Sync>;

/// Who a call is run for (`CrewRun`): an agent of a crew, or the app's own work as one's task.
#[derive(Clone)]
pub struct CrewRun {
    /// The conversation whose crew it is.
    pub crew: String,
    /// Its task.
    pub task: String,
    /// Its role.
    pub role: AgentRole,
    /// The mode of the conversation that started the crew: its bars hold for its agents too.
    pub mode: String,
    /// The connection its calls are judged on; none for a run that is no agent's.
    pub connection: Option<AiConnection>,
    /// Its own conversation so far.
    pub(super) heard: Arc<Mutex<Vec<ChatTurn>>>,
    /// Ends whatever a call of it waits for.
    pub stop: Stop,
    /// Where each model round's use is told, for a run that is the app's own task.
    pub spent: Option<Told>,
}

impl std::fmt::Debug for CrewRun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CrewRun").field("crew", &self.crew).field("task", &self.task).finish_non_exhaustive()
    }
}

impl CrewRun {
    /// `task` of `crew`, with nothing heard yet.
    #[must_use]
    pub fn new((crew, task): (&str, &str), role: &AgentRole, mode: &str, on: Option<AiConnection>, stop: Stop) -> Self {
        Self {
            crew: crew.to_string(),
            task: task.to_string(),
            role: role.clone(),
            mode: mode.to_string(),
            connection: on,
            heard: Arc::default(),
            stop,
            spent: None,
        }
    }

    /// `label`: how the person is told who asks.
    #[must_use]
    pub fn label(&self) -> String {
        format!("{}, a {}", self.task, self.role.name)
    }

    /// `evidence()`: its own conversation so far, which its numbers are judged against, never the panel's.
    #[must_use]
    pub fn evidence(&self) -> Vec<ChatTurn> {
        held(&self.heard).clone()
    }
}

/// `interrupted(turns)`: a transcript as the app left it, made whole: every call already answered stays answered, and one
/// with no answer is answered as interrupted.
#[must_use]
pub fn interrupted(mut turns: Vec<ChatTurn>) -> Vec<ChatTurn> {
    let Some(last) = turns.last().filter(|t| t.role == Role::Assistant) else { return turns };
    let answers: Vec<Part> = last
        .tool_uses()
        .iter()
        .map(|call| {
            let mut result = ToolResult::new(&call.id, &call.name, INTERRUPTED);
            result.is_error = true;
            Part::ToolResult(result)
        })
        .collect();
    if !answers.is_empty() {
        turns.push(ChatTurn::new(Role::User, answers, 0));
    }
    turns
}

/// `replaceFirstChar(Char::titlecase)`.
fn titled(name: &str) -> String {
    let mut all = name.chars();
    all.next().map_or_else(String::new, |first| first.to_uppercase().collect::<String>() + all.as_str())
}

fn stopped() -> Thrown {
    Thrown { message: Some("The agent was stopped.".to_string()), kind: "CancellationException".to_string() }
}

fn refused(call: &ToolUse, words: &str) -> ToolResult {
    let mut result = ToolResult::new(&call.id, &call.name, words);
    result.is_error = true;
    result
}

/// `drivesBrowser(name)`: whether it drives the study's browser: its own tools and the course's, which read through it.
#[must_use]
pub fn drives_browser(name: &str) -> bool {
    name.starts_with("browser_")
        || scope_targets::of(name, &Object::default(), None, None).is_some_and(|t| t == [scope_targets::COURSE])
}

/// What answers an agent's calls, from however many threads: its loop's, or its tool server's.
struct Answers {
    crews: Crews,
    task: Task,
    by: CrewRun,
    /// The tools it was offered.
    names: Vec<String>,
    /// It went round in circles: its run ends, said as a tool's answer.
    circled: AtomicBool,
}

impl Answers {
    /// `answer(call)`.
    fn answer(&self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let name = call.name.strip_prefix(taint::OURS).unwrap_or(&call.name);
        if self.circled.load(Ordering::SeqCst) {
            return Ok(refused(call, ENDED));
        }
        // The crew's budget is spent: no more tools, the report now. The engine refuses the tool besides.
        if let Some(limited) = self.task.limited() {
            return Ok(refused(call, &format!("{limited} {REPORT_NOW}")));
        }
        if self.task.called(&(name.to_string() + &json::to_text(&Element::Object(call.input.clone())))) {
            self.circled.store(true, Ordering::SeqCst);
            return Ok(refused(call, CIRCLING));
        }
        let known = self.names.iter().any(|open| open == name) || ai_tools::named(name).is_some();
        let at = if known { titled(&name.replace('_', " ")) } else { NO_TOOL.to_string() };
        self.task.progress(&at).map_err(|Stopped| stopped())?;
        // The study's browser is one thing, driven by one task at a time: a second waits its turn.
        if drives_browser(name) {
            let me = (self.by.crew.as_str(), self.by.task.as_str());
            self.crews.take(claims::BROWSER, me, &self.task.stop).map_err(|Stopped| stopped())?;
        }
        let mut result = if self.names.iter().any(|open| open == name) {
            self.task.tool(|| self.crews.0.app.run(call, &self.by))??
        } else {
            refused(call, &format!("{name} is not one of a {}'s tools here.", self.by.role.name))
        };
        result.content += &crew_fold::footer(self.task.unread());
        Ok(result)
    }
}

/// An agent's calls, answered where they are asked; those that only read, at once.
struct Answering(Arc<Answers>);

impl ToolRunner for Answering {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        self.0.answer(call)
    }

    fn run_together(&mut self, calls: &[ToolUse]) -> Vec<Result<ToolResult, Thrown>> {
        let broke = || Thrown { message: None, kind: "RuntimeException".to_string() };
        thread::scope(|scope| {
            let at_once: Vec<_> = calls.iter().map(|call| scope.spawn(|| self.0.answer(call))).collect();
            at_once.into_iter().map(|one| one.join().unwrap_or_else(|_| Err(broke()))).collect()
        })
    }
}

/// Whether a call only reads: an agent's reading changes nothing, so the order of it is no matter.
fn only_reads(call: &ToolUse) -> bool {
    ai_tools::named(&call.name).is_some_and(|spec| tool_tiers::tiers_of(spec, Some(&call.input)) == [ToolTier::Read])
}

/// What was heard of its run.
#[derive(Default)]
struct Came {
    report: String,
    failed: Option<String>,
    /// Why its last words are no whole report, where they are not.
    short: Option<&'static str>,
    /// The model its provider last said answered.
    served: String,
}

/// A task's name as a claim holder: unique across crews, since `t1` is in every one.
fn claimant((crew, task): (&str, &str)) -> String {
    format!("{crew}/{task}")
}

/// Lets go of what a task held, however it ends.
pub(super) struct Holding(Crews, String);

impl Holding {
    pub fn new(crews: &Crews, who: (&str, &str)) -> Self {
        Self(crews.clone(), claimant(who))
    }
}

impl Drop for Holding {
    fn drop(&mut self) {
        held(&self.0.0.claims).release_all(&self.1);
        self.0.0.claims_bell.notify_all();
    }
}

impl Crews {
    /// `claims.take(resource, claimant)`: until it holds it, or was stopped.
    pub(super) fn take(&self, resource: &str, who: (&str, &str), stop: &Stop) -> Result<(), Stopped> {
        let (shared, bell, me) = (&self.0, self.0.clone(), claimant(who));
        let _also = stop.also(move || {
            let _held = held(&bell.claims);
            bell.claims_bell.notify_all();
        });
        let mut all = held(&shared.claims);
        if all.take(resource, &me) {
            return Ok(());
        }
        while all.holder(resource) != Some(&me) {
            if stop.stopped() {
                all.give_up(resource, &me);
                return Err(Stopped);
            }
            all = shared.claims_bell.wait(all).unwrap_or_else(PoisonError::into_inner);
        }
        Ok(())
    }

    /// `claims.holder(BROWSER)`: the task that drives the study's browser now, as `<conversation>/<task>`.
    #[must_use]
    pub fn browser(&self) -> Option<String> {
        held(&self.0.claims).holder(claims::BROWSER).map(str::to_string)
    }

    /// Where `task`'s transcript is: its conversation as it stood after its latest turn, on this device only.
    fn transcript_file(conversation: &str, task: &str) -> String {
        format!("{}/{}/{TRANSCRIPT}", folder(conversation), ai_memory::safe_id(task))
    }

    /// `readTranscript(file)`: none when it cannot be read, or holds nothing.
    pub(super) fn transcript(&self, conversation: &str, task: &str) -> Option<Vec<ChatTurn>> {
        self.settle();
        self.left_at(conversation, task)
    }

    /// The same as it is on the disk now, for whoever may not wait for what is on its way there.
    pub(super) fn left_at(&self, conversation: &str, task: &str) -> Option<Vec<ChatTurn>> {
        let text = self.0.files.read(&Self::transcript_file(conversation, task))?;
        kotlinx::decode::<Vec<ChatTurn>>(&text, &JSON).ok().filter(|turns| !turns.is_empty())
    }

    /// `keep(w, file, turns, mine, durable)`: its transcript written after each turn; past the cap it is written no more, and
    /// the task is said to be no longer resumable: never cut short.
    ///
    /// # Errors
    ///
    /// One that is waited for could not be written: its calls must not run, or taken up again it would run them twice.
    fn keep(&self, task: &Task, file: &str, turns: &[ChatTurn], era: u64, durable: bool) -> Result<(), String> {
        let shared = &self.0;
        if shared.era.load(Ordering::SeqCst) != era || held(&shared.full).contains(file) || shared.is_gone(file) {
            return Ok(());
        }
        let text = kotlinx::encode(&turns.to_vec(), &JSON).map_err(|why| why.what)?;
        let (keep, to) = (shared.clone(), file.to_string());
        if kotlin::length(&text) > TRANSCRIPT_CAP {
            held(&shared.full).insert(file.to_string());
            task.transcript_full();
            shared.keeper.put(move || drop(keep.files.write(&to, None)));
            return Ok(());
        }
        let done = Arc::new(Mutex::new(Ok(())));
        let how = done.clone();
        let write = move || {
            if keep.era.load(Ordering::SeqCst) == era && !keep.is_gone(&to) {
                *held(&how) = keep.files.write(&to, Some(&text));
            }
        };
        if !durable {
            // One that fails here is written with the next, which is waited for before any call runs.
            shared.keeper.put(write);
            return Ok(());
        }
        shared.keeper.done(write);
        let done = held(&done).clone();
        done.map_err(|why| format!("Its transcript could not be kept, so it goes no further: {why}"))
    }

    /// `offered`: the tools `role` is served in `conversation`'s crew: its row's, as the person's tiers, the mode's bars and the
    /// crew's profile leave them open.
    #[must_use]
    pub fn offers(&self, role: &AgentRole, mode: &str, conversation: &str, judged_on: &AiConnection) -> Vec<ToolSpec> {
        let (app, barred, profile) = (&self.0.app, ai_tools::barred_in(mode), self.profile_of(conversation));
        let prefs = app.prefs();
        let mut own = app.tools();
        own.retain(|t| role.tools.contains(&t.name) && !barred.contains(&t.name));
        // Under a profile a tool is offered only where every tier it needs is not Off under it: the profile is stricter than
        // the person's settings, never looser. And from inside the app alone, no tool that brings outside words in.
        let open = |spec: &ToolSpec| {
            profile.as_ref().is_none_or(|profile| {
                let off = |tier: ToolTier| profile.policy(tier, &prefs, Some(judged_on)) == OFF;
                !tool_tiers::tiers_of(spec, None).into_iter().any(off) && !profile.bars_outside(&spec.name)
            })
        };
        tool_tiers::offered(&own, &prefs, Some(judged_on)).into_iter().filter(|spec| open(spec)).cloned().collect()
    }

    /// Whether the provider's own web is in its hands: its connection `on` has one, the `offered` hold a web tool, and under a
    /// profile its outward tier allows it without asking.
    fn provider_web(
        &self,
        offered: &[ToolSpec],
        conversation: &str,
        (on, judged_on): (&AiConnection, &AiConnection),
    ) -> bool {
        let prefs = self.0.app.prefs();
        let open = self.profile_of(conversation).map_or_else(
            || tool_tiers::server_web(&prefs, Some(judged_on)),
            |profile| profile.server_web(&prefs, Some(judged_on)),
        );
        CliWeb::in_hands(&on.provider, &offered.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), open)
    }

    /// Whether the provider's own web is open to each of `of`, on the settings as they are when it is asked.
    fn open_to(&self, of: Vec<AiConnection>) -> impl Fn() -> bool + Send + 'static {
        let crews = self.clone();
        move || {
            let prefs = crews.0.app.prefs();
            of.iter().all(|on| tool_tiers::server_web(&prefs, Some(&held_now(on, &prefs))))
        }
    }

    /// `run(w, conversation, …)`: one agent's work to its report.
    ///
    /// # Errors
    ///
    /// It could not begin: its tools, its model or its transcript were not to be had.
    pub(super) fn agent(&self, task: &Task, (conversation, era): (&str, u64), agent: Agent) -> Result<Outcome, String> {
        let (shared, work) = (&self.0, &task.work);
        if let Some(parent) = agent.inherits {
            shared.reviews.outside().inherit(conversation, &work.task, &[parent])?;
        }
        let on = &agent.connection;
        let who = (conversation, work.task.as_str());
        let by = CrewRun::new(who, &work.role, &agent.mode, Some(agent.judged_on.clone()), task.stop.clone());
        let offered = self.offers(&work.role, &agent.mode, conversation, &agent.judged_on);
        let server_web = self.provider_web(&offered, conversation, (on, &agent.judged_on));
        // The provider's own web never passes through the app: a task that has it is tainted from its start.
        if server_web || CliWeb::by_itself(&on.model) {
            shared.reviews.outside().taint(conversation, &work.task, &[taint::PROVIDER_WEB.to_string()])?;
        }
        let answers = Arc::new(Answers {
            crews: self.clone(),
            task: task.clone(),
            by: by.clone(),
            names: offered.iter().map(|t| t.name.clone()).collect(),
            circled: AtomicBool::new(false),
        });
        let _holding = Holding::new(self, who);
        let served = if runs_as_cli(on) {
            let own = answers.clone();
            let runners = Box::new(move || Box::new(Answering(own.clone())) as Box<dyn ToolRunner>);
            let served = mcp_desk::own(&shared.version, offered.clone(), runners);
            Some(served.map_err(|_| "The app could not open the tools to the command-line app.".to_string())?)
        } else {
            None
        };
        // What its run's connection, and its own, may do now holds for its provider's web too, as it does for its tools.
        let judged_on = agent.judged_on.clone();
        let panel = self.clone();
        let web = self.open_to(vec![judged_on.clone()]);
        let web = move || web() && panel.open_to(panel.0.app.panel().into_iter().collect())();
        // One that holds its web already is ended for it only by what was tightened, on the connections it began on: never by the
        // panel's going over to another.
        let ends = self.open_to([Some(judged_on), shared.app.panel()].into_iter().flatten().collect());
        let model = shared.app.backend(on, served.as_ref(), &task.stop)?;
        let mut model =
            HeldBackend { inner: model, ended: Box::new(|| None), web: Box::new(web), web_ends: Some(Box::new(ends)) };

        // Its conversation: taken up from its transcript when resumed; else its brief, which is the agent that started it
        // speaking and never the person: never evidence of a number.
        let file = Self::transcript_file(conversation, &work.task);
        let start = if agent.resumed {
            interrupted(self.transcript(conversation, &work.task).ok_or("Its transcript could not be read.")?)
        } else {
            let mut brief = ChatTurn::user(&work.brief, None, 0, Vec::new());
            brief.by = format!("agent:{}", work.parent);
            vec![brief]
        };
        held(&by.heard).clone_from(&start);
        self.keep(task, &file, &start, era, true)?;
        // Its last words were written, and the app ended before its log said so: they are its report. Sent back to the model
        // they would be a conversation that ends in its own words, which a provider refuses.
        // A turn a provider had only paused (its own web search, cut off in that moment) is not told apart: its half answer is
        // taken too.
        let done = |last: &&ChatTurn| agent.resumed && last.role == Role::Assistant && last.tool_uses().is_empty();
        if let Some(last) = start.last().filter(done) {
            let report = kotlin::trim(&assumptions::appended(&last.text(), &start)).to_string();
            let failed = kotlin::is_blank(&last.text()).then(|| NO_REPORT.to_string());
            return Ok(Outcome { report, failed, served: String::new() });
        }

        let (name, soul) = (shared.app.name(), shared.app.soul());
        let system = format!("{}\n\n{}", prompt_builder::helper(&name, &soul), work.role.instructions);
        let mut request = TurnRequest::new(&system, start.clone(), offered);
        request.model.clone_from(&on.model);
        request.effort = agent.effort.unwrap_or_else(|| work.role.effort.clone());
        request.server_web = server_web;
        // A plan's command-line app runs its own loop: its turns are held to the agent's steps there.
        request.max_turns = Some(work.steps);

        let mut turns = start;
        let came = self.listen(task, &mut model, &answers, &request, (on, conversation), &mut |turn| {
            turns.push(turn.clone());
            held(&by.heard).push(turn.clone());
            // A turn that asks for calls is on disk before they run.
            let asks = turn.role == Role::Assistant && !turn.tool_uses().is_empty();
            self.keep(task, &file, &turns, era, asks)
        });
        let Came { report, failed, short, served } = came;
        let nothing = || if kotlin::is_blank(&report) { "(Nothing written yet.)" } else { &report }.to_string();
        let circles = "Went round in circles: the same tool with the same input three times running.";
        let (report, failed) = if failed.is_some() {
            (report, failed)
        } else if answers.circled.load(Ordering::SeqCst) {
            (report, Some(circles.to_string()))
        } else if let Some(short) = short.filter(|short| *short != UNREPORTED || !kotlin::is_blank(&report)) {
            // What it went on without, counted by the app: never left to the model to mention.
            let words = format!("{short}\n\n{}", nothing());
            (assumptions::appended(&words, &turns), None)
        } else if kotlin::is_blank(&report) {
            let words = assumptions::appended("", &turns);
            (kotlin::trim(&words).to_string(), Some(NO_REPORT.to_string()))
        } else {
            (assumptions::appended(&report, &turns), None)
        };
        Ok(Outcome { report, failed, served })
    }

    /// Its loop, traced as every run of Ai's is; `appended` is told each turn before what follows from it is done.
    fn listen(
        &self,
        task: &Task,
        model: &mut dyn neue_core::ai::agent_loop::ModelBackend,
        answers: &Arc<Answers>,
        request: &TurnRequest,
        (on, conversation): (&AiConnection, &str),
        appended: &mut dyn FnMut(&ChatTurn) -> Result<(), String>,
    ) -> Came {
        let trace = self.0.traces.begin(&format!("agent:{}", task.work.role.name), conversation, on);
        let (clock, waits) = (self.0.traces.clock(), task.stop.clone());
        let plain = AgentLoop::default();
        // Heavy Swarm waits an outage out itself, over all its units, and is told of it at once.
        let goes_on = !conversation.starts_with(crate::swarm::PREFIX);
        let tries = if goes_on { held(&self.0.tries).clone() } else { plain.retry_delays.clone() };
        let first = plain.retry_delays.len();
        let mut agent = AgentLoop {
            retry_delays: tries.clone(),
            max_steps: usize::try_from(task.work.steps).unwrap_or(0),
            now: Box::new(move || clock.now()),
            sleep: Box::new(move |ms| {
                let _ = waits.wait(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
            }),
            budget: window(on),
            together: Box::new(only_reads),
            ..plain
        };
        let (mut came, mut ending) = (Came::default(), Ending::default());
        // How often its provider was asked again since it last answered.
        let mut asked = 0;
        let mut heard = |event: AgentEvent| -> Result<(), Stopped> {
            match event {
                AgentEvent::Appended(turn) => {
                    if let Err(why) = appended(&turn) {
                        came.failed = Some(why);
                        return Err(Stopped);
                    }
                    let words = if turn.role == Role::Assistant { turn.text() } else { String::new() };
                    if !kotlin::is_blank(&words) {
                        came.report = words;
                        ending.wrote();
                        task.draft(&came.report)?;
                    }
                }
                AgentEvent::ToolSeen { name, summary } => {
                    let outside = self.0.reviews.outside();
                    if let Err(why) = outside.provider_ran(conversation, &task.work.task, &name, &summary) {
                        came.failed = Some(why);
                        return Err(Stopped);
                    }
                }
                // The person reads why nothing comes, and the stall watch hears of it before it takes the wait for a stall.
                AgentEvent::Retrying => {
                    if let Some(ms) = tries.get(asked).filter(|_| asked >= first) {
                        task.progress(&busy(*ms))?;
                    }
                    asked += 1;
                }
                AgentEvent::Round { usage, served, .. } => {
                    let back = std::mem::take(&mut asked) > first;
                    let told = if back { task.progress("The provider answers again") } else { Ok(()) };
                    if !kotlin::is_blank(&served) {
                        came.served.clone_from(&served);
                    }
                    // Called off by then, it is paid for all the same.
                    task.spent(&priced(&usage, on), &served)?;
                    told?;
                }
                // The backend's typed reason kept in front of its words: a campaign's failover reads it.
                AgentEvent::Failed { message, auth, retryable } => {
                    came.failed = Some(crew_failure::word(&message, auth, retryable));
                }
                AgentEvent::ToolDone(_) => ending.ran(),
                AgentEvent::Done { stop, out_of_steps, served, .. } => {
                    came.short = ending.over(stop, out_of_steps);
                    if !kotlin::is_blank(&served) {
                        came.served = served;
                    }
                }
                _ => {}
            }
            task.goes_on()
        };
        let mut model =
            trace.counted(model, on).for_a_crew(|used, words| task.crew().cut_call(&task.work.task, used, words));
        // Taken up again, it goes on from the last answer it had.
        model.goes_on_from(cut_calls::last(&task.crew().entries(), &task.work.task));
        let (mut model, mut runner) = (Unstopped(&mut model, &task.stop), Answering(answers.clone()));
        let end = agent.run(&mut model, &mut runner, request, &mut |event| {
            trace.event(&event);
            if heard(event).is_ok() { ControlFlow::Continue(()) } else { ControlFlow::Break(()) }
        });
        trace.end(end.is_break());
        came
    }
}
