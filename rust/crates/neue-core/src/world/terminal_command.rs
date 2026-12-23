//! `core/world/TerminalCommand.kt`: a line typed at the World's Terminal, read here and run by the Terminal as the
//! person's own; and the lines typed before.
//!
//! Parity lane: `world-terminal`.

use crate::json::{self, Element, Object};
use crate::kotlin;

use super::desk::world_address::{self, HOME, WorldAddress};
use super::instruments;
use super::world_codec::{lang, safe};

/// `TerminalCommand`.
#[derive(Debug, Clone, PartialEq)]
pub enum TerminalCommand {
    /// Runs a file.
    Run(String),
    /// Evaluates JavaScript.
    Js(String),
    /// Evaluates Python, where Python is allowed.
    Py(String),
    /// Runs an instrument, with its arguments.
    Tool(String, Object),
    /// Opens a page.
    Open(WorldAddress),
    /// Lists the files, or a folder's.
    Ls(Option<String>),
    /// Prints a file.
    Cat(String),
    /// Clears the Terminal.
    Clear,
    /// Prints [`HELP`].
    Help,
    /// Nothing typed.
    Blank,
    /// A line that does not read: why, in words that say what would.
    Wrong(String),
}

/// `TerminalCommand.Completion`: the line as far as Tab is sure of it, and the choices when more than one is left.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    /// `line`.
    pub line: String,
    /// `choices`.
    pub choices: Vec<String>,
}

/// `TerminalCommand.HELP`: each command and what it does.
pub const HELP: &[(&str, &str)] = &[
    ("run <file>", "Runs a .js or .py file of this world"),
    ("js <code>", "Evaluates JavaScript here and prints the value"),
    ("py <code>", "The same in Python, where Python is allowed on this computer"),
    ("tool <name> {json}", "Runs an instrument with its arguments"),
    ("open <address>", "Opens a page, a file or an app: world://home, world://boards/<id>, world://files/<path>"),
    ("ls [folder]", "Lists the world's files"),
    ("cat <file>", "Prints a file"),
    ("clear", "Clears the Terminal"),
    ("help", "This list"),
];

const VERBS: [&str; 9] = ["run", "js", "py", "tool", "open", "ls", "cat", "clear", "help"];

/// `TerminalCommand.parse(line)`.
#[must_use]
pub fn parse(line: &str) -> TerminalCommand {
    use TerminalCommand as T;
    let s = kotlin::trim(line);
    if s.is_empty() {
        return T::Blank;
    }
    let (verb, rest) = s.split_once(' ').unwrap_or((s, ""));
    let (verb, rest) = (kotlin::lowercase(verb), kotlin::trim(rest));
    let wrong = |why: &str| T::Wrong(why.to_string());
    let inside = |what: &str| T::Wrong(format!("\u{201c}{rest}\u{201d} is not a {what} inside the world"));
    match verb.as_str() {
        "run" if rest.is_empty() => wrong("run needs a file: run openings.js"),
        "run" => match safe(rest) {
            None => inside("path"),
            Some(p) if lang(&p).is_none() => T::Wrong(format!("{p} is not code: only .js and .py files run")),
            Some(p) => T::Run(p),
        },
        "js" | "node" if rest.is_empty() => wrong("js needs code: js ygo.atLeast(40, 3, 5, 1)"),
        "js" | "node" => T::Js(rest.to_string()),
        "py" | "python" | "python3" if rest.is_empty() => wrong("py needs code: py print(1 + 1)"),
        "py" | "python" | "python3" => T::Py(rest.to_string()),
        "tool" | "instrument" => tool(rest),
        "open" if rest.is_empty() => wrong("open needs an address: open world://home"),
        "open" => match world_address::parse(rest) {
            WorldAddress::Unknown(_, why) => T::Wrong(format!("no page at {rest}: {why}")),
            found => T::Open(found),
        },
        "ls" | "dir" if rest.is_empty() => T::Ls(None),
        "ls" | "dir" => safe(rest).map_or_else(|| inside("folder"), |p| T::Ls(Some(p))),
        "cat" | "type" if rest.is_empty() => wrong("cat needs a file: cat notes/plan.md"),
        "cat" | "type" => safe(rest).map_or_else(|| inside("path"), T::Cat),
        "clear" | "cls" => T::Clear,
        "help" | "?" => T::Help,
        _ => T::Wrong(format!("no command \u{201c}{verb}\u{201d} \u{2014} {}; help lists them", VERBS.join(", "))),
    }
}

