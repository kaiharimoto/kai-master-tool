//! `core/ai/mcp/McpServerCore.kt`: the app's own MCP server, apart from its socket: a request's body to the reply sent back,
//! every POST answered with one JSON body or, for a session whose list of tools changed under it, as events.
//!
//! A tool call may wait on the person for half an hour, and other requests are answered meanwhile, as Kotlin's `suspend`
//! lets them: so the server never runs one. [`McpServerCore::begin`] says which call a request needs next, and
//! [`McpServerCore::answered`] takes its result. The host runs it between the two and holds nothing of the server.
//!
//! Parity lane: `ai-mcp`.

use std::collections::VecDeque;
use std::sync::LazyLock;

use subtle::ConstantTimeEq as _;

use crate::ai::chat::{ToolResult, ToolUse};
use crate::ai::tool_spec::{ToolSpec, content_or_null};
use crate::ai::{compaction, kept_numbers};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `McpReply`: what the HTTP side sends back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpReply {
    /// The status.
    pub status: u16,
    /// A JSON body, events, or none.
    pub body: Option<String>,
    /// The headers to send with it.
    pub headers: Vec<(String, String)>,
    /// The body is server-sent events, a notification before the answer.
    pub events: bool,
}

impl McpReply {
    fn of(status: u16, body: Option<String>) -> Self {
        Self { status, body, headers: Vec::new(), events: false }
    }
}

/// `McpIcon`: an icon for the server.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct McpIcon {
    /// An address or a `data:` one.
    pub src: String,
    /// Its type.
    pub mime_type: String,
    /// Its sizes; `any` for one drawn at any.
    pub sizes: Vec<String>,
    /// `light`, `dark` or none.
    pub theme: Option<String>,
}

/// What a server says of itself, and how it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerWords {
    /// `serverName`.
    pub name: String,
    /// `serverVersion`.
    pub version: String,
    /// `instructions`.
    pub instructions: Option<String>,
    /// `pictures`: a result's pictures are sent after its text.
    pub pictures: bool,
    /// `icons`.
    pub icons: Vec<McpIcon>,
    /// `sessions`: a session's id given at `initialize`, and told when its list changed under it.
    pub sessions: bool,
    /// A tool that neither only reads nor destroys says so. The app's own lists leave it out, as Kotlin's do.
    pub every_hint: bool,
}

impl Default for ServerWords {
    fn default() -> Self {
        Self {
            name: "neue".to_string(),
            version: "1".to_string(),
            instructions: None,
            pictures: false,
            icons: Vec::new(),
            sessions: false,
            every_hint: false,
        }
    }
}

/// What a request needs next.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// It is answered.
    Reply(McpReply),
    /// A tool is to be run, and its result handed to [`McpServerCore::answered`].
    Call(Box<ToolUse>, Box<Waiting>),
}

/// A request whose tool is being run.
#[derive(Debug, Clone, PartialEq)]
pub struct Waiting {
    /// The call's id in the request.
    id: Element,
    /// Whether its result says that the tools changed.
    nudge: bool,
    rest: Rest,
}

/// How a request is answered once its messages are.
#[derive(Debug, Clone, PartialEq)]
enum Rest {
    /// One message, and whether its session's list may be stale.
    One(bool),
    /// A batch: what is answered, and what is still to be.
    Batch(Vec<Element>, VecDeque<Element>, Option<String>),
}

/// One message's own next step.
enum Answer {
    /// It asks for none.
    None,
    Ready(Object),
    Call(ToolUse, Element),
}

/// `McpServerCore.SESSION_HEADER`.
pub const SESSION_HEADER: &str = "Mcp-Session-Id";
/// `McpServerCore.SESSIONS`: the most sessions remembered at once.
pub const SESSIONS: usize = 256;
/// `McpServerCore.STALE_WORDS`: said once to a session whose list may be stale, after its first tool result.
pub const STALE_WORDS: &str = "[This server's tools changed after your list of them was made: it may offer tools your list does not \
                               show. Reconnect to this server to see them.]";
/// `McpServerCore.VERSIONS`: the protocol versions answered, newest first.
pub const VERSIONS: [&str; 3] = ["2025-06-18", "2025-03-26", "2024-11-05"];
/// `McpServerCore.PARSE_ERROR`.
pub const PARSE_ERROR: i32 = -32_700;
/// `McpServerCore.INVALID_REQUEST`.
pub const INVALID_REQUEST: i32 = -32_600;
/// `McpServerCore.METHOD_NOT_FOUND`.
pub const METHOD_NOT_FOUND: i32 = -32_601;
/// `McpServerCore.INVALID_PARAMS`.
pub const INVALID_PARAMS: i32 = -32_602;

