//! The command palette (`CommandPalette`, NEUE-UI §6.9): a field on the veil, and every command and card under it in one
//! list, grouped, the keys' row marked by the small triangle. What is in it is [`super::commands`]'.

use neue_core::input::desk_shortcuts::{self, DeskAction};
use neue_core::layout::follow_scroll::FollowScroll;
use neue_kit::grounds::Ground;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use skia_safe::textlayout::TextAlign;

use super::VEIL;
use super::app::App;
use super::field::Field;
use super::menu::Deed;
use crate::cursor;

/// The scrolling box the list is in.
pub(super) const LIST: &str = "scroll:palette";
/// What a row's name starts with.
pub(super) const ROW: &str = "shell:command:";
/// How tall the list may be, in dp.
const TALL: f32 = 480.0;
/// A line of it, and one to a finger.
const LINE: f32 = 24.0;
const TOUCH_LINE: f32 = 48.0;

/// Of a row that changes a setting: what the person decided of one is judged where it is set, and kept as Claude's there.
pub const SETS: &str =
    "It changes a setting: set that by its path with desk_set_prefs, or with Ai's own tool for what is played.";
/// Of a row that opens the system's own window for a file: nobody may be sitting there to answer it.
pub const ASKS_WHERE: &str = "It opens the system's own window for a file, which stands there until somebody answers it: Ai's tools read a deck without.";

/// One row of the palette (`Command`): its group, its words, what else does it, and what it does.
#[derive(Clone)]
pub struct Command {
    /// Its group, said once over its rows.
    pub group: String,
    /// Its words.
    pub label: String,
    /// What else does it, usually its keys.
    pub hint: Option<String>,
    /// What else it answers to (`banlist` finds Legality).
    pub words: Vec<&'static str>,
    /// The desk's own action, where it is one.
    pub action: Option<DeskAction>,
    /// Why Claude at the desk does not run it by its words, and what it does instead: [`SETS`] or [`ASKS_WHERE`].
    pub kais: Option<&'static str>,
    /// What it does.
    pub does: Deed,
    /// What Shift and Enter do, where that is something else.
    pub alt: Option<Deed>,
}

impl Command {
    /// It to a screen reader: its words, and the group they stand in.
    pub(super) fn called(&self) -> String {
        format!("{}, {}", self.label, self.group)
    }

    /// A command that does `does`.
    pub fn new(group: impl Into<String>, label: impl Into<String>, does: impl Fn(&mut App) + 'static) -> Self {
        Command {
            group: group.into(),
            label: label.into(),
            hint: None,
            words: Vec::new(),
            action: None,
            kais: None,
            does: std::rc::Rc::new(does),
            alt: None,
        }
    }

    /// One of the desk's own actions, its keys beside it.
    pub fn action(group: impl Into<String>, label: impl Into<String>, action: DeskAction) -> Self {
        Command {
            hint: keys(action),
            action: Some(action),
            ..Command::new(group, label, move |app: &mut App| app.run(action))
        }
    }

    /// Not for Claude at the desk to run by its words, for `why`. A row that changes a setting or opens a file's window has to say so.
    #[must_use]
    pub fn kais(mut self, why: &'static str) -> Self {
        self.kais = Some(why);
        self
    }

    /// Which also answers to `words`.
    #[must_use]
    pub fn also(mut self, words: &[&'static str]) -> Self {
        self.words = words.to_vec();
        self
    }

    /// Whether `query`, trimmed and in small letters, finds it.
    pub(super) fn answers(&self, query: &str) -> bool {
        query.is_empty()
            || self.label.to_lowercase().contains(query)
            || self.group.to_lowercase().starts_with(query)
            || self.words.iter().any(|word| word.to_lowercase().contains(query))
    }
}

/// The keys that do `action`, as this system writes them; none when none do.
pub fn keys(action: DeskAction) -> Option<String> {
    desk_shortcuts::chord_for(action).map(|chord| desk_shortcuts::kbd(&chord, cfg!(target_os = "macos")))
}

/// The palette open: what is typed, what it found and the row the keys are on.
pub struct Palette {
    pub(super) field: Field,
    pub(super) rows: Vec<Command>,
    /// The highlighted row.
    pub(super) at: usize,
    /// Whether the list still follows the keys' row.
    pub(super) follow: FollowScroll,
}

impl Palette {
    /// Open with nothing typed, on `rows`.
    pub(super) fn new(rows: Vec<Command>) -> Self {
        Palette { field: Field::default(), rows, at: 0, follow: FollowScroll::new() }
    }

