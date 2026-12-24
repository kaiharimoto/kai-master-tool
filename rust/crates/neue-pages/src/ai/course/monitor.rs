//! A study watched (`StudyMonitor.kt`, `CourseMonitor.kt`): what it is reading beside what it is writing, and its thinking under
//! them. It is fed by every tool the study calls, and kept only while the app is open. Nothing here asks for a frame: what
//! arrives is told on a tick, as an answer's words are.

use std::cell::Cell;
use std::rc::Rc;

use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::tool_spec::{bool as yes, int, string, strings};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::ydk::deck_exports::unbase64;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::Image;
use skia_safe::textlayout::TextAlign;

use super::Studies;
use crate::ai::context::labelled;
use crate::ai::lazy::Lazy;
use crate::shell::{After, App, Dialog};

const CLOSE: &str = "ai:monitor:close";
/// The two panes' boxes.
const READING: &str = "scroll:dialog:ai:reading";
const WRITING: &str = "scroll:dialog:ai:writing";

/// How much of a page is kept to be shown, of its thinking, how many things written, and how much of each.
const READ_CAP: usize = 60_000;
const THINK_CAP: usize = 4_000;
const WRITTEN_CAP: usize = 300;
const SHOWN: usize = 6_000;
/// How much of its thinking the dialog shows.
const THOUGHT: usize = 420;

/// The tools whose results are something read.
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

/// What it is reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    /// What it is called.
    pub title: String,
    /// Its words.
    pub text: String,
    /// Where it is from: `ch. 4`.
    pub from: String,
}

/// Something it wrote, or was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// `notes`, `playbook`, `guide`, `exam` or `refused`.
    pub kind: &'static str,
    /// What it is about.
    pub from: String,
    /// What it is called.
    pub title: String,
    /// Its words.
    pub text: String,
}

/// What a study reads and writes, as it does.
#[derive(Default)]
pub struct Monitor {
    reading: Option<Reading>,
    picture: Option<(Image, String)>,
    written: Vec<Rc<Written>>,
    thinking: String,
    /// How many things have been read and written: what is on show is followed by them, and never by how many are kept.
    reads: u64,
    writes: u64,
}

/// The first `n` UTF-16 units of `text`, or its last (`take`, `takeLast`).
pub(in crate::ai) fn first(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&units)
}

fn last(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().collect();
    String::from_utf16_lossy(&units[units.len().saturating_sub(n)..])
}

/// A result without the envelope outside words come in: the words themselves.
fn unwrapped(text: &str) -> &str {
    let named = |tag: &str| !tag.is_empty() && tag.bytes().all(|b| b.is_ascii_lowercase() || b == b'_');
    let opened = || {
        let (tag, rest) = text.strip_prefix('<')?.split_once(" source=\"")?;
        let (_, rest) = rest.split_once('"')?;
        let rest = rest.strip_prefix('>').filter(|_| named(tag))?;
        Some(rest.strip_prefix('\n').unwrap_or(rest))
    };
    let text = opened().unwrap_or(text);
    let closed = || {
        let (before, tag) = kotlin::trim_end(text).strip_suffix('>')?.rsplit_once("</")?;
        named(tag).then(|| before.strip_suffix('\n').unwrap_or(before))
    };
    closed().unwrap_or(text)
}

/// What a call is about: a chapter, a replay, what it names, else the tool itself.
fn from(name: &str, input: &Object) -> String {
    let notes = if name.ends_with("notes") { " notes" } else { "" };
    if let Some(n) = int(input, "chapter") {
        format!("ch. {n}{notes}")
    } else if let Some(n) = int(input, "replay") {
        format!("replay {n}{notes}")
    } else {
        string(input, "ref").map_or_else(|| name.replace('_', " "), str::to_string)
    }
}

