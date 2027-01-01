//! `core/ai/wire/OpenAiChat.kt`: a Chat Completions request's body and the stream's reading, apart from HTTP.
//!
//! What a provider asked to be given back goes back to that kind of provider alone (`WireDialect`): `DeepSeek`'s
//! `reasoning_content` on every assistant turn when the request carries tools, and `Gemini`'s own keys on the calls and
//! messages it wrote, verbatim. A tool call's arguments go out as `JsonObject.toString()` writes them, which keeps a
//! number as the model wrote it (`1.50`), where a saved conversation writes it again (`1.5`).
//!
//! The stream reads `data:` lines, holding an event's lines until they read as a whole JSON object, and puts the text
//! and the tool calls (which arrive in pieces, keyed by index) back together. Where Kotlin's reading throws out of a
//! line (an `"error"` whose message is a list or an object, a usage count or a call's index that is one), the port
//! answers an error. A call that comes with no id is given one by the id maker the stream is made with: Kotlin's
//! default counts on a counter shared by every stream in the process, which no lane can hold, so the port asks for it.
//!
//! Parity lane: `ai-wire`.

use std::borrow::Cow;

use crate::json::{self, Element, Object};
use crate::kotlin;

use super::super::agent_loop::{BackendEvent, TurnRequest};
use super::super::chat::{ChatTurn, Part, Role, StopReason, ToolUse, Usage};
use super::super::queued;
use super::provider_trouble::{self, AnswerSoFar};
use super::wire_dialect;

/// `OpenAiEndpoint`: where an OpenAI-compatible Chat Completions endpoint is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenAiEndpoint {
    /// Up to and including `/v1`, no trailing slash.
    pub base_url: String,
    /// The key, when it has one.
    pub api_key: Option<String>,
    /// Extra headers.
    pub headers: Vec<(String, String)>,
    /// Sends `reasoning_effort`.
    pub sends_effort: bool,
    /// Asks for usage in the stream.
    pub stream_usage: bool,
    /// Which provider it is where the wire must differ, read from [`Self::base_url`]'s host.
    pub dialect: String,
}

impl OpenAiEndpoint {
    /// `OpenAiEndpoint(baseUrl)`, its dialect read from the address.
    #[must_use]
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.to_string(),
            api_key: None,
            headers: Vec::new(),
            sends_effort: false,
            stream_usage: true,
            dialect: wire_dialect::of(base_url).to_string(),
        }
    }
}

/// `OpenAiWire.STANDARD_CALL`: a tool call's keys the wire writes itself.
pub const STANDARD_CALL: &[&str] = &["index", "id", "type", "function"];

/// `OpenAiWire.STANDARD_MESSAGE`: a message's keys the wire reads or writes itself.
pub const STANDARD_MESSAGE: &[&str] = &[
    "role",
    "content",
    "reasoning_content",
    "reasoning",
    "tool_calls",
    "refusal",
    "function_call",
    "annotations",
    "audio",
    "name",
    "tool_call_id",
];

/// `OpenAiStream.BROKEN_ARGS`: the key a tool's input carries when its arguments did not arrive as JSON.
pub const BROKEN_ARGS: &str = "__unreadable_arguments";

fn s(text: &str) -> Element {
    Element::string(text)
}

fn yes() -> Element {
    Element::literal("true")
}

fn obj(entries: Vec<(&str, Element)>) -> Element {
    let mut o = Object::default();
    for (k, v) in entries {
        o.put(k, v);
    }
    Element::Object(o)
}

/// `OpenAiWire.contextBlock(text)`: the app's context set apart from the person's words.
#[must_use]
pub fn context_block(text: &str) -> String {
    format!("<app_context>\n{text}\n</app_context>")
}

/// `OpenAiWire.body(request, endpoint)`: the request's body.
#[must_use]
pub fn body(request: &TurnRequest, endpoint: &OpenAiEndpoint) -> Object {
    let mut out = Object::default();
    out.put("model", s(&request.model));
    out.put("stream", yes());
    if endpoint.stream_usage {
        out.put("stream_options", obj(vec![("include_usage", yes())]));
    }
    if endpoint.sends_effort && !kotlin::is_blank(&request.effort) {
        out.put("reasoning_effort", s(&request.effort));
    }
    out.put(
        "messages",
        Element::Array(messages(&request.system, &request.history, &endpoint.dialect, !request.tools.is_empty())),
    );
    if !request.tools.is_empty() {
        let tools = request
            .tools
            .iter()
            .map(|tool| {
                obj(vec![
                    ("type", s("function")),
                    (
                        "function",
                        obj(vec![
                            ("name", s(&tool.name)),
                            ("description", s(&tool.description)),
                            ("parameters", Element::Object(tool.schema.clone())),
                        ]),
                    ),
                ])
            })
            .collect();
        out.put("tools", Element::Array(tools));
        out.put("tool_choice", s("auto"));
    }
    out
}

