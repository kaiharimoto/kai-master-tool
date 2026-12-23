//! The builder's panes as they are put away and brought back (`BuilderPage.kt`'s `PaneLayer`, `DeckColumn.kt`'s `showPool`
//! and `showColumn`), and what is pressed on the deck's row and in the pool's head: a pane the width hid comes out over
//! the deck as a layer, on paper at its own edge, and the deck is not fitted again under it.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::grounds::Ground;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Placed};
use neue_kit::press::Press;

use crate::builder::{Arrangement, BuilderState, DOCK, DockPane};
use crate::panel;
use crate::phone::{self, PhoneCardSize, PoolStop};
use crate::shell::{App, Drawn, Menu, Row, keys};

/// What the deck's row and the panes' own words are called.
pub const SHOW_POOL: &str = "row:show-cards";
/// The word at the row's end that brings the side column back.
pub const SHOW_COLUMN: &str = "row:show-column";
/// The groups, out or in.
pub const GROUPS: &str = "row:groups";
/// The foil on every face.
pub const FOIL: &str = "row:foil";
/// The Extra Deck on show.
pub const EXTRA: &str = "row:extra";
/// The Side Deck on show.
pub const SIDE: &str = "row:side";
/// How the groups stand, chosen from a menu on a tight row.
pub const ARRANGE: &str = "row:arrange";
/// One of the three ways the groups stand: this, and its place among them.
pub const ARRANGED: &str = "row:arranged:";
/// The pool's search reads the cards' text too.
pub const POOL_TEXT: &str = "pool:text";
/// The pool adds to the Side Deck.
pub const POOL_SIDE: &str = "pool:to-side";
/// The pool hidden.
pub const POOL_HIDE: &str = "pool:hide";
/// The side column hidden.
pub const COLUMN_HIDE: &str = "column:hide";
/// A phone's View: its cards' size, and what else its row has no room for.
pub const VIEW: &str = "row:view";
/// A part of a phone's pool: this, and `cards`, `groups` or `details`.
pub const DOCK_PANE: &str = "dock-pane:";
/// The box of the pane that is out over the deck, its paper with it.
pub const LAYER: &str = "layer:";

impl BuilderState {
    /// Whether a pane is out over the deck.
    pub fn layered(&self) -> bool {
        self.pool_out || self.column_out
    }

    /// Both panes that may be out over the deck put away. Whether one was.
    pub fn tuck_away(&mut self) -> bool {
        let was = self.layered();
        if self.pool_out {
            self.let_go_of_search();
        }
        (self.pool_out, self.column_out) = (false, false);
        was
    }

    /// Whether the width made the pool, and the side column, a layer, as the page was last drawn (`builderPanes`).
    fn made_layers(&self) -> (bool, bool) {
        self.frame().map_or((false, false), |frame| (frame.budget.pool_layer, frame.budget.column_layer))
    }

    /// A layer goes when the width brings its pane back beside the deck. Whether one went.
    pub(crate) fn follow_width(&mut self) -> bool {
        let (pool, column) = self.made_layers();
        let before = (self.pool_out, self.column_out);
        self.pool_out &= pool;
        self.column_out &= column;
        before != (self.pool_out, self.column_out)
    }

    fn turn_pool_out(&mut self) {
        self.pool_out = !self.pool_out;
        if self.pool_out {
            // The search asked for while the pool was away has the keys as it comes.
            self.search_focused |= std::mem::take(&mut self.search_asked);
        } else {
            self.let_go_of_search();
        }
    }

    /// The pool back (`showPool`): out over the deck where the width made it a layer, else beside the deck again.
    pub fn show_pool(&mut self) {
        if self.made_layers().0 && self.prefs.pool_visible {
            self.turn_pool_out();
        } else {
            self.prefs.pool_visible = true;
        }
    }

    /// The side column back, as [`BuilderState::show_pool`] brings the pool (`showColumn`).
    pub fn show_column(&mut self) {
        if self.made_layers().1 && self.prefs.inspector_visible {
            self.column_out = !self.column_out;
        } else {
            self.prefs.inspector_visible = true;
        }
    }

