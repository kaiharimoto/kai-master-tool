//! The app's own asks of a model that are no conversation (Sleep's, Heavy Swarm's advisor's and planner's): each a run of its
//! own on a connection, offered the one tool it answers with or none, traced as every run of Ai's is. A plan's command-line app
//! reaches that tool through a server of the ask's own, which serves nothing else.

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::crews::hosted::Stopped;
use neue_core::ai::agent_loop::{AgentEvent, AgentLoop, ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Role, ToolResult, ToolUse, Usage};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use crate::crews::running::{Crews, runs_as_cli};
use crate::helper::{Unstopped, bare};
use crate::mcp_desk::{self, McpHandle};
use crate::talk::window;
use crate::traces::Traces;

/// A call's answer, in words.
pub(crate) fn answer(call: &ToolUse, words: &str, is_error: bool) -> ToolResult {
    let mut result = ToolResult::new(&call.id, &call.name, words);
    result.is_error = is_error;
    result
}

/// A model ready to be asked.
pub(crate) struct Asker<'a> {
    crews: &'a Crews,
    connection: &'a AiConnection,
    model: Box<dyn ModelBackend + Send>,
    /// Open for as long as the model is.
    _served: Option<McpHandle>,
    stop: &'a Stop,
}

/// What one ask is.
pub(crate) struct Asking<'a> {
    pub mode: &'a str,
    pub system: &'a str,
    pub user: &'a str,
    pub tools: Vec<ToolSpec>,
    pub effort: &'a str,
    pub steps: usize,
    /// Whose run it is, for the traces.
    pub trace: &'a str,
}

/// What came of one.
#[derive(Debug, Default)]
pub(crate) struct Came {
    /// The last words said.
    pub said: Option<String>,
    /// What every call of it used, one that failed included.
    pub used: Usage,
    /// The run's own sum, where it came to its end.
    pub whole: Option<Usage>,
    /// Whether every round's use was that round's.
    pub measured: bool,
    /// Why it failed.
    pub failed: Option<String>,
}

impl<'a> Asker<'a> {
    /// `connection`'s model, `runner` answering a command-line app's calls of `tools`.
    ///
    /// # Errors
    ///
    /// `cannot`, where those tools could not be opened to it; or why there is no model to be had.
    pub fn new(
        crews: &'a Crews,
        connection: &'a AiConnection,
        (tools, runner): (Vec<ToolSpec>, &(impl ToolRunner + Clone + Send + Sync + 'static)),
        cannot: &str,
        stop: &'a Stop,
    ) -> Result<Self, String> {
        let served = if runs_as_cli(connection) {
            let own = runner.clone();
            let runners = Box::new(move || Box::new(own.clone()) as Box<dyn ToolRunner>);
            Some(mcp_desk::own(crews.version(), tools, runners).map_err(|_| cannot.to_string())?)
        } else {
            None
        };
        let model = crews.desk().0.backend(connection, served.as_ref(), stop)?;
        Ok(Self { crews, connection, model, _served: served, stop })
    }

    /// One ask to its end.
    ///
    /// # Errors
    ///
    /// It was stopped.
    pub fn ask(&mut self, of: Asking<'_>, runner: &mut dyn ToolRunner) -> Result<Came, Stopped> {
        ask(self.crews.desk().2, (self.connection, &mut *self.model), of, runner, self.stop)
    }
}

/// One ask of `connection`'s `model` to its end, traced.
///
/// # Errors
///
/// It was stopped.
pub(crate) fn ask(
    traces: &Traces,
    (connection, model): (&AiConnection, &mut dyn ModelBackend),
    of: Asking<'_>,
    runner: &mut dyn ToolRunner,
    stop: &Stop,
) -> Result<Came, Stopped> {
    let trace = traces.begin(of.mode, of.trace, connection);
    let (clock, waits) = (traces.clock(), stop.clone());
    let mut agent = AgentLoop {
        max_steps: of.steps,
        now: Box::new(move || clock.now()),
        sleep: Box::new(move |ms| {
            let _ = waits.wait(Duration::from_millis(u64::try_from(ms).unwrap_or(0)));
        }),
        budget: window(connection),
        ..AgentLoop::default()
    };
    let mut request = TurnRequest::new(of.system, vec![ChatTurn::user(of.user, None, 0, Vec::new())], of.tools);
    request.model.clone_from(&connection.model);
    request.effort = of.effort.to_string();
    let mut came = Came { measured: true, ..Came::default() };
    let mut model = Unstopped(model, stop);
    let end = agent.run(&mut model, runner, &request, &mut |event| {
        trace.event(&event);
        match event {
            AgentEvent::Appended(turn) if turn.role == Role::Assistant && !kotlin::is_blank(&turn.text()) => {
                came.said = Some(turn.text());
            }
            AgentEvent::Round { usage, measured, .. } => {
                came.used = came.used.plus(&usage);
                came.measured &= measured;
            }
            AgentEvent::Failed { message, .. } => came.failed = Some(message),
            AgentEvent::Done { usage, .. } => came.whole = Some(usage),
            _ => {}
        }
        if stop.stopped() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    });
    trace.end(end.is_break());
    if stop.stopped() { Err(Stopped) } else { Ok(came) }
}

/// Every call of one tool kept, for code to read; any other refused.
#[derive(Clone)]
pub(crate) struct Calls {
    tool: &'static str,
    /// Said of another: "One verdict, with `swarm_verdict` alone."
    alone: &'static str,
    /// Only the first is taken.
    once: bool,
    made: Arc<Mutex<Vec<Object>>>,
}

impl Calls {
    pub fn of(tool: &'static str, alone: &'static str) -> Self {
        Self { tool, alone, once: false, made: Arc::default() }
    }

    /// The same, a second call refused as another tool's would be.
    pub fn once(self) -> Self {
        Self { once: true, ..self }
    }

    fn held(&self) -> MutexGuard<'_, Vec<Object>> {
        self.made.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn all(&self) -> Vec<Object> {
        self.held().clone()
    }
}

impl ToolRunner for Calls {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        let mut made = self.held();
        if bare(&call.name) != self.tool || (self.once && !made.is_empty()) {
            return Ok(answer(call, &format!("{}, with {} alone.", self.alone, self.tool), true));
        }
        made.push(call.input.clone());
        Ok(answer(call, "Noted.", false))
    }
}
