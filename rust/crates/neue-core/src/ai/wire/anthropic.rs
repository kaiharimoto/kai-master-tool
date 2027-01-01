//! What a request to Anthropic holds (`AnthropicBackend.params`, `AnthropicAdvisor.kt`), as Kotlin's official library
//! writes it: the instructions and the conversation marked for its cache, each of Ai's turns sent back as it came, and
//! what the model takes of thinking, effort and Anthropic's own web.
//!
//! Kotlin's advisor request says `fallbacks` twice, once from each of the library's two shapes; here once.
//!
//! Parity lane: `anthropic-request`.

use super::anthropic_blocks::{self, Which};
use super::anthropic_models::{self, TooLarge};
use super::{fallback_blocks, jackson, open_ai_chat};
use crate::ai::advisor;
use crate::ai::agent_loop::TurnRequest;
use crate::ai::chat::{ChatTurn, Part, Role};
use crate::ai::tool_spec::ToolSpec;
use crate::json::{Element, Object};
use crate::kotlin;

/// `AnthropicBackend.PROVIDER`: whose blocks a turn's own are.
pub(crate) const PROVIDER: &str = "anthropic";
/// Where it is asked when a connection does not say.
const HOME: &str = "https://api.anthropic.com";

/// A request, apart from the key.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    /// Where it goes.
    pub url: String,
    /// `anthropic-beta`: what it asks for that is not everyone's yet.
    pub betas: Vec<&'static str>,
    /// What it says.
    pub body: Object,
}

/// `request.model.ifBlank { AnthropicModels.DEFAULT }`.
#[must_use]
pub fn model(request: &TurnRequest) -> &str {
    if kotlin::is_blank(&request.model) { anthropic_models::DEFAULT } else { &request.model }
}

/// Where a connection asks: `base`, or [`HOME`] when it is blank.
pub(crate) fn home(base: Option<&str>) -> &str {
    base.filter(|b| !kotlin::is_blank(b)).unwrap_or(HOME)
}

/// An address under `base`, or under [`HOME`] when it is blank.
fn address(base: Option<&str>, path: &str) -> String {
    let base = home(base);
    format!("{base}{}{path}", if base.ends_with('/') { "" } else { "/" })
}

/// Where a key's models are listed, from the first or `after` one of them.
#[must_use]
pub fn models_address(base: Option<&str>, after: Option<&str>) -> String {
    let mut out = address(base, "v1/models");
    if let Some(after) = after {
        out.push_str("?after_id=");
        // `URLEncoder.encode`.
        for b in after.bytes() {
            match b {
                b' ' => out.push('+'),
                b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => out.push(char::from(b)),
                _ => out.push_str(&format!("%{b:02X}")),
            }
        }
    }
    out
}

fn s(text: &str) -> Element {
    Element::string(text)
}

fn obj<const N: usize>(entries: [(&str, Element); N]) -> Element {
    let mut out = Object::default();
    for (key, value) in entries {
        out.push(key, value);
    }
    Element::Object(out)
}

fn cached() -> Element {
    obj([("type", s("ephemeral"))])
}

