//! The builder's panes as they are put away and brought back (`BuilderPage.kt`'s `PaneLayer`, `DeckColumn.kt`'s `showPool`
//! and `showColumn`), and what is pressed on the deck's row and in the pool's head: a pane the width hid comes out over
//! the deck as a layer, on paper at its own edge, and the deck is not fitted again under it.

use neue_core::layout::pane_budget::Holds;
use neue_kit::grounds::Ground;
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Placed};
use neue_kit::press::Press;

use crate::builder::{
    ARRANGE, Arrangement, BuilderState, DOCK, DockPane, EXTRA, FOIL, GROUPS, HIDE, SHOW_COLUMN, SHOW_POOL, SIDE, TEXT,
    TO_SIDE,
};
use crate::phone::{self, PhoneCardSize};
use crate::shell::{App, Drawn, Menu, Row};
use crate::{inspector, panel};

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

    /// A layer goes when the width brings its pane back beside the deck, and comes as Ai is opened in it. Whether one did.
    pub(crate) fn follow_width(&mut self) -> bool {
        let (pool, column) = self.made_layers();
        // One that the width put beside the deck was drawn there already: nothing of the page changes with it.
        self.pool_out &= pool;
        self.column_out &= column;
        let before = self.column_out;
        // Ai asked for on a narrow window comes out over the deck with the same press.
        let ai = (self.prefs.ai_open, column);
        self.column_out |= std::mem::replace(&mut self.ai_layer, ai) != ai && ai == (true, true);
        before != self.column_out
    }

    fn turn_pool_out(&mut self) {
        self.pool_out = !self.pool_out;
        if !self.pool_out {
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

    /// Whether the side column is a layer that may come out: with the card's column hidden, only as Ai stands in it.
    fn layers_column(&self) -> bool {
        let ai = self.frame().is_some_and(|frame| frame.budget.holds == Holds::Ai);
        self.made_layers().1 && (self.prefs.inspector_visible || ai)
    }

    /// The side column back, as [`BuilderState::show_pool`] brings the pool (`showColumn`).
    pub fn show_column(&mut self) {
        if self.layers_column() {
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
        if self.layers_column() {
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

    /// Whether the pool is out of sight: hidden, or made a layer by the width and not out (`poolAway`, but for the page).
    pub fn pool_away(&self) -> bool {
        !self.form.phone() && (!self.prefs.pool_visible || (self.made_layers().0 && !self.pool_out))
    }

    /// The pool in sight, for what is asked of it (`bringPool`): shown, and out over the deck where the width makes it a
    /// layer. Where it stands beside the deck [`BuilderState::follow_width`] takes the second back.
    pub fn bring_pool(&mut self) {
        self.prefs.pool_visible = true;
        self.pool_out = !self.form.phone();
    }

    /// The search asked for (`focusSearch`): the pool in sight, and the keys in its field.
    pub fn focus_search(&mut self) {
        self.bring_pool();
        self.search_focused = true;
        self.search_asked += 1;
    }

    /// The same by its key: what stands in it is chosen, so that what is typed begins anew, and an arrow keeps it (LATER 87). Kotlin's caret is
    /// after it.
    pub fn search_anew(&mut self) {
        self.focus_search();
        self.search().mark();
    }

    /// What is chosen in the search let go of, the caret where it is: an arrow among the results keeps the words they were found by.
    pub(crate) fn keep_search(&mut self) {
        if self.search_focused {
            let at = self.search().caret().at;
            self.search().put(at, false);
        }
    }

    /// The groups put away, or out (`setGroups`).
    pub fn set_groups(&mut self, out: bool) {
        if self.groups_on != out {
            self.groups_on = out;
            self.forget_draft();
            self.follow_groups(out);
            self.palettes_open = false;
        }
    }

    /// A phone's pool turned to the groups as they come out, and back to its cards as they go.
    pub(crate) fn follow_groups(&mut self, out: bool) {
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
        TEXT => state.prefs.search_effects = !state.prefs.search_effects,
        TO_SIDE => state.prefs.pool_to_side = !state.prefs.pool_to_side,
        HIDE => state.hide_pool(),
        inspector::HIDE => state.hide_column(),
        ARRANGE => {
            let now = state.prefs.arrangement;
            let row = |how: Arrangement| {
                Row::new(how.key(), how.words(), move |app: &mut App| app.builder.arrange(how)).chosen(how == now)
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
            let chosen = Arrangement::ALL.into_iter().find(|how| {
                name.strip_prefix(ARRANGE).and_then(|rest| rest.strip_prefix(':')).is_some_and(|key| key == how.key())
            });
            let Some(how) = chosen else { return false };
            state.arrange(how);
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
