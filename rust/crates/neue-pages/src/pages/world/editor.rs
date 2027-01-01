//! The Editor (`EditorApp.kt`, `docs/world/DESKTOP.md` §3): one file at a time, its lines numbered, its bar Run, the language,
//! the file's name for the world's others, and how it stands: Ai typing with Skip and Take over, the person's own edit with
//! Save, or saved. A file past a megabyte is read only, its lines drawn as they come into view.

use std::cmp::Reverse;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_core::world::world_codec::lang;
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::view::View;
use super::{AS_PAGE, CODE, EDITED_FILES, LETS_GO, RUN, SAVE, SKIP, TAKE_OVER};
use crate::parts;
use crate::shell::keys;
use crate::world::{LET_GO, Worlds};

/// Up to this many bytes a file is edited in place (`IN_PLACE`).
pub(super) const IN_PLACE: u64 = 1_000_000;
/// What the box the code scrolls in is called, and across.
pub(super) const SCROLL: &str = "scroll:world:code";
pub(super) const ACROSS: &str = "scroll:across:world:code";
pub(super) const LARGE: &str = "scroll:world:large";
/// More lines than this are laid out only where they are in sight: a page of them is a frame's work, and ten thousand are ten
/// frames'.
const AT_ONCE: usize = 400;
/// How many of the longest lines are measured for how wide such a text is.
const LONGEST: usize = 24;
/// A line of code, dp.
const LINE: f32 = 20.0;
/// The window's width, dp, under which its bar has room for its actions alone.
const CROWDED: f32 = 380.0;

/// `languageOf(path)`: `js`, `py`, or its ending.
pub fn language_of(path: &str) -> String {
    let ending = path.rsplit_once('.').map_or("text", |(_, ending)| ending);
    lang(path).map_or_else(|| kotlin::lowercase(ending), str::to_string)
}

/// `editorSummary`: the phone's line about it.
pub fn summary(w: &Worlds) -> String {
    let Some(path) = &w.editor_path else { return "No file open".into() };
    let lines = w.editor_text.matches('\n').count() + 1;
    let at_work = if w.is_typing() { " \u{b7} Ai at work" } else { "" };
    format!("{path} \u{b7} line {lines}{at_work}")
}

/// The lines of a text that are laid out, and the room of those that are not, pixels.
struct LinesShown {
    first: usize,
    end: usize,
    over: i32,
    under: i32,
    all: bool,
}

impl LinesShown {
    /// Where they are in the text.
    fn part(&self, text: &str) -> Range<usize> {
        if self.all {
            return 0..text.len();
        }
        let mut ends = text.match_indices('\n').map(|(at, _)| at);
        let start = if self.first == 0 { 0 } else { ends.nth(self.first - 1).map_or(text.len(), |at| at + 1) };
        let end = ends.nth(self.end - self.first - 1).unwrap_or(text.len());
        start..end
    }
}

