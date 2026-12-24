//! Anthropic's stream read as Kotlin reads it through the official library: the lines into events (`SseHandler.kt`), the
//! events into one message (`MessageAccumulator`, `BetaMessageAccumulator`), and that into what the app is told
//! (`AnthropicBackend.turn`, `advisorTurn`) and what the next request sends back.
//!
//! An event the library has no name for is passed over; one it knows with something in it that it does not fails the
//! answer, in the library's words. So does a stream that ends before its message does.
//!
//! Two faults of Kotlin's are not followed, each until it is mended there too ([`AnthropicStream::as_kotlin`], which the
//! lane asks for): an error in the middle of a stream is what it says it is and not an answer of 200 (B631); and an answer
//! another model took over (a `fallback` block), or that holds a block of no known name, is read ([`taken_over`], B632).
//!
//! Parity lane: `anthropic-stream`.

use std::collections::BTreeMap;

use super::anthropic;
use super::anthropic_blocks::{self, Which};
use super::jackson::{self, Unread};
use super::unreachable::{self, Fault};
use crate::ai::advisor::{self, Iteration};
use crate::ai::agent_loop::BackendEvent;
use crate::ai::chat::{ChatTurn, Opaque, Part, Role, StopReason, ToolUse, Usage};
use crate::json::{Element, Object};

/// `ADVISOR_LINE`: what the chat says when Ai consulted its advisor.
const ADVISOR_LINE: &str = "Consulted its advisor";

/// Why an answer failed.
#[derive(Debug, Clone, PartialEq)]
pub enum Wrong {
    /// Anthropic said so, with this status and what came with it.
    Service(u16, Option<Element>),
    /// Something was thrown.
    Thrown(Fault),
}

fn thrown(kind: &str, message: impl Into<String>) -> Wrong {
    Wrong::Thrown(Fault {
        kind: Some(kind.to_string()),
        message: Some(message.into()),
        illegal_state: kind == "IllegalStateException",
        cause: None,
    })
}

/// `AnthropicInvalidDataException`.
fn invalid(message: impl Into<String>) -> Wrong {
    thrown("AnthropicInvalidDataException", message)
}

/// `AnthropicIoException`: the request (`Request failed`) or its answer (`Stream failed`) broke off.
#[must_use]
pub fn broken_off(message: &str) -> Wrong {
    thrown("AnthropicIoException", message)
}

/// `Error reading response`: an answer that did not read as JSON.
fn unread(why: Unread) -> Wrong {
    let kind = match why {
        Unread::Cut => "JsonEOFException",
        Unread::Wrong => "JsonParseException",
    };
    Wrong::Thrown(Fault {
        kind: Some("AnthropicInvalidDataException".to_string()),
        message: Some("Error reading response".to_string()),
        illegal_state: false,
        cause: Some(Box::new(Fault { kind: Some(kind.to_string()), message: None, illegal_state: false, cause: None })),
    })
}

/// What an answer that is not a stream says is wrong: its JSON, or its words when it is none.
#[must_use]
pub fn refused(status: u16, body: &str) -> Wrong {
    let said = match jackson::read(body) {
        Ok(Some((value, at))) if !jackson::goes_on(body, at) => Some(value),
        _ => (!body.is_empty()).then(|| Element::string(body)),
    };
    Wrong::Service(status, said)
}

/// `t.message`, which the wizard shows of a list that did not come.
#[must_use]
pub fn said(why: &Wrong) -> String {
    match why {
        Wrong::Service(status, said) => {
            format!("{status}: {}", said.as_ref().map_or_else(|| "Unknown".to_string(), jackson::write))
        }
        Wrong::Thrown(t) => t.message.clone().or_else(|| t.kind.clone()).unwrap_or_default(),
    }
}

