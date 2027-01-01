//! `CodexCli` and `CodexStream` of `core/ai/cli/Cli.kt`: Codex, started headless, and its `--json` lines.
//!
//! Parity lane: `ai-cli`.

use std::collections::BTreeMap;

use super::claude::looks_like_auth;
use super::{CliLaunch, CliWeb, MCP_NAME, event, long, put, str, texts};
use crate::ai::agent_loop::BackendEvent;
use crate::ai::chat::{StopReason, Usage};
use crate::ai::take;
use crate::ai::wire::provider_trouble;
use crate::json::{Element, Object};
use crate::kotlin;

/// `CodexCli.TOKEN_ENV`: where it reads the server's token.
pub const TOKEN_ENV: &str = "NEUE_MCP_TOKEN";

/// The items that are its own words and notes, and no tool's.
const WORDS: [&str; 4] = ["agent_message", "reasoning", "error", "todo_list"];

/// How it says that it refused a call by itself: one of about 0.120 does whatever it is told.
const REFUSED: [&str; 2] = ["user cancelled MCP tool call", "MCP tool call requires approval"];
/// What the person is told of it then.
const TOO_OLD: &str = "This version of Codex refuses the app's tools. Update Codex to 0.140 or later.";

/// How it says that the plan's limit is met: its own error's words, never the model's.
const LIMIT: &str = "hit your usage limit";

/// What one run of Codex is started with, besides its words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodexRun<'a> {
    /// The program.
    pub program: &'a str,
    /// The folder it works in.
    pub work_dir: &'a str,
    /// The app's server.
    pub mcp_url: &'a str,
    /// Its token.
    pub token: &'a str,
    /// The model, blank for its own default.
    pub model: &'a str,
    /// The effort, blank for its own default.
    pub effort: &'a str,
    /// The conversation it carries on.
    pub resume: Option<&'a str>,
    /// Pictures the message carries, as files it reads itself.
    pub image_files: Vec<String>,
    /// Its own web search.
    pub web: CliWeb,
}

impl CodexRun<'_> {
    /// `CodexCli.launch(…)`: in a read-only sandbox, never asking, the prompt on stdin. Values stand without quotes, the one
    /// thing a shim on Windows mangles.
    #[must_use]
    pub fn launch(&self, prompt: &str) -> CliLaunch {
        let mut config = vec![
            "approval_policy=never".to_string(),
            format!("web_search={}", if self.web.search { "live" } else { "disabled" }),
            format!("mcp_servers.{MCP_NAME}.url={}", self.mcp_url),
            format!("mcp_servers.{MCP_NAME}.bearer_token_env_var={TOKEN_ENV}"),
            format!("mcp_servers.{MCP_NAME}.tool_timeout_sec=1800"),
            // Codex refuses by itself every tool that is not marked as only reading, where it may ask nobody (B1624). For the app's own server
            // that is the app's to judge: its tiers and the person's yes come before anything a call does. For this server's tools alone.
            format!("mcp_servers.{MCP_NAME}.default_tools_approval_mode=approve"),
            // One conversation is one agent: the crews are the app's.
            "features.multi_agent=false".to_string(),
            "features.multi_agent_v2=false".to_string(),
        ];
        if !kotlin::is_blank(self.effort) {
            config.push(format!("model_reasoning_effort={}", self.effort));
        }
        let mut args = Vec::new();
        put(&mut args, &[self.program, "exec", "--json", "--skip-git-repo-check", "-s", "read-only"]);
        put(&mut args, &["-C", self.work_dir]);
        for c in &config {
            put(&mut args, &["-c", c]);
        }
        if !kotlin::is_blank(self.model) {
            put(&mut args, &["-m", self.model]);
        }
        // `--image` takes several values; the `=` form keeps it from swallowing the `-` after.
        if !self.image_files.is_empty() {
            put(&mut args, &[&format!("--image={}", self.image_files.join(","))]);
        }
        if let Some(id) = self.resume.filter(|r| !kotlin::is_blank(r)) {
            put(&mut args, &["resume", id]);
        }
        put(&mut args, &["-"]);
        CliLaunch { args, stdin: prompt.to_string(), env: vec![(TOKEN_ENV.to_string(), self.token.to_string())] }
    }
}

/// `CodexCli.loggedIn(exitCode, output)`.
#[must_use]
pub fn logged_in(exit_code: i32, output: &str) -> bool {
    exit_code == 0 && !kotlin::lowercase(output).contains("not logged in")
}

/// `CodexStream`: Codex's lines, read one at a time.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CodexStream {
    text: String,
    result: Option<BackendEvent>,
    last_error: Option<String>,
    steps: usize,
    rounds: usize,
    answers: Vec<String>,
    /// It refused one of the app's tools by itself, and that was said.
    refuses: bool,
    /// What it has begun and not ended, by its id, else by its kind: how many.
    under_way: BTreeMap<String, usize>,
}

fn failed(message: &str, auth: bool) -> BackendEvent {
    let (words, passes) = provider_trouble::of_a_program(message);
    BackendEvent::Failed { message: words, auth, retryable: passes || message.contains(LIMIT) }
}

impl CodexStream {
    /// `finished`: how it ended, else the last thing that went wrong.
    #[must_use]
    pub fn finished(&self) -> Option<BackendEvent> {
        self.result.clone().or_else(|| self.last_error.as_deref().map(|e| failed(e, looks_like_auth(e))))
    }

    /// `steps`: how often it has begun on something: words, a thought or a call. Not at
    /// `turn.started`: nothing has come of what it was sent yet, and whether its thread holds it is not known.
    #[must_use]
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// How often it has said or thought something: what comes between one round of calls and the next, for it does not say where a round of the
    /// model's begins.
    #[must_use]
    pub fn rounds(&self) -> usize {
        self.rounds
    }