impl View<'_> {
    /// `EditorApp`.
    pub(super) fn editor(&self, (width, height): (i32, i32)) -> Node {
        let bar = self.px(if self.phone() { 44.0 } else { 36.0 });
        let room = (width, (height - bar).max(0));
        let body = match &self.worlds.editor_path {
            None => {
                let pad = self.px(12.0);
                self.kit
                    .words("No file open: pick one in Files, or ask Ai to write one.", false, true)
                    .with(Modifier::Padding(pad, pad, pad, pad))
            }
            Some(path) if self.worlds.size_of(path).unwrap_or(0) > IN_PLACE => self.large(room),
            Some(_) => self.code(room),
        };
        Node::column(0, Bias::START, vec![self.editor_bar(width, bar), body])
    }

    fn editor_bar(&self, width: i32, tall: i32) -> Node {
        let (w, phone) = (self.worlds, self.phone());
        // Its window's title names the file, and what is done to it is what must be in reach.
        let crowded = parts::under(self.kit, width, CROWDED);
        let quiet = |words: &str, end: f32| {
            self.kit.words_line(words, true, TextAlign::Left).with(Modifier::Padding(0, 0, self.px(end), 0))
        };
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        let blocked = w.run_blocked();
        let run = Press::new(RUN)
            .tip("Run the file", keys(DeskAction::WorldRun).as_deref())
            .unless(blocked.is_some(), blocked);
        let mut row = vec![self.act("Run", ActionStyle { disabled: blocked.is_some(), ..primary }, run)];
        if let Some(path) = &w.editor_path {
            row.push(self.kit.label(&language_of(path), true));
            if !phone && !crowded {
                let opens = ActionStyle { opens: true, ..ActionStyle::default() };
                let name = self.kit.action(path, opens);
                let press = Press::new(EDITED_FILES).caption("Files");
                row.push(name.outside(vec![Modifier::WidthIn(0, self.px(260.0)), Modifier::Press(press)]));
            }
        }
        row.push(Node::space().weighted(1.0, true));
        if w.is_typing() {
            let ai = crate::pages::duel::ai_name(self.app);
            let words = if phone { "Typing".to_string() } else { format!("{ai} is typing") };
            let skip = Press::new(SKIP).tip("Finish the typing at once", keys(DeskAction::WorldSkip).as_deref());
            let mut state = if crowded { Vec::new() } else { vec![quiet(&words, 4.0)] };
            state.push(self.act("Skip", ActionStyle::default(), skip));
            if !phone {
                let tip = "The editor is yours: Ai's typing ends, and it may not overwrite your change";
                let take = Press::new(TAKE_OVER).tip(tip, None);
                state.push(self.act("Take over", ActionStyle::default(), take));
            }
            row.push(Node::row(0, Bias::CENTER, state));
        } else if w.edited {
            let mut state = vec![quiet(if w.refused { "Not saved" } else { "Edited" }, 4.0)];
            if w.refused {
                let lets =
                    Press::new(LETS_GO).tip("What you typed is discarded, and the file is read again as it is", None);
                state.push(self.act(LET_GO, ActionStyle::default(), lets));
            }
            state.push(self.act("Save", primary, Press::new(SAVE)));
            row.push(Node::row(0, Bias::CENTER, state));
        } else if w.editor_path.is_some() {
            row.push(quiet(if w.read_only().is_some() { "Read only" } else { "Saved" }, 8.0));
        }
        let pad = self.px(4.0);
        Node::row(self.px(4.0), Bias::CENTER, row).outside(vec![
            Modifier::Width(width),
            Modifier::Height(tall),
            Modifier::Padding(pad, 0, pad, 0),
        ])
    }

    /// Which of the editor's `lines` lines are laid out in a view `height` pixels tall.
    fn lines_shown(&self, lines: usize, height: i32) -> LinesShown {
        if lines <= AT_ONCE {
            return LinesShown { first: 0, end: lines, over: 0, under: 0, all: true };
        }
        let tall = LINE * self.kit.sp(Role::Text);
        let px = |lines: usize| (lines as f32 * tall).round() as i32;
        let whole = px(lines) + 2 * self.px(10.0);
        let from = self.app.scrolled(SCROLL).min(whole - height).max(0);
        // A view more over it and under it.
        let line = |at: i32| (at.max(0) as f32 / tall) as usize;
        let first = line(from - height).min(lines - 1);
        let end = (line(from + 2 * height) + 2).min(lines);
        LinesShown { first, end, over: px(first), under: px(lines) - px(end), all: false }
    }

    /// How wide a long text is, in pixels: its longest lines measured, and kept for as long as it is the same text.
    fn widest(&self, text: &str) -> i32 {
        let mut hash = DefaultHasher::new();
        (text, self.kit.sp(Role::Text).to_bits()).hash(&mut hash);
        let of = hash.finish();
        let (was, wide) = self.page.code_wide.get();
        if was == of {
            return wide;
        }
        let mut lines: Vec<&str> = text.split('\n').collect();
        let many = LONGEST.min(lines.len());
        lines.select_nth_unstable_by_key(many - 1, |line| Reverse(line.len()));
        let wide = lines[..many].iter().map(|line| self.kit.width_of(line, Role::Text)).max().unwrap_or(0);
        self.page.code_wide.set((of, wide));
        wide
    }

    /// `CodeField`: the text, its numbers beside it.
    fn code(&self, (width, height): (i32, i32)) -> Node {
        let kit = self.kit;
        let text = &self.worlds.editor_text;
        let lines = text.matches('\n').count() + 1;
        let shown = self.lines_shown(lines, height);
        let numbers = (shown.first + 1..=shown.end).map(|n| n.to_string()).collect::<Vec<_>>().join("\n");
        let gutter = self.px((lines.to_string().len() * 8 + 26) as f32);
        let numbers = kit
            .nu_text(&numbers, Role::Text, kit.colors.quiet, None, TextAlign::Right)
            .outside(vec![Modifier::Width(gutter), Modifier::Padding(0, shown.over, self.px(14.0), shown.under)]);
        if self.worlds.is_typing() {
            let last = text.rsplit_once('\n').map_or(text.as_str(), |(_, last)| last);
            self.page.caret.set(kit.width_of(last, Role::Text));
        }
        let caret = self.page.writing.as_ref().filter(|w| w.name == CODE).map(|w| w.field.caret());
        let mut press = Press::field(CODE);
        if self.worlds.is_typing() {
            press = press.unless(true, Some("Ai is still typing"));
        } else if let Some(why) = self.worlds.read_only() {
            press = press.unless(true, Some(why.as_str()));
        }
        let part = shown.part(text);
        let least = if shown.all { 0 } else { self.widest(text) + self.px(16.0) };
        let first = part.start;
        let words = kit.typed_part(&text[part], first, caret).outside(vec![
            Modifier::WidthIn((width - gutter - self.px(8.0)).max(least), neue_kit::layout::INFINITY),
            Modifier::HeightIn(self.px(LINE), neue_kit::layout::INFINITY),
            Modifier::Is(Box::new(Is::a(What::Field).called("The code"))),
            Modifier::Named(CODE.into()),
            Modifier::Press(press),
            Modifier::Padding(0, shown.over, self.px(16.0), shown.under),
            Modifier::Editable(text.clone()),
            Modifier::Silent,
        ]);
        let across = Node::stack((Bias::START, Bias::START), vec![words])
            .outside(vec![
                Modifier::Width((width - gutter).max(0)),
                Modifier::HorizontalScrolled(self.app.scrolled(ACROSS)),
            ])
            .named(ACROSS);
        let edge = self.px(10.0);
        Node::row(0, Bias::START, vec![numbers, across])
            .outside(vec![
                Modifier::Width(width),
                Modifier::Height(height),
                Modifier::VerticalScrolled(0, self.app.scrolled(SCROLL)),
                Modifier::Padding(0, edge, 0, edge),
            ])
            .named(SCROLL)
    }

    /// `LargeFile`: its lines as they scroll into view, read only, and the way to it as a page.
    fn large(&self, (width, height): (i32, i32)) -> Node {
        let kit = self.kit;
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        let (across, down) = (self.px(12.0), self.px(8.0));
        let head = vec![
            kit.words_line("Over a megabyte: read-only here.", true, TextAlign::Left),
            self.act("Open as page", goes, Press::new(AS_PAGE)),
        ];
        let head = kit
            .across(self.px(8.0), head)
            .outside(vec![Modifier::Width(width), Modifier::Padding(across, down, across, down)]);
        let used = measure(&head, Constraints::up_to(width, INFINITY)).bounds.height;
        let room = (height - used).max(0);
        let lines = kotlin::lines(&self.worlds.editor_text);
        // Only what is in sight is laid out: the rest is the room it takes.
        let tall = self.px(LINE).max(1);
        let count = i32::try_from(lines.len()).unwrap_or(i32::MAX);
        let whole = count.saturating_mul(tall);
        let from = self.app.scrolled(LARGE).clamp(0, (whole - room).max(0)) / tall;
        let shown = room / tall + 2;
        let first = usize::try_from(from).unwrap_or(0);
        let rows = lines.iter().enumerate().skip(first).take(usize::try_from(shown).unwrap_or(0)).map(|(i, line)| {
            let number = kit
                .nu_text(&(i + 1).to_string(), Role::Text, kit.colors.quiet, Some(1), TextAlign::Right)
                .outside(vec![Modifier::Width(self.px(64.0)), Modifier::Padding(0, 0, self.px(14.0), 0)]);
            let line = kit.nu_text(line, Role::Text, kit.colors.ink, Some(1), TextAlign::Left);
            Node::row(0, Bias::START, vec![number, line]).outside(vec![Modifier::Width(width), Modifier::Height(tall)])
        });
        let rows = Node::column(0, Bias::START, rows.collect());
        let list = Node::place(vec![(0, from * tall)], vec![rows])
            .outside(vec![
                Modifier::Width(width),
                Modifier::Height(room),
                Modifier::VerticalScrolled(0, self.app.scrolled(LARGE)),
                Modifier::Height(whole),
            ])
            .named(LARGE);
        Node::column(0, Bias::START, vec![head, list])
    }
}
