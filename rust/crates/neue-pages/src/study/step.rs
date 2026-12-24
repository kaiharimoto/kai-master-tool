//! One piece of unattended work as a conversation of its own (`StudyStep.kt`, `StudyRun.kt`): a course study's step, an exam's
//! position. It is offered its own tools and no others, and the app answers for it, never for the panel's conversation. On a
//! plan's command-line app the tools stand behind a server of the step's own, gone when it is done.

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};

use neue_core::ai::agent_loop::{AgentEvent, AgentLoop, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::blind_work;
use neue_core::ai::chat::{ChatTurn, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::stored::generated::AiConnection;

use super::CODEX;
use super::engine::{Engine, Trouble};
use super::halt::{Halt, held};
use super::ways::{Runners, Wanted};
use crate::tools::crews::Agent;
use crate::tools::{Caller, Calls, Ends, Room, Runner, Study};

/// What a step is.
pub struct Step {
    /// The course it is of.
    pub course: String,
    /// The deck, and its name.
    pub deck: (String, String),
    /// Its instructions.
    pub system: String,
    /// What it is asked.
    pub brief: String,
    /// Its tools.
    pub offered: Vec<ToolSpec>,
    /// How hard it thinks.
    pub effort: String,
    /// Its rounds.
    pub rounds: usize,
    /// Its room in the guide.
    pub room: Option<Room>,
    /// The one chapter or replay whose notes it writes.
    pub unit: Option<String>,
    /// The connection it is for alone; none for the one the person has set.
    pub connection: Option<AiConnection>,
    /// What its run is traced as.
    pub trace: &'static str,
}

/// `StepOutcome`.
#[derive(Debug, Clone)]
pub struct Outcome {
    /// What it cost.
    pub usage: Usage,
    /// What the person is told when it used its room in the guide.
    pub filled: Option<String>,
    /// Its conversation.
    pub turns: Vec<ChatTurn>,
    /// It ended at its cap of rounds or at the model's length limit, not because its work was done.
    pub cut: bool,
}

/// What a call that is the work's own is answered, before the app is asked.
pub type Local = Arc<dyn Fn(&ToolUse) -> Option<ToolResult> + Send + Sync>;

/// The step's calls, on whichever thread they come.
struct Its {
    names: Vec<String>,
    /// Its conversation so far.
    turns: Arc<Mutex<Vec<ChatTurn>>>,
    /// The calls a command-line app made over the step's server, with their answers: its loop is its own, so they never reach
    /// [`Self::turns`], and what the step read is proved against them.
    served: Arc<Mutex<Vec<ChatTurn>>>,
    study: Study,
    /// The task of a crew it is a step of.
    agent: Option<Agent>,
    engine: Arc<Engine>,
    calls: Calls,
    halt: Halt,
    local: Local,
}

impl Its {
    /// `answer(call)`.
    fn answer(&self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        if let Some(own) = (self.local)(call) {
            return Ok(own);
        }
        let name = call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name);
        if !self.names.iter().any(|n| n == name) {
            let mut no = ToolResult::new(&call.id, &call.name, &format!("{} is not part of this work.", call.name));
            no.is_error = true;
            return Ok(no);
        }
        let (turns, served, study) = (Arc::clone(&self.turns), Arc::clone(&self.served), self.study.clone());
        let agent = self.agent.clone();
        // Its brief aside: the person said none of it.
        let caller = move || {
            let mut said: Vec<ChatTurn> = held(&turns).iter().skip(1).cloned().collect();
            said.extend(held(&served).iter().cloned());
            let study = Some(Study { turns: said, ..study.clone() });
            // As a crew's task its calls are held to that crew's profile and mode too.
            Caller { study, agent: agent.clone(), ..Caller::default() }
        };
        let halt = self.halt.clone();
        let until = Box::new(move |ends: Ends| Box::new(halt.also(ends)) as Box<dyn std::any::Any>);
        let mut runner = Runner { calls: self.calls.clone(), caller: Arc::new(caller), until };
        let bare = ToolUse { name: name.to_string(), ..call.clone() };
        let mut result = runner.run(&bare)?;
        result.name.clone_from(&call.name);
        let now = self.engine.ways.now();
        self.engine.monitored(|m| m.saw(call, &result, now));
        Ok(result)
    }
}

/// A step's calls from its own loop, or from a command-line app's.
struct Asks(Arc<Its>, bool);

impl ToolRunner for Asks {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let answer = self.0.answer(call)?;
        if self.1 {
            let mut served = held(&self.0.served);
            served.push(ChatTurn::new(Role::Assistant, vec![Part::ToolUse(call.clone())], 0));
            served.push(ChatTurn::new(Role::User, vec![Part::ToolResult(answer.clone())], 0));
        }
        Ok(answer)
    }
}

