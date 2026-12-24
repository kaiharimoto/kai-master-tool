//! The critic of Ai's own code (`AiState.critique`, `AiCodeTools.kt`): a model asked for one verdict on a package whose gates
//! passed, with the one tool it answers with. On a plan's command-line app that tool has a server of its own. It can only
//! refuse: no model, an error, or no verdict is a refusal.

use neue_core::ai::agent_loop::ModelBackend;
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::crew::agent_role;
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use crate::asking::{Asking, Calls, ask};
use crate::crews::hosted::Stopped;
use crate::crews::running::runs_as_cli;
use crate::mcp_desk::{self, McpHandle};
use crate::traces::Traces;

/// Makes the model a connection reaches: `newBackend(connection, served)`.
pub type Models =
    Box<dyn Fn(&AiConnection, Option<&McpHandle>, &Stop) -> Result<Box<dyn ModelBackend + Send>, String> + Send + Sync>;

/// The critic, as this computer reaches its models.
pub struct Critic {
    /// How a connection's model is had.
    pub models: Models,
    /// Where its asks are traced.
    pub traces: Traces,
    /// The app's version, as its tool servers say it.
    pub version: String,
}

impl std::fmt::Debug for Critic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Critic").finish_non_exhaustive()
    }
}

impl Critic {
    /// The verdict on `p`, whose gates came to `a`, by `connection`'s model.
    #[must_use]
    pub fn judge(&self, p: &CodePackage, a: &Admission, connection: &AiConnection, stop: &Stop) -> Verdict {
        let refused = |why: &str, model: &str| Verdict { gate: code_critic::closed(why), model: model.to_string() };
        if providers::by_id(Some(&connection.provider)).is_some_and(|of| of.wire == Wire::CodexCli) {
            return refused("the critic never runs on Codex, which can run what it reads", "");
        }
        if let Some(why) = code_critic::too_long(p) {
            return refused(&why, "");
        }
        let calls = Calls::of(code_critic::TOOL, "One verdict").once();
        let tools = vec![code_critic::spec()];
        let served = if runs_as_cli(connection) {
            let own = calls.clone();
            let served = mcp_desk::own(&self.version, tools.clone(), Box::new(move || Box::new(own.clone())));
            let Ok(served) = served else { return refused("the critic's tool could not be opened", "") };
            Some(served)
        } else {
            None
        };
        let mut model = match (self.models)(connection, served.as_ref(), stop) {
            Ok(model) => model,
            Err(why) => return refused(&why, &connection.model),
        };
        let role = agent_role::critic();
        let brief = code_critic::brief(p, a);
        let of = Asking {
            mode: &role.name,
            system: code_critic::SYSTEM,
            user: &brief,
            tools,
            effort: &role.effort,
            steps: usize::try_from(role.steps).unwrap_or(0),
            trace: &format!("critic-{}@{}", p.name, p.version),
        };
        match ask(&self.traces, (connection, &mut *model), of, &mut calls.clone(), stop) {
            Err(Stopped) => refused("it was stopped", &connection.model),
            Ok(came) => match came.failed {
                Some(why) => refused(&why, &connection.model),
                None => Verdict { gate: code_critic::read(calls.all().first()), model: connection.model.clone() },
            },
        }
    }
}
