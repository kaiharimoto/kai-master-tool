//! Anthropic's stream read as Kotlin reads it through the official library: the lines into events (`SseHandler.kt`), the
//! events into one message (`MessageAccumulator`, `BetaMessageAccumulator`), and that into what the app is told
//! (`AnthropicBackend.turn`, `advisorTurn`) and what the next request sends back.
//!
//! An event the library has no name for is passed over; one it knows with something in it that it does not fails the
//! answer, in the library's words. So does a stream that ends before its message does.
//! An error in the middle of a stream is what it says it is, and not an answer of 200 ([`anthropic_models::status`]); an
//! answer another model took over is read by [`fallback_blocks`], and a block of no known name is let go of.
//!
//! Parity lane: `anthropic-stream`.

use std::collections::BTreeMap;

use super::anthropic;
use super::anthropic_blocks::{self, Which};
use super::anthropic_models;
use super::fallback_blocks;
use super::jackson::{self, Unread};
use super::provider_trouble::{self, AnswerSoFar};
use super::unreachable::{self, Fault};
use crate::ai::advisor::{self, Iteration};
use crate::ai::agent_loop::BackendEvent;
use crate::ai::chat::{ChatTurn, Opaque, Part, Role, StopReason, ToolUse, Usage};
use crate::ai::long_to_double;
use crate::ai::providers::prices;
use crate::json::{self, Element, Object};

/// `ADVISOR_LINE`: what the chat says when Ai consulted its advisor.
const ADVISOR_LINE: &str = "Consulted its advisor";
/// The kind the API reports the tokens of a model under that took over from one that declined.
const TOOK_OVER: &str = "fallback_message";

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