/// `OpenAiWire.messages(system, history, dialect, tools)`: the conversation in `OpenAI`'s shape.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn messages(system: &str, history: &[ChatTurn], dialect: &str, tools: bool) -> Vec<Element> {
    let mut out = Vec::new();
    if !kotlin::is_blank(system) {
        out.push(obj(vec![("role", s("system")), ("content", s(system))]));
    }
    for turn in history {
        match turn.role {
            Role::User => {
                // Tool results are messages of their own, one per call, in order.
                for r in turn.tool_results() {
                    let content = if r.is_error { format!("Error: {}", r.content) } else { r.content.clone() };
                    out.push(obj(vec![
                        ("role", s("tool")),
                        ("tool_call_id", s(&r.id)),
                        ("content", s(&queued::appended(&content, &r.queued))),
                    ]));
                }
                let words: Vec<String> = turn
                    .parts
                    .iter()
                    .filter_map(|p| match p {
                        Part::Context(c) => Some(context_block(&c.text)),
                        Part::Text(t) => Some(t.text.clone()),
                        Part::Image(i) if i.data.is_none() => Some(i.missing().to_string()),
                        _ => None,
                    })
                    .collect();
                let pictures: Vec<_> = turn.images().into_iter().filter(|i| i.data.is_some()).collect();
                if !pictures.is_empty() {
                    let mut content = Vec::new();
                    if !words.is_empty() {
                        content.push(obj(vec![("type", s("text")), ("text", s(&words.join("\n\n")))]));
                    }
                    for p in pictures {
                        let url = format!("data:{};base64,{}", p.mime, p.data.as_deref().unwrap_or_default());
                        content.push(obj(vec![("type", s("image_url")), ("image_url", obj(vec![("url", s(&url))]))]));
                    }
                    out.push(obj(vec![("role", s("user")), ("content", Element::Array(content))]));
                } else if !words.is_empty() {
                    out.push(obj(vec![("role", s("user")), ("content", s(&words.join("\n\n")))]));
                }
            }
            // A turn that was all thought has nothing to send, and every server refuses {content: null} with no calls.
            Role::Assistant => {
                let text = turn.text();
                let calls = turn.tool_uses();
                if text.is_empty() && calls.is_empty() {
                    continue;
                }
                let mut m = Object::default();
                m.put("role", s("assistant"));
                m.put("content", if text.is_empty() { Element::Null } else { s(&text) });
                if dialect == wire_dialect::DEEPSEEK && tools {
                    let own = if turn.wire_from == wire_dialect::DEEPSEEK {
                        turn.reasoning.clone().unwrap_or_default()
                    } else {
                        String::new()
                    };
                    m.put("reasoning_content", s(&own));
                }
                if dialect == wire_dialect::GEMINI
                    && turn.wire_from == wire_dialect::GEMINI
                    && let Some(extra) = &turn.extra
                {
                    for (k, v) in extra.entries() {
                        if !STANDARD_MESSAGE.contains(&k) {
                            m.put(k, v.clone());
                        }
                    }
                }
                if !calls.is_empty() {
                    let written = calls
                        .iter()
                        .map(|c| {
                            let mut call = Object::default();
                            call.put("id", s(&c.id));
                            call.put("type", s("function"));
                            call.put(
                                "function",
                                obj(vec![
                                    ("name", s(&c.name)),
                                    ("arguments", s(&json::to_text(&Element::Object(c.input.clone())))),
                                ]),
                            );
                            // The call's own keys, verbatim, on this call, to its own kind alone.
                            if !dialect.is_empty()
                                && c.extra_from == dialect
                                && dialect == wire_dialect::GEMINI
                                && let Some(extra) = &c.extra
                            {
                                for (k, v) in extra.entries() {
                                    if !STANDARD_CALL.contains(&k) {
                                        call.put(k, v.clone());
                                    }
                                }
                            }
                            Element::Object(call)
                        })
                        .collect();
                    m.put("tool_calls", Element::Array(written));
                }
                out.push(Element::Object(m));
            }
        }
    }
    out
}