    /// What tools answered it since this was last asked, a text each, where it says: an older Codex says of a call only that it is over.
    pub fn tool_answers(&mut self) -> Vec<String> {
        std::mem::take(&mut self.answers)
    }

    /// `line(raw)`: what a line of its stream says; nothing for one that is no event.
    pub fn line(&mut self, raw: &str) -> Vec<BackendEvent> {
        let mut out = Vec::new();
        let Some(o) = event(raw) else { return out };
        match str(&o, "type") {
            Some("thread.started") => {
                out.extend(str(&o, "thread_id").map(|id| BackendEvent::Session(id.to_string())));
            }
            Some(kind @ ("item.started" | "item.updated" | "item.completed")) => {
                if let Some(item) = o.get("item").and_then(Element::as_object) {
                    self.steps += usize::from(str(item, "type") != Some("error"));
                    self.rounds += usize::from(matches!(str(item, "type"), Some("agent_message" | "reasoning")));
                    let done = kind == "item.completed";
                    if done && str(item, "type") == Some("mcp_tool_call") {
                        let of = |key| item.get(key).and_then(Element::as_object);
                        let answered = of("result").map(|result| texts(result.get("content")));
                        let failed = of("error").and_then(|e| str(e, "message")).map(str::to_string);
                        let refused = |why: &String| REFUSED.iter().any(|words| why.starts_with(words));
                        if str(item, "server") == Some(MCP_NAME)
                            && failed.as_ref().is_some_and(refused)
                            && !std::mem::replace(&mut self.refuses, true)
                        {
                            out.push(BackendEvent::Status(TOO_OLD.to_string()));
                        }
                        self.answers.extend(answered.or(failed));
                    }
                    let began = self.begins(item, kind);
                    self.item(item, (began, done), &mut out);
                }
            }
            Some("error") => {
                if let Some(message) = str(&o, "message") {
                    self.last_error = Some(message.to_string());
                    if message.starts_with("Reconnecting") {
                        let said = message.split_once(" (").map_or(message, |(before, _)| before);
                        out.push(BackendEvent::Status(kotlin::trim(said).to_string()));
                    }
                }
            }
            Some("turn.completed") => {
                let usage = o.get("usage").and_then(Element::as_object).map(|u| Usage {
                    input: long(u, "input_tokens").wrapping_sub(long(u, "cached_input_tokens")),
                    output: long(u, "output_tokens"),
                    cache_read: long(u, "cached_input_tokens"),
                    ..Usage::default()
                });
                self.result = Some(BackendEvent::Finished {
                    stop: StopReason::End,
                    turn: None,
                    usage,
                    text: kotlin::trim(&self.text).to_string(),
                    served: String::new(),
                });
            }
            Some("turn.failed") => {
                let said = o.get("error").and_then(Element::as_object).and_then(|e| str(e, "message"));
                let message = said.or(self.last_error.as_deref()).unwrap_or("Codex stopped with an error.");
                self.result = Some(failed(message, looks_like_auth(message) || message.contains("401")));
            }
            _ => {}
        }
        out
    }

    /// Whether `item` is told of for the first time by a line of `kind`: one may be told of only once it is over.
    fn begins(&mut self, item: &Object, kind: &str) -> bool {
        let key = str(item, "id").or_else(|| str(item, "type")).unwrap_or_default().to_string();
        let known = self.under_way.contains_key(&key);
        match kind {
            "item.completed" => {
                if let Some(many) = self.under_way.get_mut(&key) {
                    *many -= 1;
                    if *many == 0 {
                        self.under_way.remove(&key);
                    }
                }
                !known
            }
            "item.updated" if known => false,
            _ => {
                *self.under_way.entry(key).or_default() += 1;
                true
            }
        }
    }

    fn item(&mut self, item: &Object, (began, done): (bool, bool), out: &mut Vec<BackendEvent>) {
        let seen = |name: &str, summary: Option<&str>| BackendEvent::ToolSeen {
            name: name.to_string(),
            summary: summary.unwrap_or("").to_string(),
        };
        match str(item, "type") {
            Some("agent_message") if done => {
                let Some(more) = str(item, "text").filter(|t| !kotlin::is_blank(t)) else { return };
                if !self.text.is_empty() {
                    self.text.push_str("\n\n");
                    out.push(BackendEvent::TextDelta("\n\n".to_string()));
                }
                self.text.push_str(more);
                out.push(BackendEvent::TextDelta(more.to_string()));
            }
            Some("reasoning") if !done => out.push(BackendEvent::Status("Thinking".to_string())),
            Some("mcp_tool_call") if str(item, "server") == Some(MCP_NAME) => {}
            Some("web_search") if began => out.push(seen("web_search", str(item, "query"))),
            // Under its server's name, so that it passes for no tool of ours or of Codex's own.
            Some("mcp_tool_call") if began => {
                let (tool, server) = (str(item, "tool").unwrap_or("tool"), str(item, "server"));
                out.push(seen(&format!("{}/{tool}", server.unwrap_or_default()), server));
            }
            Some("command_execution") if began => out.push(seen("command", str(item, "command"))),
            Some("error") => out.extend(str(item, "message").map(|m| BackendEvent::Status(take(m, 200)))),
            // Whatever else it does, now or in a later version, is a tool of its own like these.
            of if began && !of.is_some_and(|of| WORDS.contains(&of)) => {
                out.push(seen(str(item, "tool").or(of).unwrap_or("tool"), of));
            }
            _ => {}
        }
    }
}
