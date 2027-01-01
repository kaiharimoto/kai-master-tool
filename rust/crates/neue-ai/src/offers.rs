//! What a provider is asked while a connection is set up (`listModels`, `probeTools`): the models it offers, and whether one of
//! them calls a tool. The desk and a phone ask it alike.

use std::ops::ControlFlow;

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::ChatTurn;
use neue_core::ai::providers::providers::{Provider, Wire};
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec, schema};
use neue_core::ai::wire::anthropic_stream::{self, Wrong};
use neue_core::ai::wire::open_ai_chat::{self, OpenAiEndpoint};
use neue_core::ai::wire::unreachable::{Fault, NoList};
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

/// `noList(t)` of what was thrown before an answer came: Anthropic's library says only "Request failed" of a network that is away,
/// and why under it.
pub(crate) fn thrown(why: &Fault) -> NoList {
    match &why.cause {
        Some(under) if why.kind.as_deref() == Some("AnthropicIoException") => thrown(under),
        _ => {
            let kind = why.kind.clone();
            NoList { status: None, message: why.message.clone().or_else(|| kind.clone()).unwrap_or_default(), kind }
        }
    }
}

/// `noList(t)` of Anthropic's: in the words its answer holds, and never the answer itself.
pub(crate) fn refused(why: &Wrong) -> NoList {
    match why {
        Wrong::Service(status, _) => {
            let whole = anthropic_stream::said(why);
            let body = whole.strip_prefix(&format!("{status}: ")).unwrap_or(&whole);
            NoList { status: Some(*status), message: open_ai_chat::error_message(i32::from(*status), body), kind: None }
        }
        Wrong::Thrown(t) => thrown(t),
    }
}

/// The service that gives its list of models to anybody, and says of a key whether it is one of its own (B1837).
const OPEN_LIST: &str = "openrouter";

/// What `provider` offers `key`, by its own list, at `base` where it has no address of its own.
///
/// # Errors
///
/// Why it would not say, in its words or the network's, the key taken out.
pub fn models(provider: &Provider, key: &str, base: Option<&str>) -> Result<Vec<String>, NoList> {
    if provider.wire == Wire::Anthropic {
        return AnthropicBackend::new(key, None, Stop::new(), Box::new(|| 0)).models();
    }
    let backend = OpenAiBackend::new(endpoint(provider, key, base.unwrap_or_default()), Stop::new(), Box::new(|| 0));
    if provider.id == OPEN_LIST {
        backend.opens("key")?;
    }
    backend.models()
}

/// Whether `model` calls a tool when it is asked to: one small request with one tool.
///
/// # Errors
///
/// It did not answer: why, as [`models`] says it (B1822). What did not answer neither calls a tool nor talks.
pub fn calls_tools(provider: &Provider, key: &str, base: &str, model: &str) -> Result<bool, NoList> {
    const PING: &str = "ping";
    let ping = ToolSpec::new(PING, "Answers pong. Call it when asked to ping.", schema(|_| {}), ToolGroup::App);
    let mut backend = OpenAiBackend::new(endpoint(provider, key, base), Stop::new(), Box::new(|| 0));
    let asks = vec![ChatTurn::user("Ping, please.", None, 0, Vec::new())];
    let request = TurnRequest {
        model: model.to_string(),
        ..TurnRequest::new("You test tools. Call the ping tool now.", asks, vec![ping])
    };
    let (mut called, mut failed) = (false, None);
    let _ = backend.turn(&request, None, &mut |event| {
        if let BackendEvent::Finished { turn: Some(turn), .. } = &event {
            called |= turn.tool_uses().iter().any(|call| call.name == PING);
        }
        if let BackendEvent::Failed { message, .. } = event {
            failed = Some(message);
        }
        ControlFlow::Continue(())
    });
    match failed {
        Some(message) if !called => {
            let status = message.strip_prefix("HTTP ").and_then(|rest| rest.get(..3)?.parse().ok());
            Err(NoList { status, message, kind: None })
        }
        _ => Ok(called),
    }
}

#[cfg(test)]
mod tests {
    use super::endpoint;
    use super::{Fault, Wrong, refused};
    use neue_core::ai::providers::providers::{ALL, COMPATIBLE, by_id};

    /// The network's word is under the library's own, which says nothing (B1013).
    #[test]
    fn a_network_that_is_away_is_read_under_what_the_library_says() {
        let fault = |kind: &str, message: &str, cause| Fault {
            kind: Some(kind.into()),
            message: Some(message.into()),
            illegal_state: false,
            cause,
        };
        let far = fault("UnknownHostException", "api.anthropic.com", None);
        let none = refused(&Wrong::Thrown(fault("AnthropicIoException", "Request failed", Some(Box::new(far)))));
        assert_eq!((&*none.message, none.kind.as_deref()), ("api.anthropic.com", Some("UnknownHostException")));
    }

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
