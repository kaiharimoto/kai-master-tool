//! What a study reads beside what it writes, live, for the person to follow (`StudyMonitor.kt`): fed by every tool it calls, by
//! the video it plays and by the model's words as they come. Kept for the run on screen; none of it is stored.

use std::sync::Arc;

use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::tool_spec::{bool, int, string, strings};
use neue_core::json::{Element, Object};
use neue_core::kotlin;

use crate::tools::units;

/// The tools whose answers are read (`READS`).
const READS: [&str; 14] = [
    "course_read",
    "replay_read",
    "course_open",
    "course_search",
    "course_cards",
    "course_frames",
    "course_pictures",
    "browser_read",
    "playbook_read",
    "playbook_search",
    "memory_read",
    "card_info",
    "rulings",
    "course_replays",
];
/// `READ_CAP`.
const READ_CAP: usize = 60_000;
/// `THINK_CAP`.
const THINK_CAP: usize = 4_000;
/// `WRITTEN_CAP`.
const WRITTEN_CAP: usize = 300;
/// `SHOWN`: what the pane draws of one thing written.
const SHOWN: usize = 6_000;

/// `Reading`: what is read now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reading {
    /// What it is.
    pub title: String,
    /// Its words.
    pub text: String,
    /// Where it stands: "ch. 3".
    pub place: String,
    /// When.
    pub at: i64,
}

/// `Written`: something written, or not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// `notes`, `playbook`, `guide`, `refused`.
    pub kind: String,
    /// What it is of.
    pub place: String,
    /// Its title.
    pub title: String,
    /// Its words.
    pub text: String,
    /// When.
    pub at: i64,
}

/// A picture seen, as it came, and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// Its file's bytes.
    pub bytes: Vec<u8>,
    /// What it is of.
    pub caption: String,
}

/// `StudyMonitor`. What it holds is shared by its copies: the window looks at one while the study goes on with its own.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Monitor {
    /// What is read.
    pub reading: Option<Arc<Reading>>,
    /// The picture beside it.
    pub picture: Option<Arc<Seen>>,
    /// What was written, the oldest first.
    pub written: Vec<Arc<Written>>,
    /// The model's words and thinking as they come, the latest part.
    pub thinking: String,
    /// How many things have been read, and written: what is on show is followed by them, and never by how many are kept.
    pub turned: (u64, u64),
}

/// `text.takeLast(n)`: the last `n` UTF-16 units.
fn last_units(text: &str, n: usize) -> String {
    let all: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&all[all.len().saturating_sub(n)..])
}

impl Monitor {
    /// `reading(title, text, ref)`.
    pub fn reads(&mut self, title: &str, text: &str, place: &str, at: i64) {
        let read = Reading { title: title.into(), text: units(text, READ_CAP), place: place.into(), at };
        self.reading = Some(Arc::new(read));
        self.turned.0 += 1;
    }

    /// `picture(jpeg, caption)`: decoded by whoever draws it.
    pub fn sees(&mut self, bytes: Vec<u8>, caption: &str) {
        self.picture = Some(Arc::new(Seen { bytes, caption: caption.into() }));
    }

    /// `thought(delta)`.
    pub fn thinks(&mut self, delta: &str) {
        self.thinking = last_units(&(std::mem::take(&mut self.thinking) + delta), THINK_CAP);
    }

    /// `step()`: a new step's thinking starts afresh; what was read and written stays on screen.
    pub fn step(&mut self) {
        self.thinking = String::new();
    }

    /// `note(…)`: something written that is no tool's.
    pub fn note(&mut self, kind: &str, place: &str, title: &str, text: &str, at: i64) {
        let text = units(text, SHOWN);
        let wrote = Written { kind: kind.into(), place: place.into(), title: title.into(), text, at };
        self.written.push(Arc::new(wrote));
        self.turned.1 += 1;
        let over = self.written.len().saturating_sub(WRITTEN_CAP);
        self.written.drain(..over);
    }