fn object<const N: usize>(entries: [(&str, Element); N]) -> Object {
    let mut out = Object::default();
    for (k, v) in entries {
        out.put(k, v);
    }
    out
}

fn whole(o: Object) -> Element {
    Element::Object(o)
}

fn truth(b: bool) -> Element {
    Element::literal(b.to_string())
}

fn said(o: &Object, key: &str) -> Option<String> {
    o.get(key).and_then(content_or_null).map(str::to_string)
}

fn text(o: Object) -> String {
    json::to_text(&whole(o))
}

/// `McpServerCore.LIST_CHANGED`: the notice that the tool list changed.
#[must_use]
pub fn list_changed() -> Object {
    object([("jsonrpc", Element::string("2.0")), ("method", Element::string("notifications/tools/list_changed"))])
}

fn result(id: Element, result: Object) -> Object {
    object([("jsonrpc", Element::string("2.0")), ("id", id), ("result", whole(result))])
}

fn error(id: Element, code: i32, message: &str) -> Object {
    let said = object([("code", Element::literal(code.to_string())), ("message", Element::string(message))]);
    object([("jsonrpc", Element::string("2.0")), ("id", id), ("error", whole(said))])
}

/// One message as a server-sent event.
fn event(message: Object) -> String {
    format!("event: message\ndata: {}\n\n", text(message))
}

/// The answer to `tools/list`: every tool with its schema and annotations. With `every`, one that neither only reads nor destroys says so: a client
/// takes a tool that says nothing for one that destroys.
fn tool_list(tools: &[ToolSpec], every: bool) -> Object {
    let one = |t: &ToolSpec| {
        let mut out = object([
            ("name", Element::string(t.name.as_str())),
            ("description", Element::string(t.description.as_str())),
            ("inputSchema", whole(t.schema.clone())),
        ]);
        let mut notes = Object::default();
        if t.read_only {
            notes.put("readOnlyHint", truth(true));
        }
        if t.destructive {
            notes.put("destructiveHint", truth(true));
        } else if every && !t.read_only {
            notes.put("destructiveHint", truth(false));
        }
        if !notes.is_empty() {
            out.put("annotations", whole(notes));
        }
        whole(out)
    };
    object([("tools", Element::Array(tools.iter().map(one).collect()))])
}

/// `McpServerCore.listPrint(list)`: 64-bit FNV-1a of the list's text, in hex, the same in every process.
#[must_use]
pub fn list_print(list: &Object) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in json::to_text(&whole(list.clone())).bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// `McpServerCore.authorised(header, token)`: whether an `Authorization` value carries `token`, compared in a time that does
/// not tell where the two differ.
#[must_use]
pub fn authorised(header: Option<&str>, token: &str) -> bool {
    let same = |h: &str| kotlin::trim(h.strip_prefix("Bearer ").unwrap_or(h)).as_bytes().ct_eq(token.as_bytes()).into();
    header.is_some_and(same) && !token.is_empty()
}

static LOOPBACK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://(?:127\.0\.0\.1|localhost|\[::1])(?::(\d{1,5}))?", true));

/// `McpServerCore.originAllowed(origin)`: none, or exactly a loopback origin, parsed whole and never searched.
#[must_use]
pub fn origin_allowed(origin: Option<&str>) -> bool {
    let Some(origin) = origin else { return true };
    // Kotlin's pattern folds plain letters alone, so another script's never passes for one.
    if !origin.is_ascii() {
        return false;
    }
    LOOPBACK.match_entire(origin).is_some_and(|m| {
        let port = m.group(1);
        port.is_empty() || kotlin::to_int_or_null(port).is_some_and(|p| (1..=65_535).contains(&p))
    })
}

/// `McpServerCore`: what it remembers between requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerCore {
    said: ServerWords,
    next_call: i64,
    /// Each session's print of the list it last listed, the longest since first.
    listed: Vec<(String, String)>,
    /// The sessions already told in words that their list may be stale, the longest since first.
    told: Vec<String>,
}

impl McpServerCore {
    /// A server that says `said` of itself.
    #[must_use]
    pub fn new(said: ServerWords) -> Self {
        Self { said, next_call: 1, listed: Vec::new(), told: Vec::new() }
    }

