//! What Ai's setup reaches of this computer and the network ([`neue_pages::ai::setup::Ways`], `AiDesk`): where the plans' apps
//! are and whether they are signed in, a terminal to sign them in with, and what a provider or a server offers.

use std::ops::ControlFlow;
use std::time::Duration;

use neue_ai::anthropic::AnthropicBackend;
use neue_ai::gemini;
use neue_ai::open_ai::OpenAiBackend;
use neue_ai::program::{self, Start};
use neue_ai::programs::{Places, Programs, System};
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::ChatTurn;
use neue_core::ai::providers::providers::{Os, Provider, Wire};
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec, schema};
use neue_core::ai::video::gemini_video;
use neue_core::ai::wire::open_ai_chat::OpenAiEndpoint;
use neue_core::kotlin;
use neue_net::live::Stop;
use neue_pages::ai::setup::{Ran, Ways};

use super::talk::now;

/// This computer.
pub struct Here(Programs);

impl Here {
    pub fn new() -> Self {
        Here(Programs::new(System::here(), Places::here()))
    }
}

/// Where a provider is asked, with `key` when there is one.
pub fn endpoint(provider: &Provider, key: &str, base: &str) -> OpenAiEndpoint {
    let headers = provider.headers.iter().map(|(name, value)| ((*name).to_string(), (*value).to_string())).collect();
    OpenAiEndpoint {
        headers,
        sends_effort: provider.sends_effort,
        api_key: Some(key.to_string()).filter(|key| !kotlin::is_blank(key)),
        ..OpenAiEndpoint::new(base)
    }
}

impl Ways for Here {
    fn runs_apps(&self) -> bool {
        true
    }

    fn os(&self) -> Os {
        match System::here() {
            System::Windows => Os::Windows,
            System::Mac => Os::Mac,
            System::Linux => Os::Linux,
        }
    }

    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|value| !kotlin::is_blank(value))
    }

    fn which(&self, program: &str, hint: Option<&str>) -> Option<String> {
        self.0.which(program, hint)
    }

    fn run(&self, args: &[&str], seconds: u64) -> Ran {
        let Some(program) = args.first() else { return Ran::default() };
        let start = Start {
            args: args.iter().map(ToString::to_string).collect(),
            folder: None,
            env: self.0.environment(program, &[]),
            stdin: None,
        };
        let ran = program::run(&start, Duration::from_secs(seconds), &Stop::new());
        Ran { exit: ran.code, out: ran.out, err: ran.errors }
    }

    fn open_terminal(&self, command: &str) -> bool {
        self.0.open_terminal(command)
    }

    fn models(&self, provider: &'static Provider, key: &str, base: Option<&str>) -> Result<Vec<String>, String> {
        if provider.wire == Wire::Anthropic {
            return AnthropicBackend::new(key, None, Stop::new(), Box::new(now)).models();
        }
        let backend = OpenAiBackend::new(endpoint(provider, key, base.unwrap_or_default()), Stop::new(), Box::new(now));
        backend.models().map_err(|why| why.message.or(why.kind).unwrap_or_default())
    }

    fn calls_tools(&self, provider: &'static Provider, key: &str, base: &str, model: &str) -> bool {
        const PING: &str = "ping";
        let ping = ToolSpec::new(PING, "Answers pong. Call it when asked to ping.", schema(|_| {}), ToolGroup::App);
        let mut backend = OpenAiBackend::new(endpoint(provider, key, base), Stop::new(), Box::new(now));
        let asks = vec![ChatTurn::user("Ping, please.", None, now(), Vec::new())];
        let request = TurnRequest {
            model: model.to_string(),
            ..TurnRequest::new("You test tools. Call the ping tool now.", asks, vec![ping])
        };
        let mut called = false;
        let _ = backend.turn(&request, None, &mut |event| {
            if let BackendEvent::Finished { turn: Some(turn), .. } = &event {
                called |= turn.tool_uses().iter().any(|call| call.name == PING);
            }
            ControlFlow::Continue(())
        });
        called
    }

    fn watches(&self, key: &str) -> Result<String, String> {
        gemini::check(gemini_video::BASE, key, &Stop::new())
    }
}

#[cfg(test)]
mod tests {
    use super::{Here, Ways, endpoint};
    use neue_core::ai::providers::providers::{COMPATIBLE, by_id};
    use neue_core::kotlin;

    #[test]
    fn a_program_is_run_to_its_end_and_one_that_is_not_there_is_said() {
        let here = Here::new();
        assert!(here.runs_apps() && here.which("no-such-program-of-anybodys", None).is_none());
        let shell = if cfg!(windows) { "cmd" } else { "sh" };
        let at = here.which(shell, None).expect("a shell");
        let ran = here.run(&[&at, if cfg!(windows) { "/c" } else { "-c" }, "echo lantern"], 20);
        assert_eq!((ran.exit, kotlin::trim(&ran.out)), (0, "lantern"));
        assert_ne!(here.run(&["/no/such/place"], 5).exit, 0);
        assert!(here.env("NO_SUCH_NAME_OF_ANYBODYS").is_none());
    }

    #[test]
    fn a_provider_is_asked_with_its_own_headers_and_no_blank_key() {
        let router = by_id(Some("openrouter")).expect("a provider");
        let asks = endpoint(router, "a key", "https://llm.example.com/v1");
        assert_eq!((asks.headers.len(), asks.api_key.as_deref()), (router.headers.len(), Some("a key")));
        assert!(endpoint(&COMPATIBLE, " ", "https://llm.example.com/v1").api_key.is_none());
    }
}
