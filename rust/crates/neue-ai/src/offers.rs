//! What a provider is asked while a connection is set up (`listModels`, `probeTools`): the models it offers, and whether one of
//! them calls a tool. The desk and a phone ask it alike.

use std::ops::ControlFlow;

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::ChatTurn;
use neue_core::ai::providers::providers::{Provider, Wire};
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec, schema};
use neue_core::ai::wire::open_ai_chat::OpenAiEndpoint;
use neue_core::kotlin;
use neue_net::live::Stop;

use crate::anthropic::AnthropicBackend;
use crate::open_ai::OpenAiBackend;

/// Where a provider is asked, with `key` when there is one.
#[must_use]
pub fn endpoint(provider: &Provider, key: &str, base: &str) -> OpenAiEndpoint {
    let headers = provider.headers.iter().map(|(name, value)| ((*name).to_string(), (*value).to_string())).collect();
    OpenAiEndpoint {
        headers,
        sends_effort: provider.sends_effort,
        api_key: Some(key.to_string()).filter(|key| !kotlin::is_blank(key)),
        ..OpenAiEndpoint::new(base)
    }
}

/// What `provider` offers `key`, by its own list, at `base` where it has no address of its own.
///
/// # Errors
///
/// Why it would not say, in its words or the network's, the key taken out.
pub fn models(provider: &Provider, key: &str, base: Option<&str>) -> Result<Vec<String>, String> {
    if provider.wire == Wire::Anthropic {
        return AnthropicBackend::new(key, None, Stop::new(), Box::new(|| 0)).models();
    }
    let backend = OpenAiBackend::new(endpoint(provider, key, base.unwrap_or_default()), Stop::new(), Box::new(|| 0));
    backend.models().map_err(|why| why.message.or(why.kind).unwrap_or_default())
}

/// Whether `model` calls a tool when it is asked to: one small request with one tool.
#[must_use]
pub fn calls_tools(provider: &Provider, key: &str, base: &str, model: &str) -> bool {
    const PING: &str = "ping";
    let ping = ToolSpec::new(PING, "Answers pong. Call it when asked to ping.", schema(|_| {}), ToolGroup::App);
    let mut backend = OpenAiBackend::new(endpoint(provider, key, base), Stop::new(), Box::new(|| 0));
    let asks = vec![ChatTurn::user("Ping, please.", None, 0, Vec::new())];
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

#[cfg(test)]
mod tests {
    use super::endpoint;
    use neue_core::ai::providers::providers::{ALL, COMPATIBLE, by_id};

    #[test]
    fn a_provider_is_asked_with_its_own_headers_and_no_blank_key() {
        let router = by_id(Some("openrouter")).expect("a provider");
        let asks = endpoint(router, "a key", "https://llm.example.com/v1");
        assert_eq!((asks.headers.len(), asks.api_key.as_deref()), (router.headers.len(), Some("a key")));
        for provider in ALL {
            assert_eq!(endpoint(provider, "", "").sends_effort, provider.sends_effort, "{}", provider.id);
        }
        assert!(ALL.iter().any(|p| p.sends_effort) && ALL.iter().any(|p| !p.sends_effort));
        assert!(endpoint(&COMPATIBLE, " ", "https://llm.example.com/v1").api_key.is_none());
    }
}