    /// `handle(body, session)`, to its reply or its first tool call: one POST's `body` from the session of its
    /// [`SESSION_HEADER`], with the tools offered now. `fresh` gives a session's id its random half.
    pub fn begin(
        &mut self,
        body: &str,
        session: Option<&str>,
        tools: &[ToolSpec],
        fresh: impl FnOnce() -> u64,
    ) -> Step {
        let refused = |code, why| Step::Reply(McpReply::of(400, Some(text(error(Element::Null, code, why)))));
        match json::parse_strict(body) {
            Err(_) => refused(PARSE_ERROR, "Not JSON"),
            Ok(Element::Array(all)) => self.batch(Vec::new(), all.into(), session.map(str::to_string), tools),
            Ok(Element::Object(message)) => {
                let method = said(&message, "method");
                let asks = message.get("id").is_some();
                if self.said.sessions && asks && method.as_deref() == Some("initialize") {
                    let id = format!("{}-{:x}", list_print(&tool_list(tools, self.said.every_hint)), fresh());
                    let Answer::Ready(answer) = self.one(&message, Some(&id), tools) else {
                        return Step::Reply(McpReply::of(202, None));
                    };
                    let headers = vec![(SESSION_HEADER.to_string(), id)];
                    return Step::Reply(McpReply { headers, ..McpReply::of(200, Some(text(answer))) });
                }
                let stale = asks && method.as_deref().is_some_and(|m| m != "tools/list") && self.stale(session, tools);
                let nudge =
                    stale && method.as_deref() == Some("tools/call") && session.is_some_and(|s| self.first_told(s));
                match self.one(&message, session, tools) {
                    Answer::None => Step::Reply(McpReply::of(202, None)),
                    Answer::Ready(answer) => Step::Reply(answer_one(answer, stale)),
                    Answer::Call(call, id) => {
                        Step::Call(Box::new(call), Box::new(Waiting { id, nudge, rest: Rest::One(stale) }))
                    }
                }
            }
            Ok(_) => refused(INVALID_REQUEST, "Not a JSON-RPC message"),
        }
    }

    /// The rest of `handle`, once the tool a request waited for has answered: its reply, or a batch's next call. `tools` are
    /// those offered now, which the call may have changed.
    pub fn answered(&mut self, waiting: Waiting, answer: &ToolResult, tools: &[ToolSpec]) -> Step {
        let whole_answer = result(waiting.id, self.content(answer, waiting.nudge));
        match waiting.rest {
            Rest::One(stale) => Step::Reply(answer_one(whole_answer, stale)),
            Rest::Batch(mut done, rest, session) => {
                done.push(whole(whole_answer));
                self.batch(done, rest, session, tools)
            }
        }
    }

    /// `forget(session)`: the session is let go, and what was kept of it goes.
    pub fn forget(&mut self, session: Option<&str>) {
        let Some(session) = session else { return };
        self.listed.retain(|(s, _)| s != session);
        self.told.retain(|s| s != session);
    }

    /// A batch from its next message on.
    fn batch(
        &mut self,
        mut done: Vec<Element>,
        mut rest: VecDeque<Element>,
        session: Option<String>,
        tools: &[ToolSpec],
    ) -> Step {
        while let Some(message) = rest.pop_front() {
            let Element::Object(message) = message else { continue };
            match self.one(&message, session.as_deref(), tools) {
                Answer::None => {}
                Answer::Ready(answer) => done.push(whole(answer)),
                Answer::Call(call, id) => {
                    return Step::Call(
                        Box::new(call),
                        Box::new(Waiting { id, nudge: false, rest: Rest::Batch(done, rest, session) }),
                    );
                }
            }
        }
        Step::Reply(if done.is_empty() {
            McpReply::of(202, None)
        } else {
            McpReply::of(200, Some(json::to_text(&Element::Array(done))))
        })
    }

    /// Whether a session's list may be stale: the list it last listed, else the one it began on, has another print than now.
    fn stale(&self, session: Option<&str>, tools: &[ToolSpec]) -> bool {
        let Some(session) = session.filter(|_| self.said.sessions) else { return false };
        let began = session.split_once('-').map_or(session, |(print, _)| print);
        let seen = self.listed.iter().find(|(s, _)| s == session).map_or(began, |(_, print)| print);
        seen != list_print(&tool_list(tools, self.said.every_hint))
    }

    /// Whether a session is told in words now: once a session.
    fn first_told(&mut self, session: &str) -> bool {
        if self.told.iter().any(|s| s == session) {
            return false;
        }
        self.told.push(session.to_string());
        if self.told.len() > SESSIONS {
            self.told.remove(0);
        }
        true
    }

