//! `ClaudeCli` and `ClaudeStream` of `core/ai/cli/Cli.kt`: Claude Code, started headless, and its `stream-json`.
//!
//! Parity lane: `ai-cli`.

use super::{CLAUDE_PREFIX, CliLaunch, CliWeb, MCP_NAME, event, long, put, str, summarise, texts, truth};
use crate::ai::agent_loop::BackendEvent;
use crate::ai::chat::{Image, StopReason, Usage};
use crate::ai::long_to_double;
use crate::ai::providers::prices;
use crate::ai::tool_spec::content_or_null;
use crate::ai::wire::provider_trouble;
use crate::json::{self, Element, Object};
use crate::kotlin;

/// `ClaudeCli.TOOL_WAIT_MS`: how long a tool call may wait: a person typing an answer to Ai's question.
pub const TOOL_WAIT_MS: i64 = 30 * 60 * 1000;

/// What one run of Claude Code is started with, besides its words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClaudeRun<'a> {
    /// The program.
    pub program: &'a str,
    /// The file that holds the instructions.
    pub system_file: &'a str,
    /// The file that names the app's server.
    pub mcp_file: &'a str,
    /// The model, blank for its own default.
    pub model: &'a str,
    /// The effort, blank for its own default.
    pub effort: &'a str,
    /// The conversation it carries on.
    pub resume: Option<&'a str>,
    /// Its own web tools.
    pub web: CliWeb,
    /// Its turns' limit.
    pub max_turns: Option<i32>,
    /// Its messages come as lines, so more can be written while it works.
    pub stream_input: bool,
    /// What the program is to call its first message, where they come as lines: it says each back as it takes it in.
    pub name: &'a str,
}

impl ClaudeRun<'_> {
    /// `ClaudeCli.launch(…)`: `prompt` and its pictures go in on stdin, as a long prompt on the command line breaks on
    /// Windows.
    #[must_use]
    pub fn launch(&self, prompt: &str, images: &[Image]) -> CliLaunch {
        let lines = self.stream_input || images.iter().any(|i| i.data.is_some());
        let mut args = Vec::new();
        put(&mut args, &[self.program, "-p", "--output-format", "stream-json", "--verbose"]);
        put(&mut args, &["--include-partial-messages"]);
        if lines {
            put(&mut args, &["--input-format", "stream-json"]);
        }
        // Each message said back as the model is handed it, by the name it was written under.
        if self.stream_input {
            put(&mut args, &["--replay-user-messages"]);
        }
        put(&mut args, &["--system-prompt-file", self.system_file]);
        put(&mut args, &["--mcp-config", self.mcp_file, "--strict-mcp-config"]);
        // Of its own tools at most web search and fetch, and only those the turn was offered; the barred are named too, so
        // they are not even described. `--tools=` turns every tool off: an empty argument of its own is mangled on Windows.
        let web = [("WebSearch", self.web.search), ("WebFetch", self.web.fetch)];
        let named = |on: bool| web.iter().filter(|w| w.1 == on).map(|w| w.0).collect::<Vec<_>>();
        let own = named(true);
        if own.is_empty() {
            put(&mut args, &["--tools="]);
        } else {
            put(&mut args, &["--tools", &own.join(",")]);
        }
        let allowed: Vec<&str> = std::iter::once("mcp__neue").chain(own).collect();
        put(&mut args, &["--allowedTools", &allowed.join(",")]);
        let barred = named(false);
        if !barred.is_empty() {
            put(&mut args, &["--disallowedTools", &barred.join(",")]);
        }
        // Nobody is at the terminal to answer a prompt: anything not allowed is refused.
        put(&mut args, &["--permission-prompts", "none"]);
        for (flag, said) in
            [("--model", self.model), ("--effort", self.effort), ("--resume", self.resume.unwrap_or(""))]
        {
            if !kotlin::is_blank(said) {
                put(&mut args, &[flag, said]);
            }
        }
        if let Some(turns) = self.max_turns {
            put(&mut args, &["--max-turns", &turns.to_string()]);
        }
        CliLaunch {
            args,
            stdin: if lines { user_line(prompt, images, self.name) } else { prompt.to_string() },
            env: vec![("MCP_TOOL_TIMEOUT".to_string(), TOOL_WAIT_MS.to_string())],
        }
    }
}

