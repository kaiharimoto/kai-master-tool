//! The model a connection reaches, for whoever asks one: the panel's conversation, a crew's agent, Sleep (`AiConnections.kt`'s
//! `newBackend` and `listModelsOf`). No key of the person's is ever in what it says back.

use neue_ai::anthropic::AnthropicBackend;
use neue_ai::cli_backend::{CliApp, CliBackend};
use neue_ai::mcp_desk::McpHandle;
use neue_ai::offers;
use neue_ai::open_ai::OpenAiBackend;
use neue_core::ai::agent_loop::ModelBackend;
use neue_core::ai::crew::routes;
use neue_core::ai::held::{self, HeldBackend, Standing};
use neue_core::ai::providers::providers::{self, Provider, Wire};
use neue_core::ai::tool_tiers;
use neue_core::ai::wire::unreachable;
use neue_core::ai::withheld::WithheldBackend;
use neue_core::kotlin;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;
use neue_pages::ai::setup::secret_name;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::talk::now;

/// `CliRun.FOLDER`: where a command-line app is run: outside Ai's own folder, with no key and nothing of Ai's in it.
const CLI_RUN: &str = "cli-run";

/// Where models are reached from: the app's folder and the person's keys.
#[derive(Clone)]
pub struct Models {
    root: DataRoot,
    /// Whether a plan's command-line app runs on this device.
    desk: bool,
    pub secrets: Secrets,
    /// Ai's settings as they stand while a model answers.
    standing: Standing,
}

impl Models {
    pub fn new(root: DataRoot, secrets: Secrets, desk: bool) -> Self {
        Self { root, desk, secrets, standing: Standing::default() }
    }

    /// Every model held to what the person's settings are while it answers, which `standing` tells.
    pub fn held_to(mut self, standing: Standing) -> Self {
        self.standing = standing;
        self
    }

    /// `newBackend(connection, tools)`: a model of its own, its requests ended by `stop`; `served` is the app's tools as a
    /// command-line app reaches them, which whoever made them keeps open for as long as it works.
    ///
    /// # Errors
    ///
    /// Why there is none to be had, in words.
    pub fn backend(
        &self,
        connection: &AiConnection,
        served: Option<&McpHandle>,
        stop: &Stop,
    ) -> Result<Box<dyn ModelBackend + Send>, String> {
        let inner = self.made(connection, served, stop)?;
        let kept = |prefs: &AiPrefs, id: &str| prefs.connections.iter().any(|c| c.id == id);
        // One tried before it is kept, or a run's own, was never among them.
        let was = self.standing.now().is_some_and(|prefs| kept(&prefs, &connection.id));
        let (now, id) = (self.standing.clone(), connection.id.clone());
        let ended = move || {
            let prefs = now.now()?;
            let why = if !prefs.enabled {
                held::AI_OFF
            } else if was && !kept(&prefs, &id) {
                held::REMOVED
            } else {
                return None;
            };
            Some(why.to_string())
        };
        let (now, on) = (self.standing.clone(), connection.clone());
        let web =
            move || now.now().is_none_or(|prefs| tool_tiers::server_web(&prefs, Some(&held::held_now(&on, &prefs))));
        Ok(Box::new(HeldBackend { inner, ended: Box::new(ended), web: Box::new(web), web_ends: None }))
    }

