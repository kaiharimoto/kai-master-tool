//! `core/ai/cli/Cli.kt`: the coding-plan command-line apps, Claude Code and Codex: what each is started with, and its stream
//! read a line at a time. Starting one and reading its pipes is the host's.

pub mod account;
pub mod claude;
pub mod codex;
pub mod unread;

use crate::ai::agent_loop::TurnRequest;
use crate::ai::chat::{ChatTurn, Role};
use crate::ai::providers::providers::{self, Wire};
use crate::ai::take;
use crate::ai::tool_spec::content_or_null;
use crate::json::{self, Element, Object};
use crate::kotlin;

/// `CliNames.MCP_NAME`: the app's own server, as a command-line app knows it.
pub const MCP_NAME: &str = "neue";
/// `CliNames.CLAUDE_PREFIX`: what Claude Code puts before the app's tools.
pub const CLAUDE_PREFIX: &str = "mcp__neue__";
/// `CliCarry.CAP`: at most this many characters of an earlier conversation are carried, the newest kept.
pub const CAP: usize = 60_000;

/// `CliWeb`: which of a command-line app's own web tools a turn may use. None unless offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CliWeb {
    /// It may search.
    pub search: bool,
    /// It may read a page.
    pub fetch: bool,
}

impl CliWeb {
    /// `CliWeb.offered(tools)`: from the names of the tools the turn offers.
    #[must_use]
    pub fn offered(tools: &[&str]) -> Self {
        Self { search: tools.contains(&"web_search"), fetch: tools.contains(&"web_fetch") }
    }

    /// `CliWeb.forTurn(request)`: only where the turn may reach the web on the provider's side.
    #[must_use]
    pub fn for_turn(request: &TurnRequest) -> Self {
        if !request.server_web {
            return Self::default();
        }
        Self::offered(&request.tools.iter().map(|t| t.name.as_str()).collect::<Vec<_>>())
    }

    /// `CliWeb.inHands(provider, tools, open)`: whether the provider's own web is in the hands of a turn on `provider` offered
    /// `tools`, where the person's word and the run's profile leave it `open`: an OpenAI-compatible endpoint has none. What an
    /// agent's request is given and what marks it as reading outside from its start are both this answer. A provider this build
    /// does not know is taken to have one.
    #[must_use]
    pub fn in_hands(provider: &str, tools: &[&str], open: bool) -> bool {
        let none = providers::by_id(Some(provider)).is_some_and(|p| p.wire == Wire::OpenaiCompat);
        open && !none && Self::offered(tools) != Self::default()
    }

    /// `CliWeb.byItself(model)`: whether it reads the web by itself, asked or not and with no tool of the app's. Read off its
    /// name, the only thing that says so; what it writes is marked as read outside. `OpenRouter` also lets a person turn web
    /// search on for a whole account: nothing that comes back says so, and the app cannot see it.
    #[must_use]
    pub fn by_itself(model: &str) -> bool {
        let model = kotlin::lowercase(model);
        [":online", "perplexity/", "sonar", "-search", "deep-research", "compound"]
            .iter()
            .any(|word| model.contains(word))
    }
}

/// `CliLaunch`: one start of a command-line app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliLaunch {
    /// The program and its arguments.
    pub args: Vec<String>,
    /// What is written to it.
    pub stdin: String,
    /// What is added to its environment.
    pub env: Vec<(String, String)>,
}

/// `CliCarry.lostSession(text)`: whether a failed run's words are Claude Code's that it has no such conversation.
#[must_use]
pub fn lost_session(text: Option<&str>) -> bool {
    text.is_some_and(|t| kotlin::lowercase(t).contains("no conversation found"))
}