/// `OpenAiWire.merge(a, b)`: `b` merged into `a`, objects key by key, deeper objects merged, anything else `b`'s.
#[must_use]
pub fn merge(a: Option<&Object>, b: &Object) -> Object {
    let Some(a) = a else { return b.clone() };
    let mut out = a.clone();
    for (k, v) in b.entries() {
        let merged = match (out.get(k), v) {
            (Some(Element::Object(was)), Element::Object(now)) => Element::Object(merge(Some(was), now)),
            _ => v.clone(),
        };
        out.put(k, merged);
    }
    out
}

/// `(e as? JsonPrimitive)?.contentOrNull`.
fn content_or_null(e: &Element) -> Option<&str> {
    match e {
        Element::Primitive { content, .. } => Some(content),
        _ => None,
    }
}

/// `e.jsonPrimitive`: the primitive, null included; kotlinx throws for a list or an object.
fn primitive(e: &Element) -> Result<&Element, String> {
    match e {
        Element::Null | Element::Primitive { .. } => Ok(e),
        _ => Err(format!("{} is not a JsonPrimitive", json::to_text(e))),
    }
}

/// `JsonPrimitive.longOrNull`: the text read as kotlinx reads a whole number, space round it allowed.
fn long_or_null(e: &Element) -> Option<i64> {
    let Element::Primitive { content, .. } = e else { return None };
    json::decode_long(&Element::literal(content.trim_matches([' ', '\n', '\r', '\t']))).ok()
}

/// `OpenAiWire.modelIds(body)`: the model ids a `/models` answer lists.
#[must_use]
pub fn model_ids(body: &str) -> Vec<String> {
    let Ok(root) = json::parse_strict(body) else { return Vec::new() };
    let list = match &root {
        Element::Object(o) => o.get("data").or_else(|| o.get("models")).unwrap_or(&root),
        _ => &root,
    };
    let Element::Array(items) = list else { return Vec::new() };
    let mut out = Vec::new();
    for item in items {
        match item {
            Element::Object(o) => {
                let Some(id) = o.get("id").or_else(|| o.get("name")).or_else(|| o.get("model")) else { continue };
                // `.jsonPrimitive` throws on a list or an object, and the whole answer reads as none.
                let Ok(p) = primitive(id) else { return Vec::new() };
                if let Some(c) = content_or_null(p) {
                    out.push(c.strip_prefix("models/").unwrap_or(c).to_string());
                }
            }
            other => {
                if let Some(c) = content_or_null(other) {
                    out.push(c.to_string());
                }
            }
        }
    }
    out
}

/// `OpenAiWire.errorMessage(status, body)`: the error a failed answer carries, in words. Google sends its own inside a
/// list of one.
#[must_use]
pub fn error_message(status: i32, body: &str) -> String {
    let said = provider_trouble::said(body);
    let no_credit = provider_trouble::no_credit_in(status, body);
    provider_trouble::worded_when(&format!("HTTP {status}"), status, said.as_deref(), no_credit)
}

/// One call as its pieces arrive.
#[derive(Debug, Clone, Default)]
struct Call {
    id: Option<String>,
    name: String,
    args: String,
    halves: Joiner,
    extra: Option<Object>,
}

/// Where the halves of a pair of `\uXXXX` escapes stand while the pair is apart: the last 2,048 private code points, which
/// no provider writes. Kotlin's text holds half a character and joins the halves by itself; Rust's cannot hold one.
const HALVES: u32 = 0x0010_F800;

