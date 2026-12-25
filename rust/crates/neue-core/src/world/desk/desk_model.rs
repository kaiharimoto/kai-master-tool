//! `core/world/desk/Desk.kt`: a world's desktop, its windows from the bottom up, and everything that moves it.
//!
//! Parity lane: `world-desk`.

use crate::duel::Thrown;
use crate::{kotlinx_class, kotlinx_enum};

use super::super::world::YOU;
use super::app_ref::AppRef;
use super::browser_tabs::BrowserTabs;
use super::desk_placer;
use super::focus_policy::FocusDecision;
use super::geometry::{DeskArea, DeskPoint, DeskRect, DeskSize, Frame};
use super::snap_zones::{self, Snap};

kotlinx_enum! {
    /// `WindowMode`. Minimised is apart, so a window comes back as it went.
    pub enum WindowMode {
        /// Where it was put.
        Normal = "normal",
        /// The whole desktop.
        Maximised = "maximised",
        /// Half of it or a quarter.
        Snapped = "snapped",
    }
}

/// `Edge`: the edge or corner a resize drags, by the sides it moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Edge {
    /// The left side.
    pub left: bool,
    /// The top.
    pub top: bool,
    /// The right side.
    pub right: bool,
    /// The bottom.
    pub bottom: bool,
}

impl Edge {
    /// The edge named so in Kotlin's `Edge`: `LEFT`, `TOP_RIGHT` …
    #[must_use]
    pub fn of(name: &str) -> Self {
        let has = |side: &str| name.split('_').any(|part| part == side);
        Self { left: has("LEFT"), top: has("TOP"), right: has("RIGHT"), bottom: has("BOTTOM") }
    }
}

kotlinx_class! {
    /// `DeskWindow`: one window an app, so `app` is its id too. `frame` is always its normal place.
    #[derive(Debug, Clone, PartialEq)]
    pub struct DeskWindow {
        /// The app's key.
        "app" => pub app: String,
        /// How it stands.
        "mode" => pub mode: WindowMode = WindowMode::Normal,
        /// Where it is snapped.
        "snap" => pub snap: Option<Snap> = None,
        /// Whether it is in its taskbar cell.
        "minimised" => pub minimised: bool = false,
        /// Its normal place.
        "frame" => pub frame: Frame = Frame::default(),
        /// Who opened it.
        "by" => pub by: String = YOU.to_string(),
        /// In which of Ai's turns.
        "turn" => pub turn: i32 = 0,
        /// The person pressed in it.
        "touched" => pub touched: bool = false,
        /// The person asked it to stay.
        "kept" => pub kept: bool = false,
        /// When it was last in front.
        "used" => pub used: i64 = 0,
    }
}

impl DeskWindow {
    /// `ref`: none for an app this build does not know.
    #[must_use]
    pub fn app_ref(&self) -> Option<AppRef> {
        AppRef::parse(&self.app)
    }

    /// `rect(area)`: where it draws now, whatever its mode.
    ///
    /// # Errors
    ///
    /// A rounding left it wider or taller than `area`.
    pub fn rect(&self, area: &DeskArea) -> Result<DeskRect, Thrown> {
        match self.mode {
            WindowMode::Maximised => Ok(area.full),
            WindowMode::Snapped => Ok(snap_zones::frame(self.snap.unwrap_or(Snap::Left), &area.full)),
            WindowMode::Normal => self.normal(area),
        }
    }

    /// Its normal place on `area`.
    pub(super) fn normal(&self, area: &DeskArea) -> Result<DeskRect, Thrown> {
        area.rect(&self.frame).inside(&area.full, desk_placer::MIN)
    }
}

kotlinx_class! {
    /// `IconCell`: an icon's place on the desktop's grid.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct IconCell {
        /// The app's key.
        "app" => pub app: String,
        /// Its column.
        "col" => pub col: i32,
        /// Its row.
        "row" => pub row: i32,
    }
}

/// `TurnFacts`: what Ai did in the turn under way.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TurnFacts {
    /// It opened a page.
    pub pages: bool,
    /// The apps it made or changed, by slug, in their order.
    pub apps: Vec<String>,
    /// The last window it worked in.
    pub last: Option<String>,
}

/// `Desk`. What only lasts a turn (`working`, `ai`, `closed_this_turn`, `facts`) is never stored.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Desk {
    /// The windows, from the bottom up.
    pub windows: Vec<DeskWindow>,
    /// The one in front.
    pub front: Option<String>,
    /// The Browser's tabs.
    pub tabs: BrowserTabs,
    /// The icons' cells.
    pub icons: Vec<IconCell>,
    /// Ai's turns in this world, counted.
    pub turn: i32,
    /// How many windows have opened.
    pub cascade: i32,
    /// Ai's turn is under way.
    pub working: bool,
    /// The window Ai is working in now.
    pub ai: Option<String>,
    /// The windows the person closed during this turn, in their order.
    pub closed_this_turn: Vec<String>,
    /// What Ai did in it.
    pub facts: TurnFacts,
}