    /// The keys' row moved by `by`, round the ends. Where the list is then scrolled to, in dp down it, if the keys still
    /// move it.
    pub(super) fn step(&mut self, by: isize, touch: bool) -> Option<f32> {
        let count = self.rows.len();
        if count == 0 {
            return None;
        }
        self.at = (self.at as isize + by).rem_euclid(count as isize) as usize;
        self.follow.follows(true).then(|| self.down_to(self.at.saturating_sub(3), touch))
    }

    /// How far down the list row `at` starts, in dp.
    fn down_to(&self, at: usize, touch: bool) -> f32 {
        let line = if touch { TOUCH_LINE } else { LINE };
        (0..at).map(|i| line + if i > 0 && self.starts(i) { LINE } else { 0.0 }).sum()
    }

    /// Whether row `i` is its group's first.
    fn starts(&self, i: usize) -> bool {
        i == 0 || self.rows[i - 1].group != self.rows[i].group
    }

    /// The palette over a window `width` × `height` pixels.
    pub(super) fn draw(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        let line = kit.px(if kit.touch { TOUCH_LINE } else { LINE });
        let wide = kit.px((width as f32 / kit.density * 0.9).min(640.0));
        let field = self
            .field
            .draw(kit, "Type a command or a card name")
            .weighted(1.0, true)
            .outside(vec![Modifier::Press(Press::field("shell:palette").caption(""))]);
        let head = Node::row(kit.px(16.0), Bias::CENTER, vec![field, kit.keys("Esc")])
            .with(Modifier::FillMaxWidth)
            .with(Modifier::HeightIn(line, INFINITY));
        let list = if self.rows.is_empty() {
            kit.words("No matches.", false, true)
        } else {
            self.list(kit, line).outside(vec![
                Modifier::Named(LIST.into()),
                Modifier::HeightIn(0, kit.px(TALL)),
                Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(LIST)),
            ])
        };
        let column = Node::column(0, Bias::START, vec![head, Node::space().with(Modifier::Height(kit.px(LINE))), list])
            .outside(vec![
                Modifier::Padding(0, kit.px(height as f32 / kit.density * 0.15), 0, 0),
                Modifier::Width(wide),
                Modifier::Press(Press::hold()),
            ])
            .is(Is::a(What::Dialog).called("Commands"));
        Node::stack((Bias::CENTER, Bias::START), vec![column])
            .with(Modifier::FillMaxSize)
            .outside(vec![Modifier::Ground(Ground::Veil(kit.colors.veil)), Modifier::Press(Press::new(VEIL))])
    }

    fn list(&self, kit: &Kit, line: i32) -> Node {
        // The groups' column is as wide as the widest of them on show, and two dp, between 48 and 120.
        let widest = self.rows.iter().map(|row| kit.width_of(&row.group, Role::Label)).max().unwrap_or(0);
        let group = (widest + kit.px(2.0)).clamp(kit.px(48.0), kit.px(120.0));
        let mut out = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            let first = self.starts(i);
            if first && i > 0 {
                out.push(Node::space().with(Modifier::Height(kit.px(LINE))));
            }
            let named = if first { vec![kit.label(&row.group, false)] } else { Vec::new() };
            let words = kit.words_line(&row.label, false, TextAlign::Left).weighted(1.0, true);
            let mut cells = vec![
                Node::stack((Bias::START, Bias::START), named).with(Modifier::Width(group)),
                cursor::focus_mark(kit, i == self.at),
                words,
            ];
            cells.extend(row.hint.as_ref().map(|hint| kit.label(hint, true)));
            let is = Is::a(What::Item).called(row.called()).place(i, self.rows.len()).on(i == self.at);
            let caption = if row.alt.is_some() { "Add" } else { "Run" };
            out.push(Node::row(kit.px(16.0), Bias::CENTER, cells).is(is).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::HeightIn(line, INFINITY),
                Modifier::Press(Press::new(format!("{ROW}{i}")).caption(caption)),
            ]));
        }
        Node::column(0, Bias::START, out)
    }
}