/// `data` with every `\uXXXX` escape that is half a character, its other half not beside it, kept as one of [`HALVES`].
fn keep_halves(data: &str) -> Cow<'_, str> {
    let unit = |at: usize| {
        let digits = data.get(at..at + 6)?.strip_prefix("\\u")?;
        u32::from_str_radix(digits, 16).ok().filter(|_| digits.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    let mut out = String::new();
    let (mut at, mut from) = (0, 0);
    while let Some(slash) = data[at..].find('\\').map(|i| at + i) {
        // Past the escape: `\\` is one, so what follows it begins no other.
        at = slash + 1 + data[slash + 1..].chars().next().map_or(0, char::len_utf8);
        let Some(half @ 0xD800..0xE000) = unit(slash) else { continue };
        at = slash + 6;
        if half < 0xDC00 && matches!(unit(at), Some(0xDC00..0xE000)) {
            at += 6;
        } else if let Some(kept) = char::from_u32(HALVES + half - 0xD800) {
            out.push_str(&data[from..slash]);
            out.push(kept);
            from = at;
        }
    }
    if from == 0 {
        return Cow::Borrowed(data);
    }
    out.push_str(&data[from..]);
    Cow::Owned(out)
}

/// The half that `c` keeps, as [`keep_halves`] wrote it.
fn half(c: char) -> Option<u32> {
    u32::from(c).checked_sub(HALVES).map(|at| 0xD800 + at)
}

/// Text no more of which is to come: a half left alone is `?`, as it is written.
fn whole(text: &str) -> String {
    text.chars().map(|c| if half(c).is_some() { '?' } else { c }).collect()
}

/// Puts together a character that a server cut between two pieces of one text, as JavaScript cuts them.
#[derive(Debug, Clone, Default)]
struct Joiner {
    held: Option<u32>,
}

impl Joiner {
    /// `piece` with the half held before it, less a first half that ends it.
    fn feed(&mut self, piece: &str) -> String {
        let mut out = String::with_capacity(piece.len());
        for c in piece.chars() {
            let half = half(c);
            let joined = self.held.take().map(|first| {
                let second = half.filter(|h| *h >= 0xDC00)?;
                char::from_u32(0x1_0000 + ((first - 0xD800) << 10) + (second - 0xDC00))
            });
            match (joined, half) {
                (Some(Some(c)), _) => out.push(c),
                (alone, half) => {
                    if alone.is_some() {
                        out.push('?');
                    }
                    match half {
                        Some(first @ 0xD800..0xDC00) => self.held = Some(first),
                        Some(_) => out.push('?'),
                        None => out.push(c),
                    }
                }
            }
        }
        out
    }

    /// What is left at the end.
    fn flush(&mut self) -> &'static str {
        if self.held.take().is_some() { "?" } else { "" }
    }
}

/// `ThinkSplitter`: a model's words split from its `<think>…</think>` reasoning as they stream, a possible tag's first
/// letters held back until the next delta says what they are.
#[derive(Debug, Clone, Default)]
pub struct ThinkSplitter {
    inside: bool,
    held: String,
}

const OPEN: &str = "<think>";
const CLOSE: &str = "</think>";

impl ThinkSplitter {
    /// `feed(delta)`: the words and the reasoning in `delta`, as far as they can be told apart yet.
    pub fn feed(&mut self, delta: &str) -> (String, String) {
        self.held.push_str(delta);
        let mut words = String::new();
        let mut reasoning = String::new();
        loop {
            let tag = if self.inside { CLOSE } else { OPEN };
            if let Some(at) = self.held.find(tag) {
                if self.inside { &mut reasoning } else { &mut words }.push_str(&self.held[..at]);
                self.held.drain(..at + tag.len());
                self.inside = !self.inside;
                continue;
            }
            // Keep back only what could still become the tag.
            let keep =
                (1..tag.len()).rev().find(|n| self.held.len() >= *n && self.held.ends_with(&tag[..*n])).unwrap_or(0);
            let cut = self.held.len() - keep;
            if self.inside { &mut reasoning } else { &mut words }.push_str(&self.held[..cut]);
            self.held.drain(..cut);
            break;
        }
        (words, reasoning)
    }

    /// `flush()`: what is left at the end of the stream, words or reasoning as it stood.
    pub fn flush(&mut self) -> (String, String) {
        let rest = std::mem::take(&mut self.held);
        if self.inside { (String::new(), rest) } else { (rest, String::new()) }
    }
}

/// `OpenAiStream`: a Chat Completions stream read line by line.
pub struct OpenAiStream {
    new_id: Box<dyn FnMut() -> String>,
    dialect: String,
    text: String,
    reasoning: String,
    message_extra: Option<Object>,
    /// The calls in the order they began, each under the index it came with; the last of an index is the one it stands for.
    calls: Vec<(i32, Call)>,
    finish: Option<String>,
    so_far: AnswerSoFar,
    served: String,
    done: bool,
    error: Option<String>,
    passing: Option<i32>,
    no_credit: bool,
    pending: String,
    think: ThinkSplitter,
    said: Joiner,
    thought: Joiner,
}

impl OpenAiStream {
    /// `OpenAiStream(newId, dialect)`: `new_id` names a call that came with no id.
    #[must_use]
    pub fn new(new_id: Box<dyn FnMut() -> String>, dialect: &str) -> Self {
        Self {
            new_id,
            dialect: dialect.to_string(),
            text: String::new(),
            reasoning: String::new(),
            message_extra: None,
            calls: Vec::new(),
            finish: None,
            so_far: AnswerSoFar::default(),
            served: String::new(),
            done: false,
            error: None,
            passing: None,
            no_credit: false,
            pending: String::new(),
            think: ThinkSplitter::default(),
            said: Joiner::default(),
            thought: Joiner::default(),
        }
    }

