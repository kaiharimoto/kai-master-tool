//! The window's menu (`MenuSpec`, `MenuLayer`, `Menu`; NEUE-UI §6.9): one at a time, at a point in the window, over
//! everything but the notes. A press on a row closes it and does what the row says; a press anywhere else closes it and is
//! spent. Every page's menus are these, a value's own choices (`Choice.menu`) among them.

use std::rc::Rc;

use neue_core::input::desk_shortcuts;
use neue_kit::kit::{Kit, MENU_MIN, MenuEntry};
use neue_kit::layout::{Constraints, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};

use super::app::App;

/// What choosing something does to the app.
pub type Deed = Rc<dyn Fn(&mut App)>;

/// What every row's name starts with: `menu:<menu>:<row>`.
pub const MENU: &str = "menu:";
/// What the scrolling box a menu taller than the window is in starts with.
pub(super) const SCROLL: &str = "scroll:menu:";
/// The widest a menu is (`widthIn(max = 320.dp)`).
const MENU_MOST: f32 = 320.0;

/// A row of a menu (`MenuEntry`): its words, what else does it, and what choosing it does.
#[derive(Clone)]
pub struct Row {
    /// What the row is known by within its menu, for a test and Android's log; no spaces.
    pub key: String,
    /// How it is drawn.
    pub entry: MenuEntry,
    /// Why it cannot be chosen now, when it cannot.
    pub reason: Option<String>,
    /// What choosing it does; none for a group's name.
    pub does: Option<Deed>,
}

impl Row {
    /// A row called `key` that says `label` and does `does`.
    pub fn new(key: impl Into<String>, label: impl Into<String>, does: impl Fn(&mut App) + 'static) -> Self {
        let entry = MenuEntry { label: label.into(), ..MenuEntry::default() };
        Row { key: key.into(), entry, reason: None, does: Some(Rc::new(does)) }
    }

    /// A group's name over its rows.
    pub fn head(label: impl Into<String>) -> Self {
        Row {
            key: String::new(),
            entry: MenuEntry { label: label.into(), ..MenuEntry::default() },
            reason: None,
            does: None,
        }
    }

    /// With what else does it, or what it is now, in quiet on the right.
    #[must_use]
    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.entry.hint = Some(words.into());
        self
    }

    /// Half a line of room before it (`separatorBefore`), when `apart`.
    #[must_use]
    pub fn apart(mut self, apart: bool) -> Self {
        self.entry.separator_before = apart;
        self
    }

    /// The one in force, in medium, when `chosen`.
    #[must_use]
    pub fn chosen(mut self, chosen: bool) -> Self {
        self.entry.chosen = chosen;
        self
    }

    /// Not to be chosen while `off`, for `reason`.
    #[must_use]
    pub fn unless(mut self, off: bool, reason: &str) -> Self {
        self.entry.disabled = off;
        self.reason = (off && !reason.is_empty()).then(|| reason.to_string());
        self
    }
}

/// A menu open at a point of the window, in pixels.
#[derive(Clone)]
pub struct Menu {
    /// What the menu is known by, for a test and Android's log; no spaces.
    pub name: String,
    /// Where its top left corner stands, if the window has the room.
    pub at: (f32, f32),
    /// Its rows.
    pub rows: Vec<Row>,
    /// What the names of the things begin with that hear a press on them though it closes the menu; most menus spend it.
    pub beneath: Option<&'static str>,
}

impl Menu {
    /// A menu called `name` at `at`.
    pub fn new(name: impl Into<String>, at: (f32, f32), rows: Vec<Row>) -> Self {
        Menu { name: name.into(), at, rows, beneath: None }
    }

    /// What its scrolling box is called: its own, so where one menu was left says nothing of another.
    pub(super) fn scroll(&self) -> String {
        format!("{SCROLL}{}", self.name)
    }

    /// The row a press called `name` is on.
    pub(super) fn row(&self, name: &str) -> Option<&Row> {
        let key = name.strip_prefix(MENU)?.strip_prefix(self.name.as_str())?.strip_prefix(':')?;
        self.rows.iter().find(|row| row.does.is_some() && row.key == key)
    }

    /// The menu over a window `width` × `height` pixels, on a layer that takes every other press (`AnchoredBox`).
    pub(super) fn draw(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Node {
        let scroll = self.scroll();
        let rows: Vec<Node> = self.rows.iter().enumerate().map(|(i, row)| self.line(kit, i, row)).collect();
        let gaps: Vec<bool> =
            self.rows.iter().enumerate().map(|(i, row)| i > 0 && row.entry.separator_before).collect();
        let menu = kit
            .menu_of(rows, &gaps, vec![Modifier::WidthIn(kit.px(MENU_MIN), kit.px(MENU_MOST))])
            .outside(vec![Modifier::Press(Press::hold())])
            .outside(vec![
                // No taller than the window, or there is nothing of it to scroll: what places it lets it be any height.
                Modifier::HeightIn(0, height),
                Modifier::VerticalScrolled(kit.px(30.0), app.scrolled(&scroll)),
            ])
            .named(&scroll)
            .is(Is::a(What::Menu).called("Menu"));
        // Kept inside the window: across always, and down only when it would run past the foot (`AnchoredBox`).
        let size = measure(&menu, Constraints::up_to(width, height)).bounds;
        let (across, down) = (self.at.0 as i32, self.at.1 as i32);
        let x = across.clamp(0, (width - size.width).max(0));
        let y = if self.at.1 + size.height as f32 > height as f32 { (height - size.height).max(0) } else { down };
        Node::place(vec![(x, y)], vec![menu])
            .with(Modifier::FillMaxSize)
            .outside(vec![Modifier::Press(Press::new(super::VEIL))])
    }

    fn line(&self, kit: &Kit, i: usize, row: &Row) -> Node {
        if row.does.is_none() {
            let top = if i > 0 { 8.0 } else { 0.0 };
            let pad = kit.px(8.0);
            return kit.label(&row.entry.label, true).with(Modifier::Padding(pad, kit.px(top), pad, 0));
        }
        let press =
            Press::new(format!("{MENU}{}:{}", self.name, row.key)).unless(row.entry.disabled, row.reason.as_deref());
        entry(kit, &row.entry).outside(vec![Modifier::Press(press)])
    }
}

/// A menu's row; its key is said only where there are keys (B1277).
pub(crate) fn entry(kit: &Kit, entry: &MenuEntry) -> Node {
    let mac = cfg!(target_os = "macos");
    let key = |hint: &str| desk_shortcuts::ALL.iter().any(|one| desk_shortcuts::kbd(&one.chord, mac) == hint);
    if !kit.has_keys() && entry.hint.as_deref().is_some_and(key) {
        return kit.menu_row(&MenuEntry { hint: None, ..entry.clone() });
    }
    kit.menu_row(entry)
}