/// The same, with what broke it under it.
#[must_use]
pub fn broken_off_by(message: &str, cause: Fault) -> Wrong {
    let Wrong::Thrown(fault) = broken_off(message) else { return broken_off(message) };
    Wrong::Thrown(Fault { cause: Some(Box::new(cause)), ..fault })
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

/// `failed(t, model)`: a failed request in words, and whether to try again. `base` is where the connection asks, which is what
/// did not answer when the network fails (B633).
#[must_use]
pub fn failed(why: &Wrong, model: &str, base: Option<&str>) -> BackendEvent {
    let (message, auth, retryable) = match why {
        Wrong::Service(status, body) => {
            let error = body.as_ref().and_then(Element::as_object).and_then(|o| o.get("error"));
            let status = anthropic_models::status(*status, error.map_or("", anthropic_blocks::kind));
            // Its words, and not the whole of what it sent (B1171).
            let body = match body {
                Some(Element::Primitive { content, is_string: true }) => content.clone(),
                Some(Element::Null) | None => String::new(),
                Some(body) => jackson::write(body),
            };
            let said = provider_trouble::said(&body);
            let empty = provider_trouble::no_credit(i32::from(status), error.and_then(Element::as_object));
            let worded =
                |before: String| provider_trouble::worded_when(&before, i32::from(status), said.as_deref(), empty);
            match status {
                401 => (worded(format!("Anthropic did not accept the key ({status})")), true, false),
                403 => (worded(format!("The key cannot use {model} ({status})")), true, false),
                429 => ("Anthropic is rate-limiting this key; try again in a moment.".to_string(), false, true),
                _ => (worded(format!("Anthropic answered {status}")), false, status >= 500),
            }
        }
        Wrong::Thrown(t) if unreachable::is_network(t) => {
            // The library's own words say only that a request failed: what it was is under them.
            let t = std::iter::successors(Some(t), |t| t.cause.as_deref()).take(6).last().unwrap_or(t);
            let kind = t.kind.as_deref();
            (unreachable::say(anthropic::home(base), t.message.as_deref().or(kind), kind), false, true)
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
    so_far: AnswerSoFar,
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
            so_far: AnswerSoFar::default(),
        }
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
            Some("error") => Err(Wrong::Service(200, jackson::read(&data).ok().flatten().map(|(value, _)| value))),
            Some(name) if NAMED.contains(&name) => self.event(&data),
            _ => Ok(Vec::new()),
        }
    }

    /// Whether the answer said that it is over: nothing comes after that, and how its line ends then is nothing to it.
    #[must_use]
    pub fn done(&self) -> bool {
        self.message.whole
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
            && self.which == Which::Beta
            && anthropic_blocks::kind(begun) == fallback_blocks::TYPE
        {
            // It names the model that served what follows.
            let to = required(begun.as_object(), ("to", Element::as_object))?;
            let model = required(Some(to), ("model", Some))?.clone();
            self.message.begun()?.put("model", model);
        }
        self.counts(&value);
        match anthropic_blocks::kind(&value) {
            "content_block_delta" => {}
            "message_start" | "message_delta" => {
                return Ok(self.so_far.usage.clone().map(BackendEvent::Begun).into_iter().collect());
            }
            _ => return Ok(Vec::new()),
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
                self.so_far.said = true;
                out.push(BackendEvent::TextDelta(required(delta.as_object(), ("text", words))?.to_string()));
            }
            _ => {}
        }
        Ok(out)
    }

    /// How far it has come, by what `event` says of it.
    fn counts(&mut self, event: &Element) {
        match anthropic_blocks::kind(event) {
            "message_start" => self.so_far.usage = self.usage().ok(),
            "content_block_start" => self.so_far.begun = true,
            "message_delta" => {
                let of = event.as_object().and_then(|o| o.get("usage")).and_then(Element::as_object);
                if let Ok(output) = required(of, ("output_tokens", whole)) {
                    if let Some(usage) = &mut self.so_far.usage {
                        usage.output = output;
                    }
                    self.so_far.whole = true;
                }
            }
            _ => {}
        }
    }

    /// Why it failed there, as it is told: what it had cost first. `failure` says it in words, but for a line lost in the middle.
    #[must_use]
    pub fn lost(&self, why: &Wrong, failure: BackendEvent) -> Vec<BackendEvent> {
        let line = self.so_far.begun && matches!(why, Wrong::Thrown(t) if unreachable::is_network(t));
        let failure = if line { self.so_far.broke_off() } else { failure };
        self.so_far.lost().into_iter().chain([failure]).collect()
    }

    /// `goingBack(block)`: one of its blocks as the next request sends it back. The library has no name for a `fallback`
    /// block on the plain wire; any other it does not know is let go of: an empty one.
    fn going_back(&self, block: &Element) -> Object {
        let is = |b: &Element| anthropic_blocks::kind(b) == fallback_blocks::TYPE;
        let sent = match anthropic_blocks::to_param(self.which, block) {
            Ok(sent) => sent,
            Err(_) if is(block) => block.clone(),
            Err(_) => return Object::default(),
        };
        match sent {
            Element::Object(sent) if is(block) => fallback_blocks::plain(&sent),
            Element::Object(sent) => sent,
            _ => Object::default(),
        }
    }

    /// The answer's end: what is told then, its last the turn or why there is none.
    #[must_use]
    pub fn finish(&self, at: i64) -> Vec<BackendEvent> {
        let mut out = Vec::new();
        match self.finished(at, &mut out) {
            Ok(last) => out.push(last),
            Err(why) => out.extend(self.lost(&why, failed(&why, &self.model, None))),
        }
        out
    }

    fn finished(&self, at: i64, out: &mut Vec<BackendEvent>) -> Result<BackendEvent, Wrong> {
        let begun = self.message.begun.as_ref().filter(|_| self.message.whole);
        let Some(begun) = begun else {
            // It ended before its end (B1173).
            out.extend(self.so_far.lost());
            return Ok(self.so_far.broke_off());
        };
        let mut content: Vec<Object> = self.message.blocks.values().map(|b| self.going_back(&b.value)).collect();
        let took_over = fallback_blocks::last(&content);
        let served = fallback_blocks::served_by(&content).map(str::to_string);
        let mut parts = Vec::new();
        for (at, block) in self.message.blocks.values().map(|b| &b.value).enumerate() {
            let object = block.as_object();
            match anthropic_blocks::known(self.which, block) {
                "text" => parts.push(Part::of_text(required(object, ("text", words))?)),
                "server_tool_use" => out.push(self.tool_seen(object)?),
                // What another model took over from is not run.
                "tool_use" if took_over.is_none_or(|last| at > last) => parts.push(Part::ToolUse(ToolUse {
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
        content.retain(|b| !b.is_empty());
        let kept = fallback_blocks::sent_back(content).into_iter().map(Element::Object).collect();
        parts.push(Part::Opaque(Opaque {
            provider: if self.which == Which::Beta { advisor::PROVIDER } else { anthropic::PROVIDER }.to_string(),
            json: json::to_text(&Element::Array(kept)),
        }));
        let reason = word(Some(begun), "stop_reason")?.unwrap_or("end_turn");
        if reason == "model_context_window_exceeded"
            && !parts.iter().any(|p| matches!(p, Part::Text(_) | Part::ToolUse(_)))
        {
            out.push(BackendEvent::Spent(self.usage()?));
            return Ok(BackendEvent::Failed {
                message: "The conversation is over the model's context window.".to_string(),
                auth: false,
                retryable: false,
            });
        }
        let stop = stop_of(reason);
        if stop == StopReason::Refusal
            && !parts.iter().any(|p| matches!(p, Part::Text(t) if !crate::kotlin::is_blank(&t.text)))
        {
            parts.retain(|p| !matches!(p, Part::Text(_)));
            parts.insert(0, Part::of_text(provider_trouble::REFUSED));
        }
        Ok(BackendEvent::Finished {
            stop,
            turn: Some(ChatTurn::new(Role::Assistant, parts, at)),
            usage: Some(self.usage()?),
            text: String::new(),
            served: served.unwrap_or_else(|| {
                optional(Some(begun), ("model", words)).ok().flatten().unwrap_or_default().to_string()
            }),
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

    /// What it spent. Its tokens say what it cost where one model answered and nothing else was done; else its cost is said with them.
    fn usage(&self) -> Result<Usage, Wrong> {
        let own = tokens(&self.message.usage, false)?;
        let (answered, tries) = self.tries();
        let searches = self.searches();
        let used = if self.which == Which::Plain && answered.is_none() && searches == 0 {
            return Ok(own);
        } else {
            let mut others = if self.which == Which::Plain { Vec::new() } else { self.advisors()? };
            others.extend(tries);
            advisor::fold(anthropic::PROVIDER, answered.unwrap_or(&self.model), &own, &others)
        };
        Ok(Usage { cost_usd: used.cost_usd.map(|cost| cost + long_to_double(searches) * prices::SEARCH), ..used })
    }

    /// How often Anthropic searched for it on its side.
    fn searches(&self) -> i64 {
        let own = self.message.usage.get("server_tool_use").and_then(Element::as_object);
        own.and_then(|own| own.get("web_search_requests")).and_then(Element::long_or_null).unwrap_or(0).max(0)
    }

    /// The model that answered, where another had to take over, and what each that declined before it used. The counts of the message are the
    /// last one's alone. Not every refusal is billed, and Anthropic may change which: each is counted, which is the most it can have cost.
    fn tries(&self) -> (Option<&str>, Vec<Iteration>) {
        let all = match self.message.usage.get("iterations") {
            Some(Element::Array(all)) => all.as_slice(),
            _ => &[],
        };
        let of = |e: &'_ Element, kind: &str| anthropic_blocks::kind(e) == kind;
        let all: Vec<&Element> = all.iter().filter(|e| of(e, "message") || of(e, TOOK_OVER)).collect();
        let Some(last) = all.iter().rposition(|e| of(e, TOOK_OVER)) else { return (None, Vec::new()) };
        let model = |e: &'_ Element| e.as_object().and_then(|o| o.get("model")).and_then(words).map(str::to_string);
        let answered = all[last].as_object().and_then(|o| o.get("model")).and_then(words);
        let declined = all[..last].iter().filter_map(|e| {
            let usage = tokens(e.as_object()?, false).ok()?;
            Some(Iteration { model: model(e).unwrap_or_else(|| self.model.clone()), usage })
        });
        (answered, declined.collect())
    }

    /// Each call of the advisor's, on its wire.
    fn advisors(&self) -> Result<Vec<Iteration>, Wrong> {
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
        Ok(advisors)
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
        if let Some(own) = usage.get("server_tool_use") {
            self.usage.put("server_tool_use", own.clone());
        }
        if which == Which::Beta
            && let Some(iterations) = optional(Some(usage), ("iterations", list))?
        {
            self.usage.put("iterations", Element::Array(iterations.to_vec()));
        } else if let Some(tries @ Element::Array(_)) = usage.get("iterations") {
            self.usage.put("iterations", tries.clone());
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