    /// `done`: whether the server said the answer is over: `[DONE]`, after which nothing comes, though the connection may stay
    /// open.
    #[must_use]
    pub fn done(&self) -> bool {
        self.done
    }

    /// `soFar`: how far it has come: what a failure says it had cost.
    #[must_use]
    pub fn so_far(&self) -> &AnswerSoFar {
        &self.so_far
    }

    /// `line(raw)`: what one line of the stream adds, as events to pass on.
    ///
    /// # Errors
    ///
    /// Where Kotlin's reading throws out of the line: a value read as a primitive that is a list or an object.
    pub fn line(&mut self, raw: &str) -> Result<Vec<BackendEvent>, String> {
        let line = kotlin::trim(raw);
        if line.is_empty() {
            // A blank line ends an event: whatever it held is read now, or let go.
            let held = std::mem::take(&mut self.pending);
            return if kotlin::is_blank(&held) { Ok(Vec::new()) } else { Ok(self.chunk(&held)?.unwrap_or_default()) };
        }
        let Some(data) = line.strip_prefix("data:") else { return Ok(Vec::new()) };
        let data = kotlin::trim(data);
        if data == "[DONE]" {
            self.done = true;
            self.pending.clear();
            return Ok(Vec::new());
        }
        // A whole JSON on its own line wins over a stray line held before it.
        if !self.pending.is_empty()
            && let Some(read) = self.chunk(data)?
        {
            self.pending.clear();
            return Ok(read);
        }
        if !self.pending.is_empty() {
            self.pending.push('\n');
        }
        self.pending.push_str(data);
        let held = self.pending.clone();
        let Some(read) = self.chunk(&held)? else { return Ok(Vec::new()) };
        self.pending.clear();
        Ok(read)
    }