    /// One message's answer: none for a notification or a response.
    fn one(&mut self, message: &Object, session: Option<&str>, tools: &[ToolSpec]) -> Answer {
        let Some(id) = message.get("id").cloned() else { return Answer::None };
        let Some(method) = said(message, "method") else { return Answer::None };
        let nothing = Object::default();
        let params = message.get("params").and_then(Element::as_object).unwrap_or(&nothing);
        Answer::Ready(match method.as_str() {
            "initialize" => result(id, self.initialize(params)),
            "ping" => result(id, nothing),
            "tools/list" => {
                let list = tool_list(tools, self.said.every_hint);
                if let Some(session) = session.filter(|_| self.said.sessions) {
                    // The list this session now holds: its requests are fresh until the list changes again.
                    self.listed.retain(|(s, _)| s != session);
                    self.listed.push((session.to_string(), list_print(&list)));
                    if self.listed.len() > SESSIONS {
                        self.listed.remove(0);
                    }
                }
                result(id, list)
            }
            "tools/call" => {
                let Some(name) = said(params, "name") else {
                    return Answer::Ready(error(id, INVALID_PARAMS, "tools/call needs a name"));
                };
                if tools.iter().all(|t| t.name != name) {
                    return Answer::Ready(error(id, INVALID_PARAMS, &format!("No tool named {name}")));
                }
                let input = params.get("arguments").and_then(Element::as_object).cloned().unwrap_or_default();
                if let Some(why) = kept_numbers::refusal(&input) {
                    return Answer::Ready(error(id, INVALID_PARAMS, &why));
                }
                let call = ToolUse {
                    id: format!("mcp-{}", self.next_call),
                    name,
                    input,
                    extra: None,
                    extra_from: String::new(),
                };
                self.next_call += 1;
                return Answer::Call(call, id);
            }
            // Lists the server does not have are empty, not errors: some clients ask for all three.
            "resources/list" => result(id, object([("resources", Element::Array(Vec::new()))])),
            "prompts/list" => result(id, object([("prompts", Element::Array(Vec::new()))])),
            _ => error(id, METHOD_NOT_FOUND, &format!("No method {method}")),
        })
    }

    fn initialize(&self, params: &Object) -> Object {
        let asked = said(params, "protocolVersion");
        let version = VERSIONS.into_iter().find(|v| asked.as_deref() == Some(v)).unwrap_or(VERSIONS[0]);
        let changes = object([("listChanged", truth(self.said.sessions))]);
        let mut info = object([
            ("name", Element::string(self.said.name.as_str())),
            ("version", Element::string(self.said.version.as_str())),
        ]);
        if !self.said.icons.is_empty() {
            info.put("icons", Element::Array(self.said.icons.iter().map(icon).collect()));
        }
        let mut out = object([
            ("protocolVersion", Element::string(version)),
            ("capabilities", whole(object([("tools", whole(changes))]))),
            ("serverInfo", whole(info)),
        ]);
        if let Some(words) = &self.said.instructions {
            out.put("instructions", Element::string(words.as_str()));
        }
        out
    }

    /// A tool's result as the protocol sends one, capped as on every other wire.
    fn content(&self, answer: &ToolResult, nudge: bool) -> Object {
        let mut words = compaction::cut(&answer.content, compaction::RESULT_CAP);
        if nudge {
            words.push_str("\n\n");
            words.push_str(STALE_WORDS);
        }
        let mut parts = vec![whole(object([("type", Element::string("text")), ("text", Element::string(words))]))];
        if self.said.pictures {
            parts.extend(answer.pictures.iter().filter_map(|p| {
                Some(whole(object([
                    ("type", Element::string("image")),
                    ("data", Element::string(p.data.as_deref()?)),
                    ("mimeType", Element::string(p.mime.as_str())),
                ])))
            }));
        }
        object([("content", Element::Array(parts)), ("isError", truth(answer.is_error))])
    }
}

/// One message's reply: as events, the notice first, when its session's list may be stale.
fn answer_one(answer: Object, stale: bool) -> McpReply {
    if stale {
        McpReply { events: true, ..McpReply::of(200, Some(event(list_changed()) + &event(answer))) }
    } else {
        McpReply::of(200, Some(text(answer)))
    }
}

fn icon(i: &McpIcon) -> Element {
    let mut out =
        object([("src", Element::string(i.src.as_str())), ("mimeType", Element::string(i.mime_type.as_str()))]);
    if !i.sizes.is_empty() {
        out.put("sizes", Element::Array(i.sizes.iter().map(|s| Element::string(s.as_str())).collect()));
    }
    if let Some(theme) = &i.theme {
        out.put("theme", Element::string(theme.as_str()));
    }
    whole(out)
}