/// A playbook's entry as it was written, in words.
fn entry(e: &Object) -> String {
    let mut lines = Vec::new();
    let said =
        [("against", "Against"), ("situation", "When"), ("choice", "Do"), ("end_board", "Ends on"), ("why", "Why")];
    for (key, label) in said {
        lines.extend(string(e, key).map(|words| format!("{label}: {words}")));
    }
    let list = |key, label: &str, between: &str| {
        let all = strings(e, key);
        (!all.is_empty()).then(|| format!("{label}: {}", all.join(between)))
    };
    lines.extend(list("needs", "Needs", ", "));
    if let Some(Element::Array(steps)) = e.get("steps") {
        for (k, step) in steps.iter().enumerate() {
            let words = if let Some(step) = step.as_object() {
                let of = |key| string(step, key).unwrap_or_default();
                let result = string(step, "result").map_or(String::new(), |r| format!(" \u{2192} {r}"));
                format!("{}: {}{result}", of("card"), of("action"))
            } else {
                json::to_text(step).trim_matches('"').to_string()
            };
            lines.push(format!("{}. {words}", k + 1));
        }
    }
    lines.extend(list("through", "Plays through", "; "));
    lines.extend(list("weak_to", "Weak to", "; "));
    lines.extend(string(e, "body").map(str::to_string));
    kotlin::trim(&lines.join("\n")).to_string()
}

impl Monitor {
    /// What it reads now.
    pub fn reading(&self) -> Option<&Reading> {
        self.reading.as_ref()
    }

    /// What it wrote, the oldest first.
    pub fn written(&self) -> &[Rc<Written>] {
        &self.written
    }

    /// Its thinking, the latest part.
    pub fn thinking(&self) -> &str {
        &self.thinking
    }

    /// Something read, from `from`.
    pub fn reads(&mut self, title: &str, text: &str, from: &str) {
        self.reads += 1;
        self.reading = Some(Reading { title: title.into(), text: first(text, READ_CAP), from: from.into() });
    }

    /// A picture of what it reads, and what it says. One that is no picture is passed over.
    pub fn shows(&mut self, picture: &[u8], caption: &str) {
        if let Ok(image) = crate::faces::decode(0, picture) {
            self.picture = Some((image, caption.to_string()));
        }
    }

    /// More of its thinking.
    pub fn thinks(&mut self, more: &str) {
        self.thinking.push_str(more);
        self.thinking = last(&self.thinking, THINK_CAP);
    }

    /// A new step: its thinking starts afresh, and what it read and wrote stays.
    pub fn step(&mut self) {
        self.thinking = String::new();
    }

    /// Something written that no tool wrote: an exam's answer beside the author's play.
    pub fn notes(&mut self, kind: &'static str, from: &str, title: &str, text: &str) {
        self.wrote(kind, from.to_string(), title.to_string(), text);
    }

    fn wrote(&mut self, kind: &'static str, from: String, title: String, text: &str) {
        self.writes += 1;
        self.written.push(Rc::new(Written { kind, from, title, text: first(text, SHOWN) }));
        let over = self.written.len().saturating_sub(WRITTEN_CAP);
        self.written.drain(..over);
    }

    /// What a call shows: something read, on the one side; something written, or refused, on the other.
    pub fn saw(&mut self, call: &ToolUse, result: &ToolResult) {
        let name = call.name.strip_prefix("mcp__neue__").unwrap_or(&call.name);
        let input = &call.input;
        let own = |key| string(input, key).unwrap_or_default().to_string();
        match name {
            _ if READS.contains(&name) => {
                if result.is_error {
                    return;
                }
                let title = if kotlin::is_blank(&result.summary) { name } else { &result.summary };
                self.reads(title, unwrapped(&result.content), &from(name, input));
                if !["course_frames", "course_pictures"].contains(&name) {
                    self.picture = None;
                }
                let bytes = result.pictures.first().and_then(|p| p.data.as_deref()).and_then(unbase64);
                if let Some(bytes) = bytes {
                    self.shows(&bytes, &result.summary);
                }
            }
            "course_notes" | "replay_notes" if result.is_error => {
                self.wrote("refused", from(name, input), "Notes not kept".into(), &result.content);
            }
            "course_notes" | "replay_notes" => {
                let title = if yes(input, "append") == Some(true) { "Notes, continued" } else { "Notes" };
                self.wrote("notes", from(name, input), title.into(), &own("notes"));
            }
            "playbook_write" if result.is_error => {
                self.wrote("refused", "playbook".into(), "Not kept".into(), &result.content);
            }
            "playbook_write" => self.wrote_entries(input, result),
            "memory" if string(input, "scope") != Some("guide") => {}
            "memory" if result.is_error => {
                self.wrote("refused", "guide".into(), "Not written to the guide".into(), &result.content);
            }
            "memory" => {
                let text = string(input, "text").unwrap_or(&result.summary);
                self.wrote("guide", "guide".into(), format!("Guide: {}", own("action")), text);
            }
            _ => {}
        }
    }

