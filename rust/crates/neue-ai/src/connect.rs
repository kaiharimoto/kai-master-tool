//! A way to reach a connection's model (`AiConnections.kt`, `newBackend`): made for one run, and ended by its `Stop`.

use std::path::Path;
use std::sync::Arc;

use neue_core::ai::agent_loop::ModelBackend;
use neue_core::ai::providers::providers::{self, Wire};
use neue_core::ai::wire::open_ai_chat::OpenAiEndpoint;
use neue_core::ai::wire::unreachable;
use neue_core::ai::withheld::WithheldBackend;
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;

use crate::anthropic::AnthropicBackend;
use crate::cli_backend::{CliApp, CliBackend, Reaches};
use crate::open_ai::OpenAiBackend;

/// What the store of keys answers.
pub trait Keys: Send + Sync + 'static {
    /// The key kept under `name`.
    fn get(&self, name: &str) -> Option<String>;
    /// Every key there is: none is ever said back in a failure's words.
    fn all(&self) -> Vec<String>;
}

/// `secretKey(id)`: what a connection's key is kept under.
#[must_use]
pub fn secret_key(id: &str) -> String {
    format!("connection:{id}")
}

/// What a backend is made with.
pub struct With<'a> {
    /// The store of keys.
    pub keys: Arc<dyn Keys>,
    /// Where a command-line app works, and the folder the pictures it is shown are in.
    pub folders: (&'a Path, &'a Path),
    /// Where a command-line app finds the tools.
    pub reaches: Option<Reaches>,
    /// Ends what is under way.
    pub stop: Stop,
    /// The clock.
    pub now: fn() -> i64,
    /// Whether an effort is sent where the provider is sent none (`sendEffort`): an arm's of the lab.
    pub sends_effort: bool,
}

/// `newBackend(connection, tools)`.
///
/// # Errors
///
/// What the connection lacks, in words.
pub fn backend(connection: &AiConnection, with: With<'_>) -> Result<Box<dyn ModelBackend>, String> {
    let Some(provider) = providers::by_id(Some(&connection.provider)) else {
        return Err(format!("Unknown provider {}", connection.provider));
    };
    let With { keys, folders, reaches, stop, now, sends_effort } = with;
    let key = keys.get(&secret_key(&connection.id));
    let every = Arc::clone(&keys);
    let secrets = Box::new(move || every.all());
    let named = connection.base_url.as_deref().filter(|url| !kotlin::is_blank(url));
    match provider.wire {
        Wire::Anthropic => {
            let key = key.ok_or_else(|| format!("No key saved for {}.", provider.label))?;
            let made = AnthropicBackend::new(&key, connection.base_url.as_deref(), stop, Box::new(now));
            Ok(Box::new(WithheldBackend::new(made, secrets)))
        }
        Wire::OpenaiCompat => {
            let base = named.or(provider.base_url).ok_or("No server address.")?;
            if !providers::plain_http_allowed(base) {
                let host = unreachable::host(base);
                return Err(format!("{host} is not encrypted; use https, or a server on this machine or network."));
            }
            let headers = provider.headers.iter().map(|(n, v)| ((*n).to_string(), (*v).to_string())).collect();
            let end = OpenAiEndpoint {
                api_key: key,
                headers,
                sends_effort: provider.sends_effort || sends_effort,
                ..OpenAiEndpoint::new(base)
            };
            Ok(Box::new(WithheldBackend::new(OpenAiBackend::new(end, stop, Box::new(now)), secrets)))
        }
        Wire::ClaudeCli | Wire::CodexCli if cfg!(target_os = "android") => {
            Err(format!("{} runs on the desktop app only.", provider.label))
        }
        Wire::ClaudeCli | Wire::CodexCli => {
            let label = provider.label;
            let lost = || format!("Set up {label} again: the app lost where it is installed.");
            let program = connection.program.as_deref().ok_or_else(lost)?;
            let reaches = reaches.ok_or_else(|| format!("The app could not open its tools to {label}."))?;
            let app = if provider.wire == Wire::ClaudeCli { CliApp::Claude } else { CliApp::Codex };
            let made = CliBackend::new(app, program, folders, reaches, stop, Box::new(now));
            Ok(Box::new(WithheldBackend::new(made, secrets)))
        }
    }
}

/// `runsAsCli(connection)`: whether it is a plan's command-line app, which reaches the tools over a server.
#[must_use]
pub fn runs_as_cli(connection: &AiConnection) -> bool {
    providers::by_id(Some(&connection.provider)).is_some_and(|p| matches!(p.wire, Wire::ClaudeCli | Wire::CodexCli))
}