/// `failed(t, model)`: a failed request in words, and whether to try again.
#[must_use]
pub fn failed(why: &Wrong, model: &str) -> BackendEvent {
    let (message, auth, retryable) = match why {
        Wrong::Service(status, _) => {
            let said = said(why);
            match status {
                401 => (format!("Anthropic did not accept the key: {said}"), true, false),
                403 => (format!("The key cannot use {model}: {said}"), true, false),
                429 => ("Anthropic is rate-limiting this key; try again in a moment.".to_string(), false, true),
                _ => (format!("Anthropic answered {status}: {said}"), false, *status >= 500),
            }
        }
        Wrong::Thrown(t) if unreachable::is_network(t) => {
            let kind = t.kind.as_deref();
            (unreachable::say(anthropic::HOME, t.message.as_deref().or(kind), kind), false, true)
        }
        Wrong::Thrown(t) => (unreachable::unreadable("Anthropic", t), false, false),
    };
    BackendEvent::Failed { message, auth, retryable }
}

/// `stopOf(reason)`: why a turn stopped, from the API's word.
fn stop_of(reason: &str) -> StopReason {
    match reason {
        "tool_use" => StopReason::ToolUse,
        "pause_turn" => StopReason::Paused,
        "max_tokens" | "model_context_window_exceeded" => StopReason::MaxTokens,
        "refusal" => StopReason::Refusal,
        _ => StopReason::End,
    }
}

// ---- A key of an object, as the library reads it (`JsonField`) -----------------------------------------------------------

type Read<'a, T> = (&'a str, fn(&'a Element) -> Option<T>);

/// What a value is to the library: the right type, or not there, or something else.
fn optional<'a, T>(object: Option<&'a Object>, (name, as_type): Read<'a, T>) -> Result<Option<T>, Wrong> {
    match object.and_then(|o| o.get(name)) {
        None | Some(Element::Null) => Ok(None),
        Some(value) => match as_type(value) {
            Some(read) => Ok(Some(read)),
            None => Err(invalid(format!("`{name}` is invalid, received {}", jackson::said(value)))),
        },
    }
}

fn required<'a, T>(object: Option<&'a Object>, key: Read<'a, T>) -> Result<T, Wrong> {
    let name = key.0;
    let is_null = matches!(object.and_then(|o| o.get(name)), Some(Element::Null));
    optional(object, key)?
        .ok_or_else(|| invalid(if is_null { format!("`{name}` is null") } else { format!("`{name}` is not set") }))
}

fn words(value: &Element) -> Option<&str> {
    match value {
        Element::Primitive { content, is_string: true } => Some(content),
        _ => None,
    }
}

/// A word the library has a class for (a reason, a kind, a model): whatever came is one until it is read as text.
fn word<'a>(object: Option<&'a Object>, name: &'a str) -> Result<Option<&'a str>, Wrong> {
    match optional(object, (name, Some))? {
        None => Ok(None),
        Some(value) => words(value).map(Some).ok_or_else(not_a_word),
    }
}

fn not_a_word() -> Wrong {
    invalid("Value is not a String")
}

fn whole(value: &Element) -> Option<i64> {
    match value {
        Element::Primitive { is_string: false, .. } => value.long_or_null(),
        _ => None,
    }
}

fn list(value: &Element) -> Option<&[Element]> {
    match value {
        Element::Array(items) => Some(items),
        _ => None,
    }
}

// ---- The lines -----------------------------------------------------------------------------------------------------------

/// `SseHandler.kt`'s events: a message's own, and other streams', which a message's reader then refuses.
const NAMED: &[&str] = &[
    "completion",
    "message_start",
    "message_delta",
    "message_stop",
    "content_block_start",
    "content_block_delta",
    "content_block_stop",
    "message",
    "user.message",
    "user.interrupt",
    "user.tool_confirmation",
    "user.custom_tool_result",
    "user.tool_result",
    "agent.message",
    "agent.thinking",
    "agent.tool_use",
    "agent.tool_result",
    "agent.mcp_tool_use",
    "agent.mcp_tool_result",
    "agent.custom_tool_use",
    "agent.thread_context_compacted",
    "session.status_running",
    "session.status_idle",
    "session.status_rescheduled",
    "session.status_terminated",
    "session.error",
    "session.deleted",
    "session.updated",
    "span.model_request_start",
    "span.model_request_end",
    "span.outcome_evaluation_start",
    "span.outcome_evaluation_ongoing",
    "span.outcome_evaluation_end",
    "user.define_outcome",
    "agent.thread_message_received",
    "agent.thread_message_sent",
    "agent.session_thread_message_received",
    "agent.session_thread_message_sent",
    "session.thread_created",
    "session.thread_status_created",
    "session.thread_status_running",
    "session.thread_status_idle",
    "session.thread_status_rescheduled",
    "session.thread_status_terminated",
    "event_start",
    "event_delta",
    "system.message",
];