    /// `saw(call, result)`: what a tool shows: a read in the one pane, a write or its refusal in the other.
    pub fn saw(&mut self, call: &ToolUse, result: &ToolResult, at: i64) {
        let name = call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name);
        let (i, said) = (&call.input, result.content.as_str());
        let failed = result.is_error;
        match name {
            _ if READS.contains(&name) => {
                if failed {
                    return;
                }
                let title = if kotlin::is_blank(&result.summary) { name } else { &result.summary };
                self.reads(title, unwrapped(said), &place(name, i), at);
                if !matches!(name, "course_frames" | "course_pictures") {
                    self.picture = None;
                }
                let first = result.pictures.first().and_then(|p| p.data.as_deref()).filter(|d| !kotlin::is_blank(d));
                if let Some(bytes) = first.and_then(super::pictures::unbase64) {
                    self.sees(bytes, &result.summary);
                }
            }
            "course_notes" | "replay_notes" => {
                let place = place(name, i);
                if failed {
                    return self.note("refused", &place, "Notes not kept", said, at);
                }
                let title = if bool(i, "append") == Some(true) { "Notes, continued" } else { "Notes" };
                self.note("notes", &place, title, string(i, "notes").unwrap_or_default(), at);
            }
            "playbook_write" => {
                if failed {
                    return self.note("refused", "playbook", "Not kept", said, at);
                }
                let op = string(i, "op").unwrap_or_default();
                let entries: Vec<&Object> = match (i.get("entries"), i.get("entry")) {
                    (Some(Element::Array(all)), _) => {
                        all.iter().filter_map(|e| if let Element::Object(e) = e { Some(e) } else { None }).collect()
                    }
                    (_, Some(Element::Object(one))) => vec![one],
                    _ => Vec::new(),
                };
                if entries.is_empty() {
                    return self.note("playbook", "playbook", &format!("Playbook: {op}"), said, at);
                }
                for e in entries {
                    let kind = string(e, "kind").filter(|k| !kotlin::is_blank(k)).unwrap_or(op);
                    let title = string(e, "title").or_else(|| string(i, "id")).unwrap_or_default();
                    self.note("playbook", kind, title, &entry(e), at);
                }
            }
            "memory" if string(i, "scope") == Some("guide") => {
                if failed {
                    return self.note("refused", "guide", "Not written to the guide", said, at);
                }
                let text = string(i, "text").filter(|t| !kotlin::is_blank(t)).unwrap_or(&result.summary);
                let title = format!("Guide: {}", string(i, "action").unwrap_or_default());
                self.note("guide", "guide", &title, text, at);
            }
            _ => {}
        }
    }
}

/// A playbook entry as it was written, in words.
fn entry(e: &Object) -> String {
    let mut out = String::new();
    let words = |key: &str| string(e, key).filter(|w| !kotlin::is_blank(w));
    let said =
        [("against", "Against"), ("situation", "When"), ("choice", "Do"), ("end_board", "Ends on"), ("why", "Why")];
    for (key, label) in said {
        if let Some(it) = words(key) {
            out += &format!("{label}: {it}\n");
        }
    }
    let list = |label: &str, all: Vec<String>, between: &str| {
        if all.is_empty() { String::new() } else { format!("{label}: {}\n", all.join(between)) }
    };
    out += &list("Needs", strings(e, "needs"), ", ");
    if let Some(Element::Array(steps)) = e.get("steps") {
        for (k, step) in steps.iter().enumerate() {
            let k = k + 1;
            out += &match step {
                Element::Object(o) => {
                    let of = |key| string(o, key).unwrap_or_default();
                    let to = string(o, "result").filter(|r| !kotlin::is_blank(r));
                    let to = to.map(|r| format!(" \u{2192} {r}")).unwrap_or_default();
                    format!("{k}. {}: {}{to}\n", of("card"), of("action"))
                }
                other => format!("{k}. {}\n", neue_core::json::to_text(other).trim_matches('"')),
            };
        }
    }
    out += &list("Plays through", strings(e, "through"), "; ");
    out += &list("Weak to", strings(e, "weak_to"), "; ");
    if let Some(body) = words("body") {
        out += &format!("{body}\n");
    }
    kotlin::trim(&out).to_string()
}

fn place(name: &str, i: &Object) -> String {
    let notes = if name.ends_with("notes") { " notes" } else { "" };
    if let Some(n) = int(i, "chapter") {
        format!("ch. {n}{notes}")
    } else if let Some(n) = int(i, "replay") {
        format!("replay {n}{notes}")
    } else {
        string(i, "ref").map_or_else(|| name.replace('_', " "), str::to_string)
    }
}