    /// The pool's key (`TOGGLE_POOL`): its layer out and away, else the pool hidden and shown.
    pub fn toggle_pool(&mut self) {
        if self.made_layers().0 && self.prefs.pool_visible {
            self.turn_pool_out();
        } else if self.prefs.pool_visible {
            self.hide_pool();
        } else {
            self.prefs.pool_visible = true;
        }
    }

    /// The side column's key (`TOGGLE_INSPECTOR`).
    pub fn toggle_column(&mut self) {
        if self.made_layers().1 && self.prefs.inspector_visible {
            self.column_out = !self.column_out;
        } else {
            self.prefs.inspector_visible = !self.prefs.inspector_visible;
        }
    }

    /// The pool hidden by its own word: its layer stays out as long as Kotlin's does, until the width or the person puts it
    /// away, and the search in it lets the keys go.
    pub fn hide_pool(&mut self) {
        self.let_go_of_search();
        self.prefs.pool_visible = false;
    }

    /// The side column hidden by its own word (`hideColumn`).
    pub fn hide_column(&mut self) {
        self.column_out = false;
        self.prefs.inspector_visible = false;
    }

    /// The search asked for (`focusSearch`): the pool shown, and the keys in its field. Where the pool is a layer that is
    /// away there is no field yet: it takes them as it comes out.
    pub fn focus_search(&mut self) {
        self.prefs.pool_visible = true;
        if self.made_layers().0 && !self.pool_out {
            self.search_asked = true;
        } else {
            self.search_focused = true;
        }
    }

    /// The groups put away, or out (`setGroups`).
    pub fn set_groups(&mut self, out: bool) {
        if self.groups_on != out {
            self.groups_on = out;
            self.follow_groups(out);
            self.palettes_open = false;
        }
    }

    /// A phone's pool turned to the groups as they come out, and back to its cards as they go.
    fn follow_groups(&mut self, out: bool) {
        if out {
            self.dock_pane = DockPane::Groups;
        } else if self.dock_pane == DockPane::Groups {
            self.dock_pane = DockPane::Cards;
        }
    }

    /// The groups standing `how`, and out if they were not (`arrange`).
    pub fn arrange(&mut self, how: Arrangement) {
        self.prefs.arrangement = how;
        if !self.groups_on {
            self.set_groups(true);
        }
    }
}

/// A pane out over the page (`PaneLayer`), `width` × `height` pixels with `margin` of paper either side, its corner `left` along,
/// over what takes every press from the page under it.
pub(crate) fn layer(kit: &Kit, pane: Node, (left, width, height): (i32, i32, i32), margin: i32) -> [Node; 2] {
    let away = Node::space().with(Modifier::FillMaxSize).pressing(Press::to_hands());
    let paper = Node::stack(
        (neue_kit::layout::Bias::START, neue_kit::layout::Bias::START),
        vec![pane.outside(vec![Modifier::FillMaxSize])],
    )
    .outside(vec![
        Modifier::Named(LAYER.into()),
        Modifier::Width(width + 2 * margin),
        Modifier::Height(height),
        Modifier::Ground(Ground::Paper(kit.colors.paper)),
        Modifier::Padding(margin, 0, margin, 0),
    ]);
    [away, Node::place(vec![(left, 0)], vec![paper]).with(Modifier::FillMaxSize)]
}

/// Whether `at` is past the pane that is out over the deck, where a press puts it away; none while none is out.
pub(crate) fn past_layer(page: &Placed, (x, y): (f32, f32)) -> Option<bool> {
    let (_, r) = page.targets(LAYER).pop()?;
    Some(!(x >= r[0] && y >= r[1] && x < r[2] && y < r[3]))
}