fn object<const N: usize>(entries: [(&str, Element); N]) -> Element {
    let mut out = Object::default();
    for (k, v) in entries {
        out.put(k, v);
    }
    Element::Object(out)
}

/// `ClaudeCli.userLine(prompt, images)`: one message as a line: the words, then each picture. Under `name`, a UUID, it is said back as it is
/// taken in; blank for none.
#[must_use]
pub fn user_line(prompt: &str, images: &[Image], name: &str) -> String {
    let mut content = Vec::new();
    if !kotlin::is_blank(prompt) {
        content.push(object([("type", Element::string("text")), ("text", Element::string(prompt))]));
    }
    content.extend(images.iter().filter_map(|i| {
        let source = object([
            ("type", Element::string("base64")),
            ("media_type", Element::string(i.mime.as_str())),
            ("data", Element::string(i.data.as_deref()?)),
        ]);
        Some(object([("type", Element::string("image")), ("source", source)]))
    }));
    let message = object([("role", Element::string("user")), ("content", Element::Array(content))]);
    let mut line = Object::default();
    line.put("type", Element::string("user"));
    line.put("message", message);
    if !kotlin::is_blank(name) {
        line.put("uuid", Element::string(name));
    }
    json::to_text(&Element::Object(line)) + "\n"
}

/// `ClaudeCli.mcpConfig(url, token)`: the configuration file's contents: the app's server with its token.
#[must_use]
pub fn mcp_config(url: &str, token: &str) -> String {
    format!(
        r#"{{"mcpServers":{{"{MCP_NAME}":{{"type":"http","url":"{url}","headers":{{"Authorization":"Bearer {token}"}}}}}}}}"#
    )
}

/// `ClaudeCli.loggedIn(statusOutput)`: logged in or not, none when the output is not what it prints.
#[must_use]
pub fn logged_in(output: &str) -> Option<bool> {
    let from = output.find('{')?;
    let Ok(Element::Object(o)) = json::parse_strict(&output[from..]) else { return None };
    truth(o.get("loggedIn"))
}

/// `ClaudeStream.looksLikeAuth(message)`.
#[must_use]
pub fn looks_like_auth(message: &str) -> bool {
    let m = kotlin::lowercase(message);
    ["/login", "log in", "logged in", "invalid api key", "authentication", "unauthorized", "oauth"]
        .iter()
        .any(|w| m.contains(w))
}

/// The model Claude Code names for what it says itself, where no model answered.
const OWN_WORDS: &str = "<synthetic>";
/// How it says that it came to `--max-turns`; it gives no words of its own then.
const OUT_OF_TURNS: &str = "error_max_turns";

/// `ClaudeStream`: Claude Code's stream, read a line at a time.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(clippy::struct_excessive_bools)] // Each is a thing it has said.
pub struct ClaudeStream {
    /// The words as they streamed: for the eye alone.
    streamed: String,
    /// The words as its whole messages give them: what the answer is committed as.
    said: String,
    streamed_this_message: bool,
    needs_break: bool,
    result: Option<BackendEvent>,
    served: String,
    spent: Option<Usage>,
    begun: bool,
    steps: usize,
    /// Its messages are told as they begin: the whole of one, told as it ends, is no beginning then.
    begins: bool,
    turnings: usize,
    calls: usize,
    said_back: Vec<String>,
    answers: Vec<String>,
    /// The plan said no more for now: its own word, never the model's.
    limited: bool,
    /// It goes on with an earlier conversation, and states what the whole of that has cost.
    whole_cost: bool,
    goes_on: bool,
}