/// `params(request, model)`, or `advisorParams` when the request offers an advisor, as they are streamed.
///
/// # Errors
///
/// The model's id has a number in it that Kotlin throws at.
pub fn request(request: &TurnRequest, base: Option<&str>) -> Result<Request, TooLarge> {
    let model = model(request);
    let adaptive = anthropic_models::adaptive(model)?;
    let fallbacks = anthropic_models::fallbacks(model);
    let mut body = Object::default();
    body.push("max_tokens", Element::literal(anthropic_models::max_tokens(model)?.to_string()));
    body.push("messages", Element::Array(messages(&request.history, request.advisor.is_some())));
    body.push("model", s(model));
    body.push("cache_control", cached());
    if let Some(effort) = anthropic_models::effort(model, &request.effort)? {
        body.push("output_config", obj([("effort", s(&effort))]));
    }
    body.push(
        "system",
        Element::Array(vec![obj([("text", s(&request.system)), ("type", s("text")), ("cache_control", cached())])]),
    );
    if adaptive {
        body.push("thinking", obj([("type", s("adaptive")), ("display", s("summarized"))]));
    }
    let mut tools: Vec<Element> = request.tools.iter().map(|t| tool(t, request.server_web, adaptive)).collect();
    let mut betas = Vec::new();
    let mut path = "v1/messages";
    if let Some(advisor) = &request.advisor {
        tools.push(obj([("model", s(advisor)), ("name", s(advisor::NAME)), ("type", s(advisor::TYPE))]));
        betas.push(advisor::BETA);
        path = "v1/messages?beta=true";
    }
    if !tools.is_empty() {
        body.push("tools", Element::Array(tools));
    }
    if fallback_beta(model, &request.history) {
        betas.push(anthropic_models::FALLBACK_BETA);
    }
    if fallbacks {
        body.push("fallbacks", s("default"));
    }
    body.push("stream", Element::literal("true"));
    Ok(Request { url: address(base, path), betas, body })
}

/// A tool of the app's, or Anthropic's own in its place where the provider may run the web on its side.
fn tool(spec: &ToolSpec, server_web: bool, adaptive: bool) -> Element {
    let own = match spec.name.as_str() {
        "web_search" if adaptive => "web_search_20260209",
        "web_search" => "web_search_20250305",
        "web_fetch" if adaptive => "web_fetch_20260209",
        "web_fetch" => "web_fetch_20250910",
        _ => "",
    };
    if server_web && !own.is_empty() {
        return obj([("name", s(&spec.name)), ("type", s(own)), ("max_uses", Element::literal("5"))]);
    }
    obj([
        ("input_schema", jackson::settled(&Element::Object(spec.schema.clone()))),
        ("name", s(&spec.name)),
        ("description", s(&spec.description)),
    ])
}

/// `messages(history)` and `advisorMessages(history)`: turns of one role one after another are one message.
fn messages(history: &[ChatTurn], advised: bool) -> Vec<Element> {
    let mut out: Vec<(Role, Vec<Element>)> = Vec::new();
    for turn in history {
        let blocks = if advised { advised_blocks(turn) } else { blocks(turn) };
        if blocks.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some((role, held)) if *role == turn.role => held.extend(blocks),
            _ => out.push((turn.role, blocks)),
        }
    }
    let said = |role| if role == Role::User { "user" } else { "assistant" };
    out.into_iter().map(|(role, blocks)| obj([("content", Element::Array(blocks)), ("role", s(said(role)))])).collect()
}

/// `fallbackBeta(model, history)`: whether the request goes under the flag of another model taking over: it asks for it, or
/// sends back a turn where one did.
fn fallback_beta(model: &str, history: &[ChatTurn]) -> bool {
    let holds = |p: &Part| matches!(p, Part::Opaque(o) if fallback_blocks::holds(&o.json));
    anthropic_models::fallbacks(model) || history.iter().any(|t| t.parts.iter().any(holds))
}

/// The blocks a turn kept of `provider`'s, as they came: the first it holds.
fn kept<'a>(turn: &'a ChatTurn, provider: &str) -> Option<&'a str> {
    turn.parts.iter().find_map(|p| match p {
        Part::Opaque(o) if turn.role == Role::Assistant && o.provider == provider => Some(o.json.as_str()),
        _ => None,
    })
}

/// Whether `block` holds text with nothing in it. Anthropic sends one now and then, and refuses every request that has it.
fn says_nothing(block: &Element) -> bool {
    let text = || block.as_object().and_then(|b| b.get("text")).and_then(Element::content);
    anthropic_blocks::kind(block) == "text" && text().is_some_and(kotlin::is_blank)
}