/// A word that stays on, called `name`, and what a pointer hears of it (`Tip` round a bar's `Toggle`).
pub(crate) fn switch(kit: &Kit, on: bool, words: &str, name: &str, tip: &str, does: Option<DeskAction>) -> Node {
    let press = Press::new(name).caption(if on { "Turn off" } else { "Turn on" });
    kit.toggle(on, words, true).pressing(press.tip(tip, does.and_then(keys).as_deref()))
}

/// What was pressed on the deck's row or in a pane, by its name; whether it was one of theirs.
pub(crate) fn chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> bool {
    let state = &mut app.builder;
    match name {
        SHOW_POOL => state.show_pool(),
        SHOW_COLUMN => state.show_column(),
        GROUPS => state.set_groups(!state.groups_on),
        FOIL => state.prefs.foil = !state.prefs.foil,
        EXTRA => state.prefs.extra_visible = !state.prefs.extra_visible,
        SIDE => state.prefs.side_visible = !state.prefs.side_visible,
        POOL_TEXT => state.prefs.search_effects = !state.prefs.search_effects,
        POOL_SIDE => state.prefs.pool_to_side = !state.prefs.pool_to_side,
        POOL_HIDE => state.hide_pool(),
        COLUMN_HIDE => state.hide_column(),
        ARRANGE => {
            let now = state.prefs.arrangement;
            let row = |how: Arrangement| {
                Row::new(how.words(), how.words(), move |app: &mut App| app.builder.arrange(how)).chosen(how == now)
            };
            let rows = Arrangement::ALL.into_iter().map(row).collect();
            app.menu = Some(Menu::new("arrange", drawn.below(ARRANGE), rows));
        }
        panel::PALETTES => state.palettes_open = !state.palettes_open,
        VIEW => app.menu = Some(view_menu(app, drawn.below(VIEW))),
        name if name.starts_with(DOCK) => {
            state.dock_to(phone::stop_of(&name[DOCK.len()..]));
        }
        name if name.starts_with(DOCK_PANE) => {
            // At Deck the dock is its one row: a tab pressed there brings up what it names.
            if state.prefs.dock == PoolStop::Peek {
                state.dock_to(PoolStop::Half);
            }
            state.dock_pane = match &name[DOCK_PANE.len()..] {
                "groups" => DockPane::Groups,
                "details" => DockPane::Details,
                _ => DockPane::Cards,
            };
        }
        name if name.starts_with(panel::PALETTE) => {
            state.prefs.group_palette = name[panel::PALETTE.len()..].to_string();
        }
        name => {
            let at = name.strip_prefix(ARRANGED).and_then(|at| at.parse::<usize>().ok());
            let Some(how) = at.and_then(|at| Arrangement::ALL.get(at)) else { return false };
            state.arrange(*how);
        }
    }
    true
}

/// A phone's View (`PhoneViewMenu`): the cards' four sizes, the Extra and Side Decks on show, and the foil.
fn view_menu(app: &App, at: (f32, f32)) -> Menu {
    let prefs = &app.builder.prefs;
    let mut rows: Vec<Row> = PhoneCardSize::ENTRIES
        .into_iter()
        .map(|size| {
            let words = match size {
                PhoneCardSize::Overview => size.label().to_string(),
                _ => format!("{} cards", size.label()),
            };
            Row::new(size.name(), words, move |app: &mut App| app.builder.prefs.cards = size)
                .chosen(size == prefs.cards)
        })
        .collect();
    let mut on = |key: &str, words: &str, chosen: bool, flip: fn(&mut App)| {
        rows.push(Row::new(key, words, flip).chosen(chosen).apart(key == "extra"));
    };
    on("extra", "Extra deck", prefs.extra_visible, |app| {
        app.builder.prefs.extra_visible = !app.builder.prefs.extra_visible;
    });
    on("side", "Side deck", prefs.side_visible, |app| app.builder.prefs.side_visible = !app.builder.prefs.side_visible);
    on("foil", "Foil", prefs.foil, |app| app.builder.prefs.foil = !app.builder.prefs.foil);
    Menu::new("view", at, rows)
}