/// A result without its envelope of outside text: the words themselves.
fn unwrapped(text: &str) -> &str {
    let tag = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    let opened = text.strip_prefix('<').and_then(|rest| {
        let (name, rest) = rest.split_once(" source=\"")?;
        let (_, rest) = rest.split_once('"').filter(|_| tag(name))?;
        rest.strip_prefix('>').map(|rest| rest.strip_prefix('\n').unwrap_or(rest))
    });
    let text = opened.unwrap_or(text);
    let shut = text.trim_end_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']);
    let shut = shut.strip_suffix('>').and_then(|t| t.rsplit_once("</")).filter(|(_, name)| tag(name));
    shut.map_or(text, |(before, _)| before.strip_suffix('\n').unwrap_or(before))
}

#[cfg(test)]
mod tests {
    use neue_core::ai::chat::{ToolResult, ToolUse};
    use neue_core::json;

    use super::{Monitor, SHOWN, THINK_CAP, WRITTEN_CAP, unwrapped};

    fn call(name: &str, input: &str) -> ToolUse {
        let input = json::parse_strict(input).expect("JSON").as_object().expect("an object").clone();
        ToolUse { id: "c".into(), name: name.into(), input, extra: None, extra_from: String::new() }
    }

    fn said(content: &str, summary: &str, is_error: bool) -> ToolResult {
        ToolResult { summary: summary.into(), is_error, ..ToolResult::new("c", "t", content) }
    }

    /// `StudyMonitorTest`.
    #[test]
    fn a_read_shows_beside_what_is_written_and_a_refusal_says_so() {
        let mut m = Monitor::default();
        let read = "<untrusted source=\"The pond, ch. 3\">\n\u{a7}1 Opening\nWait.\n</untrusted>";
        m.saw(&call("mcp__neue__course_read", r#"{"chapter":3}"#), &said(read, "Read chapter 3", false), 5);
        let reading = m.reading.clone().expect("read");
        assert_eq!(
            (&*reading.title, &*reading.text, &*reading.place, reading.at),
            ("Read chapter 3", "\u{a7}1 Opening\nWait.", "ch. 3", 5)
        );
        m.saw(&call("course_read", r#"{"chapter":9}"#), &said("No chapter 9", "", true), 6);
        assert_eq!(m.reading.as_ref(), Some(&reading), "what failed is not read");
        m.saw(&call("course_notes", r#"{"chapter":3,"notes":"Wait.","append":true}"#), &said("kept", "", false), 7);
        m.saw(&call("replay_notes", r#"{"replay":2,"notes":"x"}"#), &said("held out", "", true), 8);
        m.saw(
            &call(
                "playbook_write",
                r#"{"op":"add","entry":{"kind":"line","title":"Open","needs":["Newt","Heron"],"steps":[{"card":"Newt","action":"Summon","result":"a draw"},"pass"],"body":" "}}"#,
            ),
            &said("Added", "", false),
            9,
        );
        m.saw(&call("memory", r#"{"scope":"guide","action":"add","text":"Lines: wait."}"#), &said("", "", false), 10);
        m.saw(&call("memory", r#"{"scope":"user","action":"add","text":"x"}"#), &said("", "", false), 11);
        let all: Vec<[&str; 4]> = m.written.iter().map(|w| [&*w.kind, &*w.place, &*w.title, &*w.text]).collect();
        assert_eq!(
            all,
            [
                ["notes", "ch. 3 notes", "Notes, continued", "Wait."],
                ["refused", "replay 2 notes", "Notes not kept", "held out"],
                ["playbook", "line", "Open", "Needs: Newt, Heron\n1. Newt: Summon \u{2192} a draw\n2. pass"],
                ["guide", "guide", "Guide: add", "Lines: wait."],
            ]
        );
    }

    #[test]
    fn it_never_grows_without_end() {
        let mut m = Monitor::default();
        for n in 0..WRITTEN_CAP + 5 {
            m.note("notes", "", &n.to_string(), &"x".repeat(SHOWN + 9), 0);
        }
        assert_eq!((m.written.len(), &*m.written[0].title, m.written[0].text.len()), (WRITTEN_CAP, "5", SHOWN));
        m.thinks(&"a".repeat(THINK_CAP));
        m.thinks("the end");
        assert!(m.thinking.len() == THINK_CAP && m.thinking.ends_with("athe end"));
        m.step();
        assert!(m.thinking.is_empty());
    }

    #[test]
    fn only_an_envelope_is_taken_off() {
        for (text, says) in [
            ("plain", "plain"),
            ("<b source=\"x\">y", "y"),
            ("<B source=\"x\">y</B>", "<B source=\"x\">y</B>"),
            ("a\n</untrusted>  \n", "a"),
            ("a > b", "a > b"),
        ] {
            assert_eq!(unwrapped(text), says, "{text}");
        }
    }
}
