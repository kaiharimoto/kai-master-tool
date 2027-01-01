//! The Terminal (`TerminalApp.kt`, `docs/world/DESKTOP.md` §3.1): what each run said, and a line of the person's own: Enter
//! runs it, up and down bring back what was typed, Tab finishes a file's name or a study's. What was asked is in ink after its
//! `$`, what went wrong in medium, what came back in quiet: words, whatever a script printed.

use neue_core::world::instruments;
use neue_core::world::terminal_command;
use neue_kit::kit::Role;
use neue_kit::layout::{Bias, Kind, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::lazy::List;
use super::view::View;
use super::{CLEAR_LINES, LINE_HERE, PROMPT};
use crate::parts;
use crate::shell::Field;
use crate::world::{LineKind, TermLine, Worlds};

/// What the box its lines scroll in is called.
pub(super) const SCROLL: &str = "scroll:world:terminal";

/// `terminalSummary`: the phone's line about it.
pub fn summary(w: &Worlds) -> String {
    match (w.running(), w.terminal.last()) {
        (Some(label), _) => format!("Running {label}"),
        (None, Some(last)) => last.text.chars().take(80).collect(),
        (None, None) => "Nothing has run yet".into(),
    }
}

/// Tab at the prompt: the line as it is finished, and the choices printed when there are several.
pub(super) fn complete(w: &mut Worlds, field: &mut Field) {
    let studies: Vec<String> = instruments::names().into_iter().map(str::to_string).collect();
    let done = terminal_command::complete(field.text(), &w.files, &studies);
    *field = Field::new(done.line);
    if !done.choices.is_empty() {
        w.line(LineKind::Note, done.choices.join("   "));
    }
}

/// Where the last line of `words` stands within their box, `room` pixels wide at the most: how wide it is, its top and its
/// bottom, on whole pixels as Compose's `getLineTop` and `getLineBottom` have them.
fn last_line(words: &Node, (room, tall): (i32, f32)) -> (f32, f32, f32) {
    let Kind::Text(words) = &words.kind else { return (0.0, 0.0, 0.0) };
    let mut paragraph = words.paragraph();
    paragraph.layout(room as f32);
    let lines = paragraph.get_line_metrics();
    lines.last().map_or((0.0, 0.0, 0.0), |line| {
        // A line of the text style is twenty high. The paragraph's own descent is rounded up here, where Kotlin's is not.
        let top = line.baseline - line.ascent;
        let foot = top + f64::from(tall);
        (line.width as f32, top.floor() as f32, foot.floor() as f32)
    })
}

impl View<'_> {
    /// `TerminalTools`: Clear, once there is something to clear and nothing runs.
    pub(super) fn terminal_tools(&self) -> Vec<Node> {
        if self.worlds.terminal.is_empty() || self.worlds.running().is_some() {
            return Vec::new();
        }
        vec![self.bar_action("Clear", false, Press::new(CLEAR_LINES))]
    }

    /// `TerminalApp`.
    pub(super) fn terminal(&self, (width, height): (i32, i32)) -> Node {
        let (kit, w) = (self.kit, self.worlds);
        let prompt = self.px(if self.phone() { 44.0 } else { 34.0 });
        let room = (height - prompt).max(0);
        let running = w.running();
        let many = w.terminal.len() + usize::from(running.is_some());
        let (across, down) = (self.px(14.0), self.px(10.0));
        let list = List {
            name: SCROLL,
            size: (width, room),
            pad: (down, down, across),
            many,
            at: self.app.scrolled(SCROLL),
            // Every line's height is known as it is said, so its end is where it is; only those in sight are laid out again.
            at_once: usize::MAX,
            gone: w.forgotten,
            loose: running.is_some(),
        };
        let world = w.open.as_ref().map(|w| w.id.as_str());
        let list = self.page.lazy.column(
            &list,
            (world, self.kit.sp(Role::Text).to_bits()),
            |_| 0,
            |i| {
                let line = match (w.terminal.get(i), running) {
                    (Some(line), _) => self.line_of(line),
                    (None, label) => {
                        let words = kit.words(&format!("Running {}", label.unwrap_or_default()), false, true);
                        words.with(Modifier::Padding(0, self.px(4.0), 0, 0))
                    }
                };
                if i + 1 < many {
                    return line;
                }
                self.page.line.set(last_line(&line, (width - 2 * across, 20.0 * kit.density)));
                line.named(LINE_HERE)
            },
        );
        let mut layers = Vec::new();
        if w.terminal.is_empty() {
            let words = if w.running().is_some() {
                "Starting\u{2026}"
            } else {
                "Nothing has run yet. Ctrl Enter runs the file in the editor; help lists what you can type below."
            };
            let none = kit.words(words, false, true);
            layers.push(none.with(Modifier::Padding(across, across, across, across)));
        }
        layers.push(list);
        let lines = Node::stack((Bias::START, Bias::START), layers)
            .outside(vec![Modifier::Width(width), Modifier::Height(room)]);
        Node::column(0, Bias::START, vec![lines, self.prompt(width, prompt)])
    }

    fn line_of(&self, line: &TermLine) -> Node {
        let (ink, quiet) = (self.kit.colors.ink, self.kit.colors.quiet);
        let (role, colour) = match line.kind {
            LineKind::Command => (Role::Text, ink),
            LineKind::Err => (Role::TextMedium, ink),
            LineKind::Note | LineKind::Out => (Role::Text, quiet),
        };
        let asked = format!("$ {}", line.text);
        let words = if line.kind == LineKind::Command { &asked } else { &line.text };
        self.kit.nu_text(words, role, colour, None, TextAlign::Left)
    }

    /// `Prompt`: `›`, and what is typed.
    fn prompt(&self, width: i32, tall: i32) -> Node {
        let kit = self.kit;
        let kept = self.page.drafts.get(PROMPT).map_or("", String::as_str);
        let (said, caret) = parts::written(self.page.writing.as_ref(), PROMPT, kept);
        let hint = if said.is_empty() && caret.is_none() { "run, js, tool, open, ls, cat, help" } else { "" };
        let field = kit.bare_typed(said, hint, caret).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Is(Box::new(Is::a(What::Field).called("A command"))),
            Modifier::Named(PROMPT.into()),
            Modifier::Press(Press::field(PROMPT)),
        ]);
        let pad = self.px(14.0);
        let row = vec![kit.words("\u{203a}", false, false), field.weighted(1.0, true)];
        Node::row(self.px(8.0), Bias::CENTER, row).outside(vec![
            Modifier::Width(width),
            Modifier::Height(tall),
            Modifier::Padding(pad, 0, pad, 0),
        ])
    }
}