fn again(which: Which, mut blocks: Vec<Element>) -> Vec<Element> {
    blocks.retain(|block| !says_nothing(block));
    for block in &mut blocks {
        anthropic_blocks::sent_again(which, block);
    }
    blocks
}

fn advised_blocks(turn: &ChatTurn) -> Vec<Element> {
    let whole = kept(turn, advisor::PROVIDER).or_else(|| kept(turn, PROVIDER));
    match whole.map(jackson::read) {
        Some(Ok(Some((Element::Array(blocks), _)))) => again(Which::Beta, blocks),
        _ => blocks(turn),
    }
}

/// `blocks(turn)`: Ai's own turn as it came, or what a turn's parts say.
#[must_use]
pub fn blocks(turn: &ChatTurn) -> Vec<Element> {
    if let Some(json) = kept(turn, PROVIDER) {
        // Jackson walks a list's items and an object's values, and nothing in anything else.
        let whole = match jackson::read(json) {
            Ok(Some((Element::Array(items), _))) => Some(items),
            Ok(Some((Element::Object(object), _))) => Some(object.entries().map(|(_, v)| v.clone()).collect()),
            Ok(_) => Some(Vec::new()),
            Err(_) => None,
        };
        if let Some(whole) = whole.filter(|w| !w.contains(&Element::Null)) {
            return again(Which::Plain, whole);
        }
    }
    let text = |words: &str| obj([("text", s(words)), ("type", s("text"))]);
    turn.parts
        .iter()
        .filter_map(|part| match part {
            Part::Text(t) => (!kotlin::is_blank(&t.text)).then(|| text(&t.text)),
            Part::Context(c) => Some(text(&open_ai_chat::context_block(&c.text))),
            Part::ToolUse(u) => Some(obj([
                ("id", s(&u.id)),
                ("input", jackson::settled(&Element::Object(u.input.clone()))),
                ("name", s(&u.name)),
                ("type", s("tool_use")),
            ])),
            Part::ToolResult(r) => Some(obj([
                ("tool_use_id", s(&r.id)),
                ("type", s("tool_result")),
                ("content", s(&r.sent())),
                ("is_error", Element::literal(r.is_error.to_string())),
            ])),
            Part::Image(i) => Some(match &i.data {
                Some(data) => obj([
                    ("source", obj([("data", s(data)), ("media_type", s(&i.mime)), ("type", s("base64"))])),
                    ("type", s("image")),
                ]),
                None => text(i.missing()),
            }),
            Part::Opaque(_) | Part::Activity(_) | Part::Reasoning(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::chat::Opaque;
    use crate::json;

    /// An answer as it was kept, with a block of text that has nothing in it: sent back with that, every later request was refused, and the
    /// conversation could not go on.
    #[test]
    fn a_text_with_nothing_in_it_is_not_sent_back() {
        let call = r#"{"type":"tool_use","id":"t1","name":"get_deck","input":{}}"#;
        let kept = |text: &str| {
            let json = format!(r#"[{{"type":"text","text":"{text}"}},{call}]"#);
            [PROVIDER, advisor::PROVIDER].map(|provider| {
                let whole = Part::Opaque(Opaque { provider: provider.to_string(), json: json.clone() });
                let turn = ChatTurn::new(Role::Assistant, vec![whole], 1);
                let sent = messages(&[turn], provider == advisor::PROVIDER);
                json::to_text(&Element::Array(sent))
            })
        };
        for empty in ["", " \\n"] {
            for sent in kept(empty) {
                assert!(sent.contains("get_deck") && !sent.contains("\"text\""), "{sent}");
            }
        }
        assert!(kept("Three.").iter().all(|sent| sent.contains("Three.") && sent.contains("get_deck")));
        // Nothing but that: no message is made of it.
        let only =
            Part::Opaque(Opaque { provider: PROVIDER.to_string(), json: r#"[{"type":"text","text":""}]"#.into() });
        assert!(messages(&[ChatTurn::new(Role::Assistant, vec![only], 1)], false).is_empty());
    }
}