/// `CliCarry.message(history, message, cap)`: `message` with the words of `history` before it, the person's and Ai's alone,
/// the newest kept within `cap`.
#[must_use]
pub fn carried(history: &[ChatTurn], message: &str, cap: usize) -> String {
    let current = history.iter().rposition(|t| t.role == Role::User && !t.is_tool_results());
    let mut kept = Vec::new();
    let mut size = 0;
    for turn in history[..current.unwrap_or(history.len())].iter().rev() {
        let words = turn.text();
        if turn.is_tool_results() || kotlin::is_blank(&words) {
            continue;
        }
        // What the supervisor, a schedule or Claude said is by their name, never the person's.
        let who = match turn.role {
            Role::User if turn.by.is_empty() => "Person",
            Role::User => turn.by.as_str(),
            Role::Assistant => "Ai",
        };
        let line = format!("{who}: {}", kotlin::trim(&words));
        let long = kotlin::length(&line);
        if size + long > cap {
            break;
        }
        size += long + 2;
        kept.push(line);
    }
    if kept.is_empty() {
        return message.to_string();
    }
    kept.reverse();
    format!(
        "<earlier_conversation>\nWhat was said before this message, carried over from an earlier session:\n\n{}\n\
         </earlier_conversation>\n\n{message}",
        kept.join("\n\n")
    )
}

/// What the person said before the last message that the program never took up: the run was stopped, or ended, before. Its own
/// conversation may not hold it, so it goes with the next message. One it had begun on ([`taken`]) never does, though Ai had said
/// no word yet: it may have carried it out.
#[must_use]
pub fn unheard(history: &[ChatTurn]) -> Vec<&ChatTurn> {
    let from = history.iter().rposition(|t| t.role == Role::Assistant).map_or(0, |at| at + 1);
    let mut said: Vec<&ChatTurn> = history[from..].iter().filter(|t| !t.is_tool_results()).collect();
    said.pop();
    said.retain(|t| !t.taken);
    said
}

/// What was said in `turns` since Ai's last word, marked as taken up by the program, but for the last `left` of it.
pub fn taken(turns: &mut [ChatTurn], left: usize) {
    let since = turns.iter_mut().rev().take_while(|t| t.role != Role::Assistant);
    for turn in since.filter(|t| !t.is_tool_results()).skip(left) {
        turn.taken = true;
    }
}

/// Ai's `answer` put in its place in `turns`: before the queued words at the end that the program never took up, since it was
/// said without them. After them, they would pass for heard, and nobody would ever tell the program.
pub fn answered(turns: &mut Vec<ChatTurn>, answer: ChatTurn) {
    let unread = |t: &&ChatTurn| t.role == Role::User && !t.is_tool_results() && t.has_queued() && !t.taken;
    let waiting = turns.iter().rev().take_while(unread).count();
    turns.insert(turns.len() - waiting, answer);
}

/// The texts of a tool's answer as the programs print it: one, or blocks of which the text ones count.
fn texts(content: Option<&Element>) -> String {
    match content {
        Some(Element::Array(blocks)) => {
            let blocks = blocks.iter().filter_map(Element::as_object);
            blocks.filter_map(|b| str(b, "text")).collect::<Vec<_>>().join("\n")
        }
        other => other.and_then(content_or_null).unwrap_or_default().to_string(),
    }
}

/// `summarise(input)`: a tool call's input in a few words, for its line in the chat.
#[must_use]
pub fn summarise(input: Option<&Object>) -> String {
    let Some(input) = input else { return String::new() };
    let first = ["query", "url", "prompt", "command"].into_iter().find_map(|key| str(input, key));
    take(first.unwrap_or(&json::to_text(&Element::Object(input.clone()))), 120)
}

/// Adds words to a command line.
fn put(args: &mut Vec<String>, more: &[&str]) {
    args.extend(more.iter().map(ToString::to_string));
}

/// A line of a stream as an object: none for anything else, which is no event.
fn event(raw: &str) -> Option<Object> {
    let line = kotlin::trim(raw);
    if !line.starts_with('{') {
        return None;
    }
    match json::parse_strict(line) {
        Ok(Element::Object(o)) => Some(o),
        _ => None,
    }
}

fn str<'a>(o: &'a Object, key: &str) -> Option<&'a str> {
    o.get(key).and_then(content_or_null)
}

fn long(o: &Object, key: &str) -> i64 {
    o.get(key).and_then(Element::long_or_null).unwrap_or(0)
}

/// `booleanOrNull`: `true` or `false` in any case, quoted or not.
fn truth(e: Option<&Element>) -> Option<bool> {
    let said = e.and_then(content_or_null)?;
    [true, false].into_iter().find(|b| kotlin::equals_ignore_case(said, &b.to_string()))
}