    fn made(
        &self,
        connection: &AiConnection,
        served: Option<&McpHandle>,
        stop: &Stop,
    ) -> Result<Box<dyn ModelBackend + Send>, String> {
        let provider = providers::by_id(Some(&connection.provider))
            .ok_or_else(|| format!("Unknown provider {}", connection.provider))?;
        let key =
            || Ok::<_, String>(self.secrets.look(&secret_name(&connection.id))?.filter(|key| !kotlin::is_blank(key)));
        let missing = || format!("No key saved for {}.", provider.label);
        let own = connection.base_url.as_deref();
        let kept = self.secrets.clone();
        let held: Box<dyn Fn() -> Vec<String> + Send> = Box::new(move || kept.values());
        match provider.wire {
            Wire::Anthropic => {
                let key = key()?.ok_or_else(missing)?;
                if own.is_some_and(|own| !kotlin::is_blank(own)) {
                    address(own, provider)?;
                }
                let backend = AnthropicBackend::new(&key, own, stop.clone(), Box::new(now));
                Ok(Box::new(WithheldBackend::new(backend, held)))
            }
            Wire::OpenaiCompat => {
                let key = key()?;
                if key.is_none() && provider.needs_key {
                    return Err(missing());
                }
                let base = address(own, provider)?;
                let endpoint = offers::endpoint(provider, key.as_deref().unwrap_or_default(), base);
                let backend = OpenAiBackend::new(endpoint, stop.clone(), Box::new(now));
                Ok(Box::new(WithheldBackend::new(backend, held)))
            }
            Wire::ClaudeCli | Wire::CodexCli => {
                let app = if provider.wire == Wire::ClaudeCli { CliApp::Claude } else { CliApp::Codex };
                let label = provider.label;
                if !self.desk {
                    return Err(format!("{label} runs on the desktop app only."));
                }
                let lost = || format!("Set up {label} again: the app lost where it is installed.");
                let program = connection.program.as_ref().ok_or_else(lost)?;
                let served = served.ok_or_else(|| format!("The app could not open its tools to {label}."))?;
                let at = |folder: &str| self.root.file_path(folder).map_err(|why| why.to_string());
                let made = self.root.create_dir(CLI_RUN).and_then(|()| self.root.create_dir("ai"));
                made.map_err(|why| why.to_string())?;
                let (run, ai) = (at(CLI_RUN)?, at("ai")?);
                let reaches = served.reaches().clone();
                let backend = CliBackend::new(app, program, (&run, &ai), reaches, stop.clone(), Box::new(now));
                Ok(Box::new(WithheldBackend::new(backend, held)))
            }
        }
    }

    /// `listModelsOf(connection)`: what its provider offers now; for Claude Code, which has no list to read, the names it takes
    /// for the newest of each family; none where it cannot be read.
    pub fn offered(&self, connection: &AiConnection) -> Option<Vec<String>> {
        let provider = providers::by_id(Some(&connection.provider))?;
        match provider.wire {
            Wire::ClaudeCli => Some(routes::FAMILIES.iter().map(ToString::to_string).collect()),
            Wire::CodexCli => None,
            Wire::Anthropic | Wire::OpenaiCompat => {
                let key = self.secrets.look(&secret_name(&connection.id)).ok()?.unwrap_or_default();
                // An editor opened asks by itself, so a key goes nowhere the setup would not have sent it.
                let base = address(connection.base_url.as_deref(), provider);
                offers::models(provider, &key, Some(base.ok()?)).ok()
            }
        }
    }
}

/// Where `provider` is asked, and so where the key goes: `own`, the connection's address, or the provider's where that is blank.
/// One not encrypted is refused, but on this machine or its network.
fn address<'a>(own: Option<&'a str>, provider: &'a Provider) -> Result<&'a str, String> {
    let base = own.filter(|base| !kotlin::is_blank(base)).or(provider.base_url).ok_or("No server address.")?;
    if !providers::plain_http_allowed(base) {
        let host = unreachable::host(base);
        return Err(format!("{host} is not encrypted; use https, or a server on this machine or network."));
    }
    Ok(base)
}

#[cfg(test)]
mod tests {
    use super::address;
    use neue_core::ai::providers::providers::by_id;

    #[test]
    fn an_address_left_empty_is_the_provider_s_own_and_one_typed_wins_over_it() {
        let ollama = by_id(Some("ollama")).expect("a provider");
        assert_eq!(address(None, ollama), Ok("http://localhost:11434/v1"));
        assert_eq!(address(Some("  "), ollama), Ok("http://localhost:11434/v1"));
        assert_eq!(address(Some("http://192.168.1.20:11434/v1"), ollama), Ok("http://192.168.1.20:11434/v1"));
        assert!(address(Some("http://example.com/v1"), ollama).is_err(), "never unencrypted beyond its network");
    }
}