/// From this version on, an answer that goes on with an earlier conversation states the cost of the whole of it, as its documentation has it
/// (agent-sdk/cost-tracking, read on 1 January 2027).
const WHOLE_COST: [i32; 3] = [2, 1, 277];

/// Whether a version as Claude Code says it is one of those. One that is not said, or not read, is none.
fn states_the_whole(version: &str) -> bool {
    let parts: Vec<Option<i32>> = kotlin::split(version, '.').map(kotlin::to_int_or_null).collect();
    matches!(parts[..], [Some(a), Some(b), Some(c)] if [a, b, c] >= WHOLE_COST)
}

/// What one turn of `model`'s cost by its own tokens, at list prices: none where there is none for it. What it keeps for an hour costs twice
/// what it reads anew.
fn by_its_tokens(model: &str, used: &Usage, said: &Object) -> Option<f64> {
    let price = prices::of("anthropic", model)?;
    let kept = said.get("cache_creation").and_then(Element::as_object);
    let an_hour = kept.map_or(0, |kept| long(kept, "ephemeral_1h_input_tokens"));
    let more = (price.input * 2.0 - price.cache_write).max(0.0) * long_to_double(an_hour) / 1e6;
    Some(prices::cost(price, used) + more)
}

impl ClaudeStream {
    /// The stream of an answer that goes on with an earlier conversation.
    #[must_use]
    pub fn that_goes_on() -> Self {
        Self { goes_on: true, ..Self::default() }
    }

    /// `served`: the model it says it runs, empty when it has not.
    #[must_use]
    pub fn model_served(&self) -> &str {
        &self.served
    }

    /// `finished`: how it ended, once it has.
    #[must_use]
    pub fn finished(&self) -> Option<&BackendEvent> {
        self.result.as_ref()
    }

    /// `used`: what it used, where it ended in an error: its result says so all the same.
    #[must_use]
    pub fn used(&self) -> Option<&Usage> {
        self.spent.as_ref().filter(|_| matches!(self.result, Some(BackendEvent::Failed { .. })))
    }

    /// `steps`: how often the model has begun on something: a message of its own, whether words or a call.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// `turnings`: how often what it reads next was settled anew: a tool's answer, or the end of an answer. Words written to it
    /// are read with the first message that begins after one of these, and never by the message under way.
    #[must_use]
    pub fn turnings(&self) -> usize {
        self.turnings
    }

    /// `calls`: how often it called a tool, the app's own among them, which no [`BackendEvent::ToolSeen`] tells of (B1216).
    #[must_use]
    pub fn calls(&self) -> usize {
        self.calls
    }

    /// The names of the messages it has said back, each as the model was handed it: before the message that has read it begins.
    #[must_use]
    pub fn said_back(&self) -> &[String] {
        &self.said_back
    }

    /// What tools answered it since this was last asked, a text each. They come after the message that called them, before the next begins.
    pub fn tool_answers(&mut self) -> Vec<String> {
        std::mem::take(&mut self.answers)
    }

    /// `begun`: whether the model has begun to answer: somebody is signed in and the conversation is there. The app's own
    /// first line (`init`) does not say so, nor does a message of its own words (`<synthetic>`): no login, a limit reached.
    #[must_use]
    pub fn begun(&self) -> bool {
        self.begun
    }

    /// Words arriving: a new message's first words start a new paragraph.
    fn words(&mut self, more: &str, out: &mut Vec<BackendEvent>) {
        if self.needs_break && !self.streamed.is_empty() {
            self.streamed.push_str("\n\n");
            out.push(BackendEvent::TextDelta("\n\n".to_string()));
        }
        self.needs_break = false;
        self.streamed.push_str(more);
        out.push(BackendEvent::TextDelta(more.to_string()));
    }