fn tool(rest: &str) -> TerminalCommand {
    let all = instruments::names_in_line();
    if rest.is_empty() {
        return TerminalCommand::Wrong(format!(
            "tool needs an instrument: tool openings {{\"deck\":\"open\"}} \u{2014} {all}"
        ));
    }
    let name = kotlin::trim(rest.split([' ', '{']).next().unwrap_or_default());
    let given = kotlin::trim(rest.strip_prefix(name).unwrap_or(rest));
    let args = match json::parse(given) {
        _ if given.is_empty() => Object::default(),
        Ok(Element::Object(args)) => args,
        _ => {
            return TerminalCommand::Wrong(format!(
                "the arguments are a JSON object: tool {name} {{\"deck\":\"open\"}}"
            ));
        }
    };
    if !instruments::names().contains(&name) && !["guide", "list"].contains(&name) {
        return TerminalCommand::Wrong(format!("no instrument \u{201c}{name}\u{201d} \u{2014} {all}"));
    }
    TerminalCommand::Tool(name.to_string(), args)
}

/// `TerminalCommand.complete(line, files, instruments)`: Tab: the verb, a file's name or an instrument, as far as every
/// choice agrees.
#[must_use]
pub fn complete(line: &str, files: &[String], instruments: &[String]) -> Completion {
    let lead = kotlin::trim_start(line);
    let spaced = |xs: &mut dyn Iterator<Item = &str>| xs.map(|x| format!("{x} ")).collect::<Vec<_>>();
    let Some((verb, word)) = lead.split_once(' ') else {
        return finish("", lead, spaced(&mut VERBS.into_iter()));
    };
    let word = kotlin::trim_start(word);
    let pool = match kotlin::lowercase(verb).as_str() {
        "run" => files.iter().filter(|f| lang(f).is_some()).cloned().collect(),
        "cat" | "ls" => files.to_vec(),
        "tool" | "instrument" => spaced(&mut instruments.iter().map(String::as_str)),
        "open" => files.iter().map(|f| WorldAddress::File(f.clone()).format()).chain([HOME.to_string()]).collect(),
        _ => Vec::new(),
    };
    finish(&lead[..lead.len() - word.len()], word, pool)
}

fn finish(head: &str, word: &str, pool: Vec<String>) -> Completion {
    let mut choices: Vec<String> = pool.into_iter().filter(|p| p.starts_with(word)).collect();
    choices.sort_by(|a, b| kotlin::compare(a, b));
    let common = |a: &str, b: &str| -> usize {
        a.chars().zip(b.chars()).take_while(|(x, y)| x == y).map(|(x, _)| x.len_utf8()).sum()
    };
    let Some(first) = choices.first() else {
        return Completion { line: format!("{head}{word}"), choices };
    };
    let agreed = choices.iter().fold(first.as_str(), |a, b| &a[..common(a, b)]);
    let line = format!("{head}{agreed}");
    let left = if choices.len() > 1 { choices } else { Vec::new() };
    Completion { line, choices: left.iter().map(|c| kotlin::trim_end(c).to_string()).collect() }
}

/// `TerminalHistory`: the Terminal's ↑ and ↓: lines typed before, the newest last.
#[derive(Debug, Clone, Default)]
pub struct TerminalHistory {
    lines: Vec<String>,
    at: usize,
}

/// `TerminalHistory.MAX`: the lines kept.
pub const MAX_LINES: usize = 200;

impl TerminalHistory {
    /// `TerminalHistory(lines)`.
    #[must_use]
    pub fn new(lines: &[String]) -> Self {
        let lines = lines[lines.len().saturating_sub(MAX_LINES)..].to_vec();
        Self { at: lines.len(), lines }
    }

    /// `all`.
    #[must_use]
    pub fn all(&self) -> &[String] {
        &self.lines
    }

    /// `push(line)`.
    pub fn push(&mut self, line: &str) {
        let s = kotlin::trim(line);
        if !s.is_empty() && self.lines.last().is_none_or(|l| l != s) {
            self.lines.push(s.to_string());
        }
        if self.lines.len() > MAX_LINES {
            self.lines.remove(0);
        }
        self.at = self.lines.len();
    }

    /// `up()`: the line before, none at the oldest.
    pub fn up(&mut self) -> Option<&str> {
        self.at = self.at.checked_sub(1)?;
        Some(&self.lines[self.at])
    }

    /// `down()`: the line after, empty past the newest.
    pub fn down(&mut self) -> Option<&str> {
        if self.at >= self.lines.len() {
            return None;
        }
        self.at += 1;
        Some(self.lines.get(self.at).map_or("", String::as_str))
    }
}