    /// One event's JSON, read; none while it is not whole yet.
    #[allow(clippy::too_many_lines)]
    fn chunk(&mut self, data: &str) -> Result<Option<Vec<BackendEvent>>, String> {
        if kotlin::is_blank(data) {
            return Ok(Some(Vec::new()));
        }
        let Ok(Element::Object(chunk)) = json::parse_strict(&keep_halves(data)) else { return Ok(None) };
        // `"error": null` beside a piece of the answer says that there is none (B407).
        if let Some(e) = chunk.get("error").filter(|e| !matches!(e, Element::Null)) {
            let message = match e {
                Element::Object(o) => o.get("message").map(primitive).transpose()?.and_then(content_or_null),
                _ => None,
            };
            self.passing = e.as_object().and_then(provider_trouble::passing);
            self.no_credit = provider_trouble::no_credit(0, e.as_object());
            let words = message.map_or_else(|| json::to_text(e), str::to_string);
            self.error = Some(provider_trouble::flat(&whole(&words)));
            return Ok(Some(Vec::new()));
        }
        if let Some(model) = chunk.get("model").and_then(content_or_null).filter(|m| !kotlin::is_blank(m)) {
            self.served = whole(model);
        }
        if let Some(Element::Object(u)) = chunk.get("usage") {
            let read = |e: Option<&Element>| -> Result<i64, String> {
                Ok(e.map(primitive).transpose()?.and_then(long_or_null).unwrap_or(0))
            };
            let of_it =
                |key: &str| u.get("prompt_tokens_details").and_then(Element::as_object).and_then(|d| d.get(key));
            let prompt = read(u.get("prompt_tokens"))?;
            let (cache_read, cache_write) = (read(of_it("cached_tokens"))?, read(of_it("cache_write_tokens"))?);
            // OpenAI counts what it read from its cache and wrote to it inside the prompt's; kept apart here, as Anthropic does.
            // Google and Grok say what was thought in the total alone, and it is paid for as what was written.
            let thought_too = read(u.get("total_tokens"))?.saturating_sub(prompt);
            self.so_far.usage = Some(Usage {
                // A server may count what it kept beside the prompt, and not in it.
                input: prompt.wrapping_sub(cache_read).wrapping_sub(cache_write).max(0),
                output: read(u.get("completion_tokens"))?.max(thought_too),
                cache_read,
                cache_write,
                cost_usd: (self.dialect == wire_dialect::XAI).then(|| ticks(u)).flatten(),
                ..Usage::default()
            });
        }
        let mut out = Vec::new();
        let Some(Element::Array(choices)) = chunk.get("choices") else { return Ok(Some(out)) };
        for choice in choices {
            let Element::Object(choice) = choice else { continue };
            if let Some(finish) = choice.get("finish_reason").and_then(content_or_null) {
                self.finish = Some(finish.to_string());
                self.so_far.whole = true;
            }
            let Some(Element::Object(delta)) = choice.get("delta").or_else(|| choice.get("message")) else { continue };
            // A reasoning model's thinking, where the server sends it apart: shown, not said.
            if let Some(thought) = delta
                .get("reasoning_content")
                .or_else(|| delta.get("reasoning"))
                .and_then(content_or_null)
                .filter(|t| !t.is_empty())
            {
                self.so_far.begun = true;
                let piece = self.thought.feed(thought);
                if self.dialect == wire_dialect::DEEPSEEK && delta.get("reasoning_content").is_some() {
                    self.reasoning.push_str(&piece);
                }
                if !piece.is_empty() {
                    out.push(BackendEvent::ReasoningDelta(piece));
                }
            }
            // The provider's own keys on the message, kept verbatim to send back to it.
            if self.dialect == wire_dialect::GEMINI {
                let own = own_keys(delta, STANDARD_MESSAGE);
                if !own.is_empty() {
                    self.message_extra = Some(merge(self.message_extra.as_ref(), &own));
                }
            }
            if let Some(content) = delta.get("content").and_then(content_or_null).filter(|c| !c.is_empty()) {
                self.so_far.begun = true;
                let (words, thought) = self.think.feed(&self.said.feed(content));
                if !thought.is_empty() {
                    out.push(BackendEvent::ReasoningDelta(thought));
                }
                if !words.is_empty() {
                    self.text.push_str(&words);
                    self.so_far.said = true;
                    out.push(BackendEvent::TextDelta(words));
                }
            }
            if let Some(Element::Array(calls)) = delta.get("tool_calls") {
                for (position, call) in calls.iter().enumerate() {
                    let Element::Object(call) = call else { continue };
                    self.so_far.begun = true;
                    let given = call.get("index").map(primitive).transpose()?.and_then(Element::int_or_null);
                    let index = given.unwrap_or_else(|| i32::try_from(position).unwrap_or(i32::MAX));
                    let id = call.get("id").and_then(content_or_null).filter(|id| !kotlin::is_blank(id)).map(whole);
                    let name = call.get("function").and_then(Element::as_object).and_then(|f| f.get("name"));
                    let named = name.and_then(content_or_null).is_some_and(|name| !kotlin::is_blank(name));
                    // Some servers give every call of an answer one index: another id with a name of its own is another call
                    // (B1176).
                    let same = |slot: &Call| !named || id.is_none() || slot.id.is_none() || slot.id == id;
                    let at = self.calls.iter().rposition(|(i, _)| *i == index).filter(|at| same(&self.calls[*at].1));
                    let at = at.unwrap_or_else(|| {
                        self.calls.push((index, Call::default()));
                        self.calls.len() - 1
                    });
                    let slot = &mut self.calls[at].1;
                    if id.is_some() {
                        slot.id = id;
                    }
                    // Keys beyond the standard ones (Gemini's thought signature), merged across pieces.
                    if self.dialect == wire_dialect::GEMINI {
                        let own = own_keys(call, STANDARD_CALL);
                        if !own.is_empty() {
                            slot.extra = Some(merge(slot.extra.as_ref(), &own));
                        }
                    }
                    if let Some(Element::Object(f)) = call.get("function") {
                        // Some servers say the whole name again with every piece of the arguments: it is one name.
                        if let Some(name) =
                            f.get("name").and_then(content_or_null).map(whole).filter(|n| *n != slot.name)
                        {
                            slot.name.push_str(&name);
                        }
                        match f.get("arguments") {
                            Some(Element::Primitive { content, .. }) => slot.args.push_str(&slot.halves.feed(content)),
                            Some(a @ Element::Object(_)) => slot.args.push_str(&whole(&json::to_text(a))),
                            _ => {}
                        }
                    }
                }
            }
        }
        Ok(Some(out))
    }