/// One block as it comes.
#[derive(Debug, Clone)]
struct Block {
    value: Element,
    /// Its words, put in when it stops.
    words: Option<String>,
    /// Its input, in pieces.
    input: Option<String>,
}

/// A message as it comes.
#[derive(Debug, Default)]
struct Message {
    begun: Option<Object>,
    usage: Object,
    blocks: BTreeMap<i64, Block>,
    whole: bool,
}

/// An answer read line by line.
#[derive(Debug)]
pub struct AnthropicStream {
    which: Which,
    model: String,
    event: Option<String>,
    data: Vec<String>,
    message: Message,
    last_block: i64,
    as_kotlin: bool,
}

impl AnthropicStream {
    /// An answer from `model`, by the advisor's wire when the request offered one.
    #[must_use]
    pub fn new(model: &str, advised: bool) -> Self {
        Self {
            which: if advised { Which::Beta } else { Which::Plain },
            model: model.to_string(),
            event: None,
            data: Vec::new(),
            message: Message::default(),
            last_block: -1,
            as_kotlin: false,
        }
    }

    /// The same, with Kotlin's faults B631 and B632: what the lane holds until they are mended there.
    #[must_use]
    pub fn as_kotlin(mut self) -> Self {
        self.as_kotlin = true;
        self
    }

    /// One line without its end: what it brings.
    ///
    /// # Errors
    ///
    /// The answer failed there; nothing more is read of it.
    pub fn line(&mut self, line: &str) -> Result<Vec<BackendEvent>, Wrong> {
        if !line.is_empty() {
            // A comment names no field.
            let (field, value) = line.split_once(':').unwrap_or((line, ""));
            let value = value.strip_prefix(' ').unwrap_or(value);
            match field {
                "event" => self.event = Some(value.to_string()),
                "data" => self.data.push(value.to_string()),
                _ => {}
            }
            return Ok(Vec::new());
        }
        let data = std::mem::take(&mut self.data).join("\n");
        match self.event.take().as_deref() {
            Some("error") => {
                let said = jackson::read(&data).ok().flatten().map(|(value, _)| value);
                let status = if self.as_kotlin { 200 } else { status_of(said.as_ref()) };
                Err(Wrong::Service(status, said))
            }
            Some(name) if NAMED.contains(&name) => self.event(&data),
            _ => Ok(Vec::new()),
        }
    }

    fn event(&mut self, data: &str) -> Result<Vec<BackendEvent>, Wrong> {
        let value = jackson::read(data).map_err(unread)?.map(|(value, _)| value);
        // Kotlin's library hands on no event at all, and what is thrown then says nothing but its name.
        let Some(value) = value.filter(|v| *v != Element::Null) else {
            return Err(Wrong::Thrown(Fault {
                kind: Some("NullPointerException".to_string()),
                message: None,
                illegal_state: false,
                cause: None,
            }));
        };
        self.message.accumulate(self.which, &value)?;
        if let Some(begun) = value.as_object().and_then(|o| o.get("content_block"))
            && anthropic_blocks::kind(&value) == "content_block_start"
            && self.takeover(begun)
        {
            // It names the model that served what follows.
            let to = required(begun.as_object(), ("to", Element::as_object));
            let model = to.and_then(|to| required(Some(to), ("model", Some)));
            // On the plain wire, which Kotlin's library knows no such block on, one that does not say so says nothing.
            if self.which == Which::Beta || model.is_ok() {
                self.message.begun()?.put("model", model?.clone());
            }
        }
        if anthropic_blocks::kind(&value) != "content_block_delta" {
            return Ok(Vec::new());
        }
        let event = value.as_object();
        let delta = required(event, ("delta", Some))?;
        let mut out = Vec::new();
        match anthropic_blocks::kind(delta) {
            "thinking_delta" => {
                let thought = required(delta.as_object(), ("thinking", words))?;
                if !thought.is_empty() {
                    out.push(BackendEvent::ReasoningDelta(thought.to_string()));
                }
            }
            "text_delta" => {
                let block = required(event, ("index", whole))?;
                if self.last_block >= 0 && block != self.last_block {
                    // Text blocks are paragraphs of their own once the turn is whole, so they are while it comes.
                    out.push(BackendEvent::TextDelta("\n\n".to_string()));
                }
                self.last_block = block;
                out.push(BackendEvent::TextDelta(required(delta.as_object(), ("text", words))?.to_string()));
            }
            _ => {}
        }
        Ok(out)
    }