/// `Desk.MAX_WINDOWS`.
pub const MAX_WINDOWS: usize = 12;
/// `Desk.MAX_APP_WINDOWS`: at most this many of Ai's apps open at once.
pub const MAX_APP_WINDOWS: usize = 8;

impl Desk {
    /// `window(app)`.
    #[must_use]
    pub fn window(&self, app: &str) -> Option<&DeskWindow> {
        self.windows.iter().find(|w| w.app == app)
    }

    /// `isOpen(app)`.
    #[must_use]
    pub fn is_open(&self, app: &str) -> bool {
        self.window(app).is_some()
    }

    /// `visible`: the windows drawn, bottom to top.
    #[must_use]
    pub fn visible(&self) -> Vec<&DeskWindow> {
        self.windows.iter().filter(|w| !w.minimised).collect()
    }

    /// `recent`: every open window, most recently in front first.
    #[must_use]
    pub fn recent(&self) -> Vec<&DeskWindow> {
        let mut out: Vec<&DeskWindow> = self.windows.iter().collect();
        out.sort_by_key(|w| std::cmp::Reverse(w.used));
        out
    }

    /// `hidden(app)`: it is covered, minimised or closed, so the avatar stands on its taskbar cell.
    #[must_use]
    pub fn hidden(&self, app: &str) -> bool {
        let Some(w) = self.window(app) else { return true };
        w.minimised || (self.front.as_deref() != Some(app) && self.visible().last().is_none_or(|v| v.app != app))
    }
}

/// `DeskStep`: the next desk, and the windows closed to make room for one that opened.
#[derive(Debug, Clone, PartialEq)]
pub struct DeskStep {
    /// The next desk.
    pub desk: Desk,
    /// The windows closed, by their apps' keys.
    pub evicted: Vec<String>,
}

/// `DeskOp.Direction`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Maximise or restore.
    Up,
    /// Snap to the left half.
    Left,
    /// Snap to the right half.
    Right,
    /// Restore, then minimise.
    Down,
}

/// `DeskOp`: everything that moves the desk.
#[derive(Debug, Clone, PartialEq)]
pub enum DeskOp {
    /// Opens an app, or brings it forward.
    Open {
        /// The app.
        app: AppRef,
        /// The clock.
        at: i64,
        /// Who asked.
        by: String,
        /// Just under the window in front.
        behind: bool,
        /// A made app's own size.
        size: Option<DeskSize>,
    },
    /// A press anywhere in a window; `person` false is Ai's own focus.
    Focus {
        /// The window.
        app: String,
        /// The clock.
        at: i64,
        /// The person pressed.
        person: bool,
    },
    /// The desktop pressed.
    Unfocus,
    /// The title bar pressed to drag.
    DragStart {
        /// The window.
        app: String,
        /// Where.
        pointer: DeskPoint,
        /// The clock.
        at: i64,
    },
    /// The title bar dragged.
    Drag {
        /// The window.
        app: String,
        /// Across.
        dx: f64,
        /// Down.
        dy: f64,
    },
    /// Let go.
    DragEnd {
        /// The window.
        app: String,
        /// Where.
        pointer: DeskPoint,
    },
    /// An edge or a corner dragged.
    Resize {
        /// The window.
        app: String,
        /// Which.
        edge: Edge,
        /// Across.
        dx: f64,
        /// Down.
        dy: f64,
    },
    /// Maximised, or back.
    ToggleMaximise {
        /// The window.
        app: String,
        /// The clock.
        at: i64,
    },
    /// To its taskbar cell.
    Minimise(String),
    /// `Alt Shift` and an arrow.
    SnapKey {
        /// The window.
        app: String,
        /// The arrow.
        direction: Direction,
        /// The clock.
        at: i64,
    },
    /// Closed, by the person or not.
    Close {
        /// The window.
        app: String,
        /// The person closed it.
        person: bool,
    },
    /// Never put away, or let go.
    Keep {
        /// The window.
        app: String,
        /// Kept.
        kept: bool,
    },
    /// The next or previous window in the switcher's order.
    Cycle {
        /// The next one.
        forward: bool,
        /// The clock.
        at: i64,
    },
    /// Show desktop.
    MinimiseAll,
    /// Every window closed but the kept ones.
    PutAway,
    /// An icon dragged to another cell.
    MoveIcon {
        /// The icon's app.
        app: String,
        /// Its column.
        col: i32,
        /// Its row.
        row: i32,
    },
    /// Every icon back in its own place, wherever the desktop's size puts that.
    TidyIcons,
    /// Ai starts a turn in this world.
    TurnStart,
    /// Ai arrives in an app, as the focus policy decided.
    Arrive {
        /// The app.
        app: AppRef,
        /// What the policy decided.
        decision: FocusDecision,
        /// The clock.
        at: i64,
        /// A made app's own size.
        size: Option<DeskSize>,
    },
    /// Ai opened or changed a page this turn.
    AiShowed,
    /// Ai made or changed the app of this slug.
    AiMadeApp(String),
    /// Ai's turn ends.
    TurnEnd,
    /// The Browser's tabs, changed.
    Tabs(BrowserTabs),
}