    /// `line(raw)`: what a line of its stream says; nothing for one that is no event.
    pub fn line(&mut self, raw: &str) -> Vec<BackendEvent> {
        let mut out = Vec::new();
        let Some(o) = event(raw) else { return out };
        match str(&o, "type") {
            Some("system") if str(&o, "subtype") == Some("init") => self.opened(&o, &mut out),
            Some("rate_limit_event") => {
                let info = o.get("rate_limit_info").and_then(Element::as_object);
                self.limited = info.and_then(|i| str(i, "status")) == Some("rejected")
                    // Going on by what the person pays beyond the plan: it is not held up.
                    && info.is_none_or(|i| truth(i.get("isUsingOverage")) != Some(true));
            }
            Some("stream_event") => {
                self.begun = true;
                if let Some(event) = o.get("event").and_then(Element::as_object) {
                    self.streaming(event, &mut out);
                }
            }
            Some("assistant") => self.message(o.get("message").and_then(Element::as_object), &mut out),
            // The person's own words said back are no tool's answer.
            Some("user") if truth(o.get("isReplay")) == Some(true) => {
                self.said_back.extend(str(&o, "uuid").map(str::to_string));
            }
            Some("user") => {
                self.turnings += 1;
                let content = o.get("message").and_then(Element::as_object).and_then(|m| m.get("content"));
                let blocks = if let Some(Element::Array(all)) = content { &all[..] } else { &[] };
                let results =
                    blocks.iter().filter_map(Element::as_object).filter(|b| str(b, "type") == Some("tool_result"));
                self.answers.extend(results.map(|b| texts(b.get("content"))));
            }
            Some("result") => {
                self.turnings += 1;
                self.ended(&o);
            }
            _ => {}
        }
        out
    }

    fn opened(&mut self, o: &Object, out: &mut Vec<BackendEvent>) {
        if let Some(id) = str(o, "session_id") {
            out.push(BackendEvent::Session(id.to_string()));
        }
        if let Some(model) = str(o, "model").filter(|m| !kotlin::is_blank(m)) {
            self.served = model.to_string();
        }
        // Where its key comes from, and never the key: "none" is the plan, or a sign-in of another kind, and not said is not known.
        if let Some(source) = str(o, "apiKeySource").filter(|source| !kotlin::is_blank(source)) {
            out.push(BackendEvent::PaidByKey(!matches!(source, "none" | "oauth")));
        }
        self.whole_cost = self.goes_on && str(o, "claude_code_version").is_some_and(states_the_whole);
        let Some(Element::Array(servers)) = o.get("mcp_servers") else { return };
        let ours = servers.iter().filter_map(Element::as_object).find(|s| str(s, "name") == Some(MCP_NAME));
        if let Some(status) = ours.map(|s| str(s, "status")).filter(|s| *s != Some("connected")) {
            out.push(BackendEvent::Status(format!(
                "The app's tools did not connect to Claude Code ({}). The assistant can talk but not act.",
                status.unwrap_or("null")
            )));
        }
    }