    fn named(&self, block: &Element) -> bool {
        !anthropic_blocks::known(self.which, block).is_empty()
    }

    /// Whether this block marks where another model took over: Kotlin reads the mark on the advisor's wire alone.
    fn takeover(&self, block: &Element) -> bool {
        anthropic_blocks::kind(block) == "fallback" && (self.which == Which::Beta || !self.as_kotlin)
    }

    /// The answer's end: what is told then, its last the turn or why there is none.
    #[must_use]
    pub fn finish(&self, at: i64) -> Vec<BackendEvent> {
        let mut out = Vec::new();
        let last = self.finished(at, &mut out).unwrap_or_else(|why| failed(&why, &self.model));
        out.push(last);
        out
    }

    fn finished(&self, at: i64, out: &mut Vec<BackendEvent>) -> Result<BackendEvent, Wrong> {
        let begun = self.message.begun.as_ref().filter(|_| self.message.whole);
        let Some(begun) = begun else {
            return Err(thrown("IllegalStateException", "'message_stop' event not yet received."));
        };
        let mut blocks: Vec<&Element> = self.message.blocks.values().map(|b| &b.value).collect();
        if !self.as_kotlin {
            // One that has no name here cannot be sent back, and the answer is not lost for it.
            blocks = taken_over(&blocks).into_iter().filter(|b| self.takeover(b) || self.named(b)).collect();
        }
        let mut parts = Vec::new();
        for block in blocks.iter().copied() {
            let object = block.as_object();
            match anthropic_blocks::known(self.which, block) {
                "text" => parts.push(Part::of_text(required(object, ("text", words))?)),
                "server_tool_use" => out.push(self.tool_seen(object)?),
                "tool_use" => parts.push(Part::ToolUse(ToolUse {
                    input: object
                        .and_then(|o| o.get("input"))
                        .and_then(Element::as_object)
                        .cloned()
                        .unwrap_or_default(),
                    id: required(object, ("id", words))?.to_string(),
                    name: required(object, ("name", words))?.to_string(),
                    extra: None,
                    extra_from: String::new(),
                })),
                _ => {}
            }
        }
        let on = |b: &Element| if self.takeover(b) { Which::Beta } else { self.which };
        let kept: Result<Vec<_>, _> = blocks.iter().map(|b| anthropic_blocks::to_param(on(b), b)).collect();
        parts.push(Part::Opaque(Opaque {
            provider: if self.which == Which::Beta { advisor::PROVIDER } else { anthropic::PROVIDER }.to_string(),
            json: jackson::write(&Element::Array(kept.map_err(invalid)?)),
        }));
        let reason = word(Some(begun), "stop_reason")?.unwrap_or("end_turn");
        if reason == "model_context_window_exceeded"
            && !parts.iter().any(|p| matches!(p, Part::Text(_) | Part::ToolUse(_)))
        {
            return Ok(BackendEvent::Failed {
                message: "The conversation is over the model's context window.".to_string(),
                auth: false,
                retryable: false,
            });
        }
        let stop = stop_of(reason);
        if stop == StopReason::Refusal && !parts.iter().any(|p| matches!(p, Part::Text(_))) {
            parts.insert(0, Part::of_text("I can't help with that one."));
        }
        Ok(BackendEvent::Finished {
            stop,
            turn: Some(ChatTurn::new(Role::Assistant, parts, at)),
            usage: Some(self.usage()?),
            text: String::new(),
            served: optional(Some(begun), ("model", words)).ok().flatten().unwrap_or_default().to_string(),
        })
    }