    fn wrote_entries(&mut self, input: &Object, result: &ToolResult) {
        let op = string(input, "op").unwrap_or_default();
        let one = || input.get("entry").and_then(Element::as_object).into_iter().collect();
        let entries: Vec<&Object> = match input.get("entries") {
            Some(Element::Array(all)) => all.iter().filter_map(Element::as_object).collect(),
            _ => one(),
        };
        if entries.is_empty() {
            self.wrote("playbook", "playbook".into(), format!("Playbook: {op}"), &result.content);
        }
        for e in entries {
            let kind = string(e, "kind").unwrap_or(op).to_string();
            let title = string(e, "title").or_else(|| string(input, "id")).unwrap_or_default();
            self.wrote("playbook", kind, title.to_string(), &entry(e));
        }
    }
}

/// A study watched, over the app.
#[derive(Default)]
struct Watched {
    /// Where what is written is scrolled to.
    list: Rc<Lazy>,
    /// What it last followed: how many things had been read, and written.
    followed: Cell<(u64, u64)>,
}

/// The study watched.
pub fn open(app: &mut App) {
    app.open_dialog(Watched::default());
}

/// A box with what it is over it, as tall as its words or as tall as it may be.
pub(super) fn pane(over: Vec<Node>, under: Node) -> Node {
    let parts = over.into_iter().chain([under.weighted(1.0, false)]).collect();
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

fn reading(kit: &Kit, app: &App, m: &Monitor) -> Node {
    let Some(r) = &m.reading else {
        let none = "Nothing read yet. What the study opens appears here as it reads it.";
        return pane(vec![kit.label("Reading", false)], kit.words(none, false, true));
    };
    let mut over = vec![kit.label(&format!("Reading \u{b7} {}", r.from), false), title(kit, &r.title)];
    if let Some((image, caption)) = &m.picture {
        over.push(picture(kit, image, caption));
        if !kotlin::is_blank(caption) {
            over.push(kit.words(caption, false, true));
        }
    }
    let text = kit.words(&r.text, false, false).outside(vec![
        Modifier::Named(READING.into()),
        Modifier::VerticalScrolled(kit.px(crate::builder::SCROLL_REACH), app.scrolled(READING)),
        Modifier::Padding(0, kit.px(6.0), 0, 0),
    ]);
    pane(over, text)
}

fn title(kit: &Kit, words: &str) -> Node {
    kit.nu_text(words, Role::TextMedium, kit.colors.ink, Some(2), TextAlign::Left)
}

/// A page's or a video's picture, whole, as wide as the pane and no taller than it may be.
fn picture(kit: &Kit, image: &Image, caption: &str) -> Node {
    let (around, most) = (kit.px(6.0), kit.px(220.0));
    let (image, says) = (image.clone(), caption.to_string());
    Node::build((Bias::START, Bias::START), move |within| {
        let (wide, tall) = (image.width().max(1) as f32, image.height().max(1) as f32);
        // Never past its own size.
        let height = most.min(image.height()).min((within.max_width as f32 * tall / wide).round() as i32);
        Node::space().outside(vec![
            Modifier::Padding(0, around, 0, around),
            Modifier::FillMaxWidth,
            Modifier::Height(height),
            Modifier::Describes(says.clone()),
            crate::faces::whole_in(&image),
        ])
    })
}

fn writing(kit: &Kit, m: &Monitor, list: &Rc<Lazy>) -> Node {
    let over = vec![kit.label("Writing", false)];
    if m.written.is_empty() {
        let none = "Nothing written yet. Notes, playbook entries and the guide appear here as they are written.";
        return pane(over, kit.words(none, false, true));
    }
    let (kit, list, all) = (kit.clone(), Rc::clone(list), m.written.clone());
    let under = Node::build((Bias::START, Bias::START), move |within| {
        let between = kit.px(tokens().grid.line as f32);
        let size = (within.max_width, within.max_height);
        list.fitted((&kit, WRITING), size, (all.len(), between), |i| one(&kit, &all[i]))
    });
    pane(over, under)
}

/// Something written: what it is over its words.
fn one(kit: &Kit, w: &Written) -> Node {
    let from = &w.from;
    let label = match w.kind {
        "notes" => format!("Notes \u{b7} {from}"),
        "guide" => "Guide".to_string(),
        "refused" => format!("Not kept \u{b7} {from}"),
        "exam" => format!("Exam \u{b7} {from}"),
        _ => format!("Playbook \u{b7} {from}"),
    };
    let mut parts = vec![kit.label(&label, w.kind != "refused")];
    if !kotlin::is_blank(&w.title) {
        parts.push(title(kit, &w.title));
    }
    parts.push(kit.words(&w.text, false, false));
    Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
}

impl Dialog for Watched {
    fn title(&self, app: &App) -> String {
        let studies = app.held::<Studies>();
        let what = if studies.is_some_and(|s| s.exam.running) { "Exam" } else { "Studying" };
        let course = studies.and_then(|s| s.current.as_ref()).map_or("a course", |course| course.label());
        format!("{what} \u{b7} {course}")
    }

    fn describes(&self, app: &App) -> Option<String> {
        let studies = app.held::<Studies>();
        let line = studies.map_or("", |s| if s.exam.running { &s.exam.line } else { &s.line });
        Some(if kotlin::is_blank(line) { "Ready".to_string() } else { line.to_string() })
    }

    fn width(&self) -> f32 {
        1180.0
    }

    fn scrolls(&self) -> bool {
        false
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let m = &app.held::<Studies>()?.monitor;
        if self.followed.get().1 != m.writes {
            self.list.to(m.written.len().saturating_sub(1));
        }
        self.followed.set((self.followed.get().0, m.writes));
        let (left, right) = (reading(kit, app, m), writing(kit, m, &self.list));
        let most = |pane: Node, dp| pane.outside(vec![Modifier::HeightIn(0, kit.px(dp))]);
        let panes = if room >= kit.px(720.0) {
            let sides = vec![left.weighted(1.0, true), right.weighted(1.0, true)];
            most(Node::row(kit.px(20.0), Bias::START, sides).with(Modifier::FillMaxWidth), 620.0)
        } else {
            Node::column(kit.px(16.0), Bias::START, vec![most(left, 300.0), most(right, 340.0)])
                .with(Modifier::FillMaxWidth)
        };
        let mut parts = vec![panes];
        if !kotlin::is_blank(&m.thinking) {
            let latest = last(&m.thinking, THOUGHT);
            let latest = kotlin::trim(&latest);
            let words = kit.nu_text(latest, Role::Text, kit.colors.quiet, Some(4), TextAlign::Left);
            let above = kit.px(tokens().grid.line as f32);
            let held = labelled(kit, "Thinking", vec![words]);
            parts.push(held.outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, above, 0, 0)]));
        }
        Some(Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, _: &mut App, name: &str) -> After {
        if name == CLOSE { After::Closes } else { After::Stays }
    }

    fn moves(&mut self, list: &str, pixels: f32) -> Option<bool> {
        (list == WRITING).then(|| self.list.scrolled(pixels))
    }

    /// A new page is read from its top.
    fn lives(&mut self, app: &mut App, _: bool, _: i64) -> bool {
        let reads = app.held::<Studies>().map_or(0, |s| s.monitor.reads);
        let (was, writes) = self.followed.get();
        self.followed.set((reads, writes));
        was != reads && app.scrolls.remove(READING).is_some_and(|by| by > 0.0)
    }
}