    fn streaming(&mut self, event: &Object, out: &mut Vec<BackendEvent>) {
        match str(event, "type") {
            Some("message_start") => {
                self.streamed_this_message = false;
                self.begins = true;
                self.steps += 1;
            }
            Some("content_block_delta") => {
                let Some(delta) = event.get("delta").and_then(Element::as_object) else { return };
                let some = |key| str(delta, key).filter(|w| !w.is_empty());
                match str(delta, "type") {
                    Some("thinking_delta") => {
                        out.extend(some("thinking").map(|t| BackendEvent::ReasoningDelta(t.to_string())));
                    }
                    Some("text_delta") => {
                        if let Some(more) = some("text") {
                            self.streamed_this_message = true;
                            self.words(more, out);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    fn message(&mut self, message: Option<&Object>, out: &mut Vec<BackendEvent>) {
        let model = message.and_then(|m| str(m, "model"));
        if let Some(model) = model.filter(|m| !kotlin::is_blank(m) && *m != OWN_WORDS) {
            self.served = model.to_string();
        }
        if message.is_some() && model != Some(OWN_WORDS) {
            self.begun = true;
            if !self.begins {
                self.steps += 1;
            }
        }
        if let Some(Element::Array(content)) = message.and_then(|m| m.get("content")) {
            for block in content.iter().filter_map(Element::as_object) {
                match str(block, "type") {
                    Some("text") => {
                        let Some(whole) = str(block, "text").filter(|w| !kotlin::is_blank(w)) else { continue };
                        if !self.said.is_empty() {
                            self.said.push_str("\n\n");
                        }
                        self.said.push_str(kotlin::trim(whole));
                        // On screen whole only when it did not already stream in pieces.
                        if !self.streamed_this_message {
                            self.words(whole, out);
                        }
                    }
                    Some("tool_use") => {
                        self.calls += 1;
                        let name = str(block, "name").unwrap_or("");
                        // The app's own tools are shown by the app as it runs them.
                        if !name.starts_with(CLAUDE_PREFIX) {
                            let summary = summarise(block.get("input").and_then(Element::as_object));
                            out.push(BackendEvent::ToolSeen { name: name.to_string(), summary });
                        }
                    }
                    _ => {}
                }
            }
        }
        // A new message may follow; its text is a paragraph of its own.
        self.needs_break = true;
        self.streamed_this_message = false;
    }

    /// Its end. An `is_error` or a cost that is a list or an object is passed by, where Kotlin throws and the line is lost.
    fn ended(&mut self, o: &Object) {
        let subtype = str(o, "subtype");
        let failed = truth(o.get("is_error")) == Some(true) || subtype.is_some_and(|s| s.starts_with("error"));
        let said = str(o, "result").unwrap_or("");
        let usage = o.get("usage").and_then(Element::as_object).map(|u| {
            let now = Usage {
                input: long(u, "input_tokens"),
                output: long(u, "output_tokens"),
                cache_read: long(u, "cache_read_input_tokens"),
                cache_write: long(u, "cache_creation_input_tokens"),
                cost_usd: o.get("total_cost_usd").and_then(content_or_null).and_then(kotlin::to_double_or_null),
                ..Usage::default()
            };
            // Tokens are each turn's own, the cost the run's so far: summed, and the latest cost.
            match &self.spent {
                // Theirs is of every answer before this one too, which were counted as they ended.
                _ if self.whole_cost => {
                    let own = by_its_tokens(&self.served, &now, u);
                    let none = Usage { cost_usd: Some(0.0), ..Usage::default() };
                    let before = self.spent.as_ref().unwrap_or(&none);
                    let cost_usd = before.cost_usd.zip(own).map(|(before, own)| before + own);
                    Usage { cost_usd, ..before.plus(&now) }
                }
                Some(before) => Usage { cost_usd: now.cost_usd.or(before.cost_usd), ..before.plus(&now) },
                None => now,
            }
        });
        if usage.is_some() {
            self.spent.clone_from(&usage);
        }
        let first = |of: [&str; 3]| of.into_iter().find(|w| !kotlin::is_blank(w)).unwrap_or(said).to_string();
        // Out of the turns it was given: what it said until then stands, and is said to be cut short.
        let cut = subtype == Some(OUT_OF_TURNS);
        self.result = Some(if failed && !cut {
            let errors = o.get("errors").map_or(&[][..], |e| if let Element::Array(all) = e { all } else { &[] });
            let why = errors.iter().filter_map(content_or_null).find(|w| !kotlin::is_blank(w));
            let kind = why.or(subtype).unwrap_or("Claude Code stopped with an error.");
            let message = if kotlin::is_blank(said) { kind } else { said };
            let auth = looks_like_auth(message);
            let (message, passes) = provider_trouble::of_a_program(message);
            BackendEvent::Failed { message, auth, retryable: self.limited || passes }
        } else {
            BackendEvent::Finished {
                stop: if cut { StopReason::MaxTokens } else { StopReason::End },
                turn: None,
                usage,
                text: first([&self.said, kotlin::trim(&self.streamed), said]),
                served: self.served.clone(),
            }
        });
    }
}