    /// Anthropic's own search or page, run on its side, as a line in the chat.
    fn tool_seen(&self, block: Option<&Object>) -> Result<BackendEvent, Wrong> {
        let name = words(required(block, ("name", Some))?).ok_or_else(not_a_word)?;
        if self.which == Which::Beta && name == advisor::NAME {
            return Ok(BackendEvent::ToolSeen { name: ADVISOR_LINE.to_string(), summary: String::new() });
        }
        let input = block.and_then(|b| b.get("input")).and_then(Element::as_object);
        let of = |key: &str| input.and_then(|i| i.get(key));
        let what = match self.which {
            Which::Plain => of("query").and_then(Element::content).or_else(|| of("url").and_then(Element::content)),
            Which::Beta => of("query").or_else(|| of("url")).and_then(Element::content),
        };
        Ok(BackendEvent::ToolSeen {
            name: name.to_string(),
            summary: what.map(|w| format!("\u{201c}{w}\u{201d}")).unwrap_or_default(),
        })
    }

    /// What it spent; on the advisor's wire each call of the advisor's at the advisor's price.
    fn usage(&self) -> Result<Usage, Wrong> {
        let own = tokens(&self.message.usage, false)?;
        if self.which == Which::Plain {
            return Ok(own);
        }
        let mut advisors = Vec::new();
        for iteration in optional(Some(&self.message.usage), ("iterations", list))?.unwrap_or_default() {
            let object = iteration.as_object();
            let kind = object.and_then(|o| o.get("type")).and_then(words);
            if kind.ok_or_else(not_a_word)? == advisor::ITERATION {
                advisors.push(Iteration {
                    model: words(required(object, ("model", Some))?).ok_or_else(not_a_word)?.to_string(),
                    usage: tokens(object.unwrap_or(&Object::default()), true)?,
                });
            }
        }
        Ok(advisor::fold(anthropic::PROVIDER, &self.model, &own, &advisors))
    }
}

/// The four counts; a message's own cache counts may be unsaid, an iteration's not.
fn tokens(usage: &Object, all: bool) -> Result<Usage, Wrong> {
    let usage = Some(usage);
    let cache =
        |name| if all { required(usage, (name, whole)) } else { Ok(optional(usage, (name, whole))?.unwrap_or(0)) };
    Ok(Usage {
        input: required(usage, ("input_tokens", whole))?,
        output: required(usage, ("output_tokens", whole))?,
        cache_read: cache("cache_read_input_tokens")?,
        cache_write: cache("cache_creation_input_tokens")?,
        cost_usd: None,
        advisor_read: 0,
    })
}

// ---- The message ---------------------------------------------------------------------------------------------------------

impl Message {
    /// `accumulate(event)`.
    fn accumulate(&mut self, which: Which, event: &Element) -> Result<(), Wrong> {
        if self.whole {
            return Err(invalid("'message_stop' event already received."));
        }
        let object = event.as_object();
        match anthropic_blocks::kind(event) {
            "message_start" => {
                if self.begun.is_some() {
                    return Err(invalid("'message_start' event already received."));
                }
                let message = required(object, ("message", Element::as_object))?;
                self.usage = required(Some(message), ("usage", Element::as_object))?.clone();
                self.begun = Some(message.clone());
                Ok(())
            }
            "message_delta" => self.changed(which, object),
            "message_stop" => {
                self.begun()?;
                for block in self.blocks.values_mut() {
                    block.fold(which)?;
                }
                self.whole = true;
                Ok(())
            }
            "content_block_start" => self.block_started(object),
            "content_block_delta" => {
                let index = required(object, ("index", whole))?;
                let block = self.blocks.get_mut(&index).ok_or_else(|| not_started(index))?;
                block.add(which, required(object, ("delta", Some))?)
            }
            "content_block_stop" => {
                let index = required(object, ("index", whole))?;
                self.blocks.get_mut(&index).ok_or_else(|| not_started(index))?.stop(which, index)
            }
            _ => Err(invalid(anthropic_blocks::unknown(&which.named("RawMessageStreamEvent"), event))),
        }
    }

    fn begun(&mut self) -> Result<&mut Object, Wrong> {
        self.begun.as_mut().ok_or_else(|| invalid("'message_start' event not received."))
    }