    /// `finish(at)`: the whole answer, once the stream has ended.
    pub fn finish(&mut self, at: i64) -> BackendEvent {
        if let Some(error) = &self.error {
            let message = self.passing.map_or_else(
                || provider_trouble::worded_when(error, 0, None, self.no_credit),
                |status| {
                    let before = format!("The provider answered {status}");
                    provider_trouble::worded_when(&before, status, Some(error), self.no_credit || status == 402)
                },
            );
            return BackendEvent::Failed { message, auth: false, retryable: self.passing.is_some() && !self.no_credit };
        }
        let (rest, _) = self.think.flush();
        self.text.push_str(&rest);
        self.text.push_str(self.said.flush());
        self.reasoning.push_str(self.thought.flush());
        for (_, call) in &mut self.calls {
            let alone = call.halves.flush();
            call.args.push_str(alone);
        }
        let dialect = self.dialect.clone();
        // Neither a `[DONE]` nor a reason to have finished: the connection closed half way through the answer.
        let finish = self.finish.as_deref().unwrap_or_default();
        let refused = finish == "content_filter";
        let broke = !self.done && kotlin::is_blank(finish);
        let mut uses = Vec::new();
        for (at, (_, c)) in self.calls.iter().enumerate() {
            if kotlin::is_blank(&c.name) {
                continue;
            }
            // A call the cut may have reached before its arguments is not one without any.
            let input = parse_args(&c.args, at + 1 == self.calls.len() && (broke || refused || finish == "length"));
            // One id for two calls answers neither for certain: the second is given one of its own (B1176).
            let taken = |id: &String| uses.iter().any(|u: &ToolUse| u.id == *id);
            let id = c.id.clone().filter(|id| !taken(id)).unwrap_or_else(|| (self.new_id)());
            let extra_from = if c.extra.is_some() { dialect.clone() } else { String::new() };
            uses.push(ToolUse { id, name: c.name.clone(), input, extra: c.extra.clone(), extra_from });
        }
        let silent = kotlin::is_blank(&self.text);
        // Closed before a word of the answer: nothing to keep, and nothing said twice if it is asked again (B1173).
        if broke && silent && uses.is_empty() {
            return self.so_far.broke_off();
        }
        if refused && silent {
            self.text = provider_trouble::REFUSED.to_string();
        }
        let mut parts = Vec::new();
        if !self.text.is_empty() {
            parts.push(Part::of_text(&self.text));
        }
        let any_extra = uses.iter().any(|u| u.extra.is_some());
        parts.extend(uses.into_iter().map(Part::ToolUse));
        let has_uses = parts.iter().any(|p| matches!(p, Part::ToolUse(_)));
        let stop = if refused {
            // What was refused is not run, though it asked for tools before (B1170).
            StopReason::Refusal
        } else if has_uses {
            StopReason::ToolUse
        } else {
            match finish {
                "length" => StopReason::MaxTokens,
                _ if broke => StopReason::MaxTokens,
                _ => StopReason::End,
            }
        };
        let own = (dialect == wire_dialect::DEEPSEEK && !self.reasoning.is_empty())
            || (dialect == wire_dialect::GEMINI && self.message_extra.is_some());
        let mut turn = ChatTurn::new(Role::Assistant, parts, at);
        turn.wire_from =
            if own || any_extra || dialect == wire_dialect::DEEPSEEK { dialect.clone() } else { String::new() };
        turn.reasoning =
            (dialect == wire_dialect::DEEPSEEK && !self.reasoning.is_empty()).then(|| self.reasoning.clone());
        turn.extra.clone_from(&self.message_extra);
        BackendEvent::Finished {
            stop,
            turn: Some(turn),
            usage: self.so_far.usage.clone(),
            text: String::new(),
            served: self.served.clone(),
        }
    }
}

fn settled(e: &Element) -> Element {
    match e {
        Element::Primitive { content, is_string: true } => Element::string(whole(content)),
        Element::Array(items) => Element::Array(items.iter().map(settled).collect()),
        Element::Object(o) => {
            let mut out = Object::default();
            for (k, v) in o.entries() {
                out.put(k, settled(v));
            }
            Element::Object(out)
        }
        other => other.clone(),
    }
}

/// What Grok says itself that a request cost, its searches and all: in parts of a dollar, ten thousand million to one. Nothing where it says
/// none, for some of its models do not.
fn ticks(usage: &Object) -> Option<f64> {
    let ticks = usage.get("cost_in_usd_ticks").and_then(long_or_null).filter(|ticks| *ticks > 0)?;
    Some(super::super::long_to_double(ticks) / 1e10)
}

/// An object's keys but `standard`, in their order.
fn own_keys(o: &Object, standard: &[&str]) -> Object {
    let mut out = Object::default();
    for (k, v) in o.entries() {
        if !standard.contains(&k) {
            out.put(k, settled(v));
        }
    }
    out
}