impl Engine {
    /// `studyStep(…)`: the step run to its end.
    ///
    /// # Errors
    ///
    /// What stopped it: the model, the network, or whoever halted it.
    pub fn converse(self: &Arc<Self>, step: Step, halt: &Halt, local: Local) -> Result<Outcome, Trouble> {
        let given = self.given();
        let Some(connection) = step.connection.or_else(|| given.prefs.connection().cloned()) else {
            return Err(format!("{} has no connection set up.", given.name).into());
        };
        // Whatever began it, and whatever the person chose since.
        if blind_work::refusal(Some(&connection.provider), "").is_some() {
            return Err(CODEX.into());
        }
        let turns = Arc::new(Mutex::new(vec![ChatTurn::user(&step.brief, None, 0, Vec::new())]));
        let (course, unit) = (step.course.clone(), step.unit.clone());
        let filled = Arc::new(Mutex::new(None));
        let study = Study {
            course: step.course,
            deck: step.deck.0,
            deck_name: step.deck.1,
            unit,
            turns: Vec::new(),
            room: step.room,
            filled: Arc::clone(&filled),
        };
        let (agent, spends) = held(&self.task).clone().unzip();
        // Its calls end with it, at once and for the window too: nothing it asked for is done once it is stopped.
        let calls = given.calls.of_a_run();
        let over = calls.clone();
        let _over = halt.also(Box::new(move || over.ends()));
        let its = Arc::new(Its {
            names: step.offered.iter().map(|t| t.name.clone()).collect(),
            turns: Arc::clone(&turns),
            served: Arc::default(),
            study,
            agent,
            engine: Arc::clone(self),
            calls,
            halt: halt.clone(),
            local,
        });
        self.monitored(super::monitor::Monitor::step);
        let serves = Arc::clone(&its);
        let runners: Runners = Arc::new(move || Box::new(Asks(Arc::clone(&serves), true)) as Box<dyn ToolRunner>);
        let model = self.ways.model(Wanted {
            connection: connection.clone(),
            prefs: given.prefs,
            offered: step.offered.clone(),
            runners,
            of: (step.trace, course),
            sends_effort: false,
            halt: halt.clone(),
        })?;
        let (mut backend, mut trace) = (model.backend, model.trace);
        let (clock, waits, stops) = (Arc::clone(&self.ways), Arc::clone(&self.ways), halt.clone());
        let mut run = AgentLoop {
            max_steps: step.rounds,
            now: Box::new(move || clock.now()),
            sleep: Box::new(move |ms| {
                // One cut short is heard by the next thing asked.
                waits.rest(ms, &stops);
            }),
            budget: model.budget,
            ..AgentLoop::default()
        };
        let mut request = TurnRequest::new(&step.system, held(&turns).clone(), step.offered);
        (request.model, request.effort) = (connection.model, step.effort);
        let (mut spent, mut cut, mut wrong) = (Usage::default(), false, None);
        let ended = run.run(&mut *backend, &mut Asks(its, false), &request, &mut |event| {
            trace(&event);
            match event {
                AgentEvent::Appended(turn) => held(&turns).push(turn),
                AgentEvent::Text(delta) | AgentEvent::Reasoning(delta) => self.monitored(|m| m.thinks(&delta)),
                AgentEvent::Round { usage, .. } => {
                    spent = spent.plus(&usage);
                    // The round is its crew's too, which may end it there.
                    if spends.as_ref().is_some_and(|spends| !spends(&usage)) {
                        halt.stop();
                    }
                }
                AgentEvent::Failed { message, auth, retryable } => {
                    wrong = Some(Trouble::Failed { message, auth, retryable });
                    return ControlFlow::Break(());
                }
                AgentEvent::Done { stop, out_of_steps, .. } => cut = out_of_steps || stop == StopReason::MaxTokens,
                _ => {}
            }
            if halt.stopped() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        });
        drop((backend, model.held));
        if halt.stopped() {
            return Err(Trouble::Halted);
        }
        if let Some(wrong) = wrong {
            return Err(wrong);
        }
        if ended.is_break() {
            return Err("the model stopped without a word".to_string().into());
        }
        let (turns, filled) = (held(&turns).clone(), held(&filled).clone());
        Ok(Outcome { usage: spent, filled, turns, cut })
    }
}