    fn changed(&mut self, which: Which, event: Option<&Object>) -> Result<(), Wrong> {
        let delta = required(event, ("delta", Element::as_object))?;
        if let Some(reason) = delta.get("stop_reason") {
            let reason = reason.clone();
            self.begun()?.put("stop_reason", reason);
        }
        if delta.get("stop_details").is_some() {
            self.begun()?;
            optional(Some(delta), ("stop_details", Element::as_object))?;
        }
        if delta.get("stop_sequence").is_some() {
            self.begun()?;
            optional(Some(delta), ("stop_sequence", words))?;
        }
        optional(Some(delta), ("container", Element::as_object))?;
        self.begun()?;
        let usage = required(event, ("usage", Element::as_object))?;
        if usage.get("output_tokens").is_some() {
            let output = required(Some(usage), ("output_tokens", whole))?;
            self.usage.put("output_tokens", Element::literal(output.to_string()));
        }
        for name in ["input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"] {
            if let Some(count) = optional(Some(usage), (name, whole))? {
                self.usage.put(name, Element::literal(count.to_string()));
            }
        }
        for name in ["server_tool_use", "output_tokens_details"] {
            optional(Some(usage), (name, Element::as_object))?;
        }
        if which == Which::Beta
            && let Some(iterations) = optional(Some(usage), ("iterations", list))?
        {
            self.usage.put("iterations", Element::Array(iterations.to_vec()));
        }
        Ok(())
    }

    fn block_started(&mut self, event: Option<&Object>) -> Result<(), Wrong> {
        let index = required(event, ("index", whole))?;
        if self.blocks.contains_key(&index) {
            return Err(invalid(format!("Content block already started for index {index}.")));
        }
        let value = required(event, ("content_block", Some))?;
        self.blocks.insert(index, Block { value: value.clone(), words: None, input: None });
        Ok(())
    }
}

/// The status an error in the middle of a stream would have had at its start, by the kind it says it is.
fn status_of(said: Option<&Element>) -> u16 {
    let error = said.and_then(Element::as_object).and_then(|o| o.get("error"));
    match error.map_or("", anthropic_blocks::kind) {
        "invalid_request_error" => 400,
        "authentication_error" => 401,
        "billing_error" => 402,
        "permission_error" => 403,
        "not_found_error" => 404,
        "request_too_large" => 413,
        "rate_limit_error" => 429,
        "api_error" => 500,
        "timeout_error" => 504,
        "overloaded_error" => 529,
        _ => 200,
    }
}

/// What of an answer is the answer when another model took over in the middle of it, by the table of
/// <https://platform.claude.com/docs/en/build-with-claude/refusals-and-fallback/server-side-fallback/responses> ("Send the
/// turn back"): before the last `fallback` the words stay, and every such block in its place, and a search on Anthropic's
/// side with what it found; a call that model did not make is not run, and no thought of the one that declined is sent back.
fn taken_over<'a>(blocks: &[&'a Element]) -> Vec<&'a Element> {
    let field = |b: &Element, name: &str| b.as_object().and_then(|o| o.get(name)).cloned();
    let last = blocks.iter().rposition(|b| anthropic_blocks::kind(b) == "fallback").unwrap_or(0);
    let (before, after) = blocks.split_at(last);
    let stays = |b: &&&Element| match (anthropic_blocks::kind(b), field(b, "id"), field(b, "tool_use_id")) {
        ("text" | "fallback", ..) => true,
        ("server_tool_use", Some(id), _) => before.iter().any(|r| field(r, "tool_use_id").as_ref() == Some(&id)),
        (_, _, Some(of)) => {
            let call =
                |c: &&Element| anthropic_blocks::kind(c) == "server_tool_use" && field(c, "id").as_ref() == Some(&of);
            before.iter().any(call)
        }
        _ => false,
    };
    before.iter().filter(stays).chain(after).copied().collect()
}

fn not_started(index: i64) -> Wrong {
    invalid(format!("Content block not started for index {index}."))
}

impl Block {
    fn kind(&self, which: Which) -> &str {
        anthropic_blocks::known(which, &self.value)
    }