/// `parseArgs(raw, cut)`: a call's arguments, or the text kept under [`BROKEN_ARGS`] when they are not a JSON object.
fn parse_args(raw: &str, cut: bool) -> Object {
    if kotlin::is_blank(raw) && !cut {
        return Object::default();
    }
    if let Ok(Element::Object(o)) = json::parse_strict(raw) {
        return o;
    }
    let mut o = Object::default();
    o.put(BROKEN_ARGS, Element::string(super::super::take(raw, 2000)));
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stream of `lines`: the words shown as they came, and the turn kept.
    fn heard(lines: &[&str]) -> (String, ChatTurn) {
        let mut stream = OpenAiStream::new(Box::new(|| "call-1".to_string()), "");
        let mut shown = String::new();
        for line in lines {
            for event in stream.line(&format!("data: {line}")).expect("read") {
                if let BackendEvent::TextDelta(words) = event {
                    shown.push_str(&words);
                }
            }
            stream.line("").expect("an event's end");
        }
        let BackendEvent::Finished { turn: Some(turn), .. } = stream.finish(1) else { panic!("no turn") };
        (shown, turn)
    }

    /// A server written in JavaScript cuts its text by UTF-16 units, so half of a character may end one piece.
    #[test]
    fn a_character_cut_between_two_pieces_is_put_together() {
        let (shown, turn) = heard(&[
            r#"{"choices":[{"delta":{"content":"a \\ud83c \ud83c"}}]}"#,
            r#"{"choices":[{"delta":{"content":"\udccf\ud83c\udccf b"}}]}"#,
        ]);
        assert_eq!(shown, "a \\ud83c \u{1f0cf}\u{1f0cf} b");
        assert_eq!(turn.text(), shown);
        let (_, turn) = heard(&[
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"find","arguments":"{\"q\":\"\ud83c"}}]}}]}"#,
            r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\udccf\"}"}}]}}]}"#,
        ]);
        assert_eq!(json::to_text(&Element::Object(turn.tool_uses()[0].input.clone())), "{\"q\":\"\u{1f0cf}\"}");
    }

    #[test]
    fn half_a_character_that_stays_alone_is_a_question_mark() {
        let (shown, turn) = heard(&[
            r#"{"choices":[{"delta":{"content":"\udccf \ud83c"}}]}"#,
            r#"{"choices":[{"delta":{"content":"x \ud83c"}}]}"#,
        ]);
        assert_eq!((shown.as_str(), turn.text().as_str()), ("? ?x ", "? ?x ?"));
    }

    fn ended(lines: &[&str]) -> (bool, StopReason, Vec<bool>) {
        let mut stream = OpenAiStream::new(Box::new(|| "call-1".to_string()), "");
        for line in lines {
            stream.line(&format!("data: {line}")).expect("read");
        }
        let done = stream.done();
        let BackendEvent::Finished { turn: Some(turn), stop, .. } = stream.finish(1) else { panic!("no turn") };
        (done, stop, turn.tool_uses().iter().map(|call| call.input.get(BROKEN_ARGS).is_some()).collect())
    }

    /// `anAnswerCutOffHalfWayIsNotTakenAsWhole` and `aCallCutOffBeforeItsArgumentsIsNotRunWithNone`.
    #[test]
    fn what_is_cut_off_half_way_is_not_taken_as_whole() {
        let half = r#"{"choices":[{"delta":{"content":"Half an ans"}}]}"#;
        let why = |why: &str| format!("{{\"choices\":[{{\"finish_reason\":\"{why}\",\"delta\":{{}}}}]}}");
        assert_eq!(ended(&[half]), (false, StopReason::MaxTokens, vec![]));
        assert_eq!(ended(&[half, "[DONE]"]), (true, StopReason::End, vec![]));
        assert_eq!(ended(&[half, &why("stop")]), (false, StopReason::End, vec![]));
        let call = |at: u8| {
            format!(
                "{{\"choices\":[{{\"delta\":{{\"tool_calls\":[{{\"index\":{at},\"function\":{{\"name\":\"undo\",\"arguments\":\"\"}}}}]}}}}]}}"
            )
        };
        assert_eq!(ended(&[&call(0), &call(1)]).2, [false, true]);
        assert_eq!(ended(&[&call(0), &why("length"), "[DONE]"]).2, [true]);
        assert_eq!(ended(&[&call(0), "[DONE]"]).2, [false]);
        assert_eq!(ended(&[&call(0), &why("tool_calls")]).2, [false]);
    }
}