    /// Puts `value` in it under `key`.
    fn put(&mut self, key: &str, value: Element) {
        if let Element::Object(object) = &mut self.value {
            object.put(key, value);
        }
    }

    fn must_be(&self, which: Which, kind: &str) -> Result<(), Wrong> {
        if self.kind(which) == kind {
            Ok(())
        } else {
            Err(thrown("IllegalArgumentException", format!("Content block is not a {kind} block.")))
        }
    }

    fn add(&mut self, which: Which, delta: &Element) -> Result<(), Wrong> {
        let object = delta.as_object();
        match anthropic_blocks::kind(delta) {
            "text_delta" => {
                self.must_be(which, "text")?;
                self.words.get_or_insert_default().push_str(required(object, ("text", words))?);
            }
            "thinking_delta" => {
                self.must_be(which, "thinking")?;
                self.words.get_or_insert_default().push_str(required(object, ("thinking", words))?);
            }
            "input_json_delta" => {
                self.input.get_or_insert_default().push_str(required(object, ("partial_json", words))?);
            }
            "citations_delta" => {
                self.must_be(which, "text")?;
                let citation = required(object, ("citation", Some))?;
                anthropic_blocks::citation(citation).map_err(invalid)?;
                let mut held = match self.value.as_object().and_then(|o| o.get("citations")) {
                    None => Vec::new(),
                    Some(Element::Array(held)) => held.clone(),
                    Some(other) => {
                        let class = match other {
                            Element::Null => "JsonNull",
                            Element::Object(_) => "JsonObject",
                            Element::Primitive { is_string: true, .. } => "JsonString",
                            Element::Primitive { content, .. } if matches!(content.as_str(), "true" | "false") => {
                                "JsonBoolean"
                            }
                            _ => "JsonNumber",
                        };
                        let why = format!("`citations` is not a known type: {class}");
                        return Err(thrown("IllegalStateException", why));
                    }
                };
                held.push(citation.clone());
                self.put("citations", Element::Array(held));
            }
            "signature_delta" => {
                self.must_be(which, "thinking")?;
                let signature = required(object, ("signature", words))?;
                self.put("signature", Element::string(signature));
            }
            _ => {}
        }
        Ok(())
    }

    /// Its words put in it.
    fn fold(&mut self, which: Which) -> Result<(), Wrong> {
        let Some(added) = self.words.take() else { return Ok(()) };
        let key = if self.kind(which) == "text" { "text" } else { "thinking" };
        let before = required(self.value.as_object(), (key, words))?;
        let all = format!("{before}{added}");
        self.put(key, Element::string(all));
        Ok(())
    }

    fn stop(&mut self, which: Which, index: i64) -> Result<(), Wrong> {
        self.fold(which)?;
        if !matches!(self.kind(which), "tool_use" | "server_tool_use") {
            return Ok(());
        }
        let input = self.input.as_ref().ok_or_else(|| invalid(format!("Missing input JSON for index {index}.")))?;
        // A stream cut off in the middle of a call still says why it stopped.
        let read = match jackson::read(input) {
            Ok(Some((Element::Object(object), _))) => object,
            _ => Object::default(),
        };
        self.put("input", Element::Object(read));
        Ok(())
    }
}

/// `models().list()`: one page of the models a key can use, and where the next begins.
///
/// # Errors
///
/// It did not read.
pub fn models(body: &str) -> Result<(Vec<String>, Option<String>), Wrong> {
    let page = jackson::read(body).map_err(unread)?.map(|(page, _)| page);
    let page = page.as_ref().and_then(Element::as_object).ok_or_else(|| invalid("Error reading response"))?;
    let data = optional(Some(page), ("data", list))?.unwrap_or_default();
    let ids: Result<Vec<_>, _> =
        data.iter().map(|m| required(m.as_object(), ("id", words)).map(str::to_string)).collect();
    let yes = |e: &Element| match e {
        Element::Primitive { content, is_string: false } => content.parse::<bool>().ok(),
        _ => None,
    };
    let more = !data.is_empty() && optional(Some(page), ("has_more", yes))? != Some(false);
    let next = if more { optional(Some(page), ("last_id", words))?.map(str::to_string) } else { None };
    Ok((ids?, next))
}
