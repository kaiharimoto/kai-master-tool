//! `core/world/desk/WorldIcons.kt`: every icon the World draws, number for number, on a grid of 32 units.
//!
//! Parity lane: `world-icons`.

use crate::kotlin;
use crate::world::apps::app_manifest::AppKind;

use super::super::world::BoardKind;
use super::app_ref::BuiltInApp;
use super::avatar_status::AvatarSign;

/// `IconShape`. A stroked shape's numbers are its centre line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconShape {
    /// A polyline, and whether its last point joins its first.
    Path(&'static [(i32, i32)], bool),
    /// A rectangle, stroked or filled.
    Box {
        /// Its left edge.
        x: i32,
        /// Its top.
        y: i32,
        /// Its width.
        w: i32,
        /// Its height.
        h: i32,
        /// Filled.
        filled: bool,
    },
    /// A stroked arc, clockwise from 0° at +x.
    Arc {
        /// Its centre.
        cx: i32,
        /// Down.
        cy: i32,
        /// Its radius.
        r: i32,
        /// Where it starts, degrees.
        start: i32,
        /// How far it goes.
        sweep: i32,
    },
}

/// `Icon`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icon {
    /// Its name, unique.
    pub name: &'static str,
    /// Its shapes.
    pub shapes: &'static [IconShape],
}

/// `Tile`: an app Ai made, its glyph in a frame with its letters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    /// Its glyph.
    pub glyph: Icon,
    /// One or two characters.
    pub monogram: String,
}

/// `WorldIcons.GRID`.
pub const GRID: i32 = 32;
/// `WorldIcons.STROKE`.
pub const STROKE: i32 = 2;
/// `WorldIcons.FIELD_MIN`.
pub const FIELD_MIN: i32 = 3;
/// `WorldIcons.FIELD_MAX`.
pub const FIELD_MAX: i32 = 29;
/// `WorldIcons.TILE_FRAME`.
pub const TILE_FRAME: IconShape = boxed(1, 1, 30, 30);
/// `WorldIcons.GLYPH_AT`.
pub const GLYPH_AT: i32 = 4;
/// `WorldIcons.GLYPH_SCALE`.
pub const GLYPH_SCALE: f32 = 0.5;
/// `WorldIcons.MONO_SIZE`.
pub const MONO_SIZE: i32 = 10;
/// `WorldIcons.MONO_AT`.
pub const MONO_AT: i32 = 28;

const fn line(points: &'static [(i32, i32)]) -> IconShape {
    IconShape::Path(points, false)
}

const fn closed(points: &'static [(i32, i32)]) -> IconShape {
    IconShape::Path(points, true)
}

const fn boxed(x: i32, y: i32, w: i32, h: i32) -> IconShape {
    IconShape::Box { x, y, w, h, filled: false }
}

const fn fill(x: i32, y: i32, w: i32, h: i32) -> IconShape {
    IconShape::Box { x, y, w, h, filled: true }
}

const fn arc(cx: i32, cy: i32, r: i32, start: i32, sweep: i32) -> IconShape {
    IconShape::Arc { cx, cy, r, start, sweep }
}

/// `WorldIcons.FILES`.
pub const FILES: Icon = Icon {
    name: "files",
    shapes: &[closed(&[(5, 7), (13, 7), (15, 9), (27, 9), (27, 25), (5, 25)]), line(&[(5, 13), (27, 13)])],
};

/// `WorldIcons.EDITOR`.
pub const EDITOR: Icon = Icon {
    name: "editor",
    shapes: &[
        closed(&[(7, 4), (20, 4), (25, 9), (25, 28), (7, 28)]),
        line(&[(20, 4), (20, 9), (25, 9)]),
        line(&[(11, 14), (21, 14)]),
        line(&[(11, 18), (19, 18)]),
        line(&[(11, 22), (15, 22)]),
        fill(17, 20, 2, 5),
    ],
};

/// `WorldIcons.TERMINAL`.
pub const TERMINAL: Icon = Icon {
    name: "terminal",
    shapes: &[boxed(5, 7, 22, 18), line(&[(9, 12), (13, 16), (9, 20)]), line(&[(15, 21), (21, 21)])],
};

/// `WorldIcons.BROWSER`.
pub const BROWSER: Icon = Icon {
    name: "browser",
    shapes: &[
        closed(&[(4, 10), (28, 10), (28, 27), (4, 27)]),
        line(&[(4, 10), (4, 5), (15, 5), (15, 10)]),
        line(&[(15, 7), (23, 7), (23, 10)]),
        line(&[(8, 15), (24, 15)]),
    ],
};

/// `WorldIcons.THOUGHTS`.
pub const THOUGHTS: Icon = Icon {
    name: "thoughts",
    shapes: &[
        closed(&[(5, 6), (27, 6), (27, 21), (13, 21), (8, 26), (8, 21), (5, 21)]),
        fill(10, 12, 2, 2),
        fill(15, 12, 2, 2),
        fill(20, 12, 2, 2),
    ],
};

/// `WorldIcons.INSTRUMENTS`.
pub const INSTRUMENTS: Icon = Icon {
    name: "instruments",
    shapes: &[
        arc(16, 22, 11, 180, 180),
        line(&[(5, 22), (27, 22)]),
        line(&[(16, 11), (16, 14)]),
        line(&[(8, 14), (10, 16)]),
        line(&[(24, 14), (22, 16)]),
        line(&[(16, 22), (22, 15)]),
        fill(14, 20, 4, 4),
    ],
};

/// `WorldIcons.LIBRARY`.
pub const LIBRARY: Icon = Icon {
    name: "library",
    shapes: &[
        boxed(5, 8, 5, 18),
        fill(12, 5, 5, 21),
        closed(&[(19, 9), (23, 8), (28, 25), (24, 26)]),
        line(&[(3, 28), (29, 28)]),
    ],
};

/// A card (the card's own 59 : 86, near enough) with braces inside: a card's effect, written as code.
pub const EFFECTS: Icon = Icon {
    name: "effects",
    shapes: &[
        boxed(7, 4, 18, 24),
        line(&[(14, 10), (12, 12), (12, 15), (10, 16), (12, 17), (12, 20), (14, 22)]),
        line(&[(18, 10), (20, 12), (20, 15), (22, 16), (20, 17), (20, 20), (18, 22)]),
    ],
};

/// Four squares, the first filled. The three open ones' centre lines sit a unit in, so all four read 8 × 8.
pub const LAUNCHER: Icon =
    Icon { name: "launcher", shapes: &[fill(6, 6, 8, 8), boxed(19, 7, 6, 6), boxed(7, 19, 6, 6), boxed(19, 19, 6, 6)] };

/// `WorldIcons.NOTICES`.
pub const NOTICES: Icon = Icon {
    name: "notices",
    shapes: &[
        closed(&[(5, 17), (8, 7), (24, 7), (27, 17), (27, 26), (5, 26)]),
        line(&[(5, 17), (11, 17), (13, 20), (19, 20), (21, 17), (27, 17)]),
    ],
};

/// `WorldIcons.NEW_WORLD`.
pub const NEW_WORLD: Icon = Icon {
    name: "new-world",
    shapes: &[boxed(5, 5, 22, 22), line(&[(16, 10), (16, 22)]), line(&[(10, 16), (22, 16)])],
};

/// `WorldIcons.PAGE_MARKDOWN`.
pub const PAGE_MARKDOWN: Icon = Icon {
    name: "page-markdown",
    shapes: &[
        line(&[(7, 8), (25, 8)]),
        line(&[(7, 13), (25, 13)]),
        line(&[(7, 18), (19, 18)]),
        line(&[(7, 23), (22, 23)]),
    ],
};

/// `WorldIcons.PAGE_CHART`.
pub const PAGE_CHART: Icon = Icon {
    name: "page-chart",
    shapes: &[fill(7, 17, 5, 9), fill(14, 9, 5, 17), fill(21, 13, 5, 13), line(&[(4, 27), (28, 27)])],
};

/// `WorldIcons.PAGE_GRAPH`.
pub const PAGE_GRAPH: Icon = Icon {
    name: "page-graph",
    shapes: &[
        line(&[(9, 21), (23, 9)]),
        line(&[(9, 22), (23, 22)]),
        line(&[(25, 11), (25, 20)]),
        fill(4, 19, 6, 6),
        fill(21, 5, 6, 6),
        fill(21, 19, 6, 6),
    ],
};

/// `WorldIcons.PAGE_FLOW`.
pub const PAGE_FLOW: Icon = Icon {
    name: "page-flow",
    shapes: &[
        boxed(11, 4, 10, 6),
        boxed(4, 22, 10, 6),
        boxed(18, 22, 10, 6),
        line(&[(16, 10), (16, 16)]),
        line(&[(9, 16), (23, 16)]),
        line(&[(9, 16), (9, 22)]),
        line(&[(23, 16), (23, 22)]),
    ],
};

/// `WorldIcons.PAGE_TABLE`.
pub const PAGE_TABLE: Icon = Icon {
    name: "page-table",
    shapes: &[boxed(5, 6, 22, 20), line(&[(5, 12), (27, 12)]), line(&[(5, 19), (27, 19)]), line(&[(13, 6), (13, 26)])],
};

/// `WorldIcons.PAGE_STAT`.
pub const PAGE_STAT: Icon =
    Icon { name: "page-stat", shapes: &[boxed(6, 6, 5, 5), boxed(21, 21, 5, 5), line(&[(8, 25), (24, 7)])] };

/// Two cards, the front filled: the back's centre line 13 × 19 (the card's own 59 : 86), the front its outer size.
pub const PAGE_CARDS: Icon = Icon { name: "page-cards", shapes: &[boxed(6, 5, 13, 19), fill(12, 8, 15, 21)] };

/// `WorldIcons.PAGE_BOARD`.
pub const PAGE_BOARD: Icon = Icon {
    name: "page-board",
    shapes: &[
        fill(4, 8, 3, 5),
        fill(9, 8, 3, 5),
        fill(14, 8, 3, 5),
        fill(19, 8, 3, 5),
        fill(24, 8, 3, 5),
        line(&[(4, 16), (27, 16)]),
        boxed(5, 20, 4, 5),
        boxed(14, 20, 4, 5),
        boxed(23, 20, 4, 5),
    ],
};

/// `WorldIcons.PAGE_LINE`.
pub const PAGE_LINE: Icon = Icon {
    name: "page-line",
    shapes: &[
        boxed(3, 13, 6, 6),
        boxed(23, 13, 6, 6),
        line(&[(9, 16), (13, 16)]),
        line(&[(19, 16), (23, 16)]),
        fill(12, 12, 8, 8),
    ],
};

/// `WorldIcons.PAGE_IMAGE`.
pub const PAGE_IMAGE: Icon = Icon {
    name: "page-image",
    shapes: &[boxed(5, 7, 22, 18), line(&[(5, 25), (13, 15), (19, 21), (22, 18), (27, 23)]), fill(20, 10, 3, 3)],
};

/// `WorldIcons.PAGE_HOME`.
pub const PAGE_HOME: Icon = Icon {
    name: "page-home",
    shapes: &[
        fill(4, 8, 7, 7),
        boxed(14, 9, 5, 5),
        boxed(23, 9, 5, 5),
        boxed(5, 19, 5, 5),
        boxed(14, 19, 5, 5),
        boxed(23, 19, 5, 5),
    ],
};

/// `WorldIcons.GLYPH_DICE`.
pub const GLYPH_DICE: Icon = Icon {
    name: "glyph-dice",
    shapes: &[boxed(6, 6, 20, 20), fill(9, 9, 4, 4), fill(14, 14, 4, 4), fill(19, 19, 4, 4)],
};

/// `WorldIcons.GLYPH_HAND`.
pub const GLYPH_HAND: Icon =
    Icon { name: "glyph-hand", shapes: &[boxed(4, 11, 10, 15), boxed(10, 8, 10, 15), fill(16, 4, 12, 17)] };

/// `WorldIcons.GLYPH_DECK`.
pub const GLYPH_DECK: Icon = Icon {
    name: "glyph-deck",
    shapes: &[fill(11, 4, 14, 19), line(&[(8, 7), (8, 26), (22, 26)]), line(&[(5, 10), (5, 29), (19, 29)])],
};

/// `WorldIcons.GLYPH_TALLY`.
pub const GLYPH_TALLY: Icon = Icon {
    name: "glyph-tally",
    shapes: &[
        line(&[(8, 8), (8, 24)]),
        line(&[(13, 8), (13, 24)]),
        line(&[(18, 8), (18, 24)]),
        line(&[(23, 8), (23, 24)]),
        line(&[(5, 21), (26, 11)]),
    ],
};

/// `WorldIcons.GLYPH_VERSUS`.
pub const GLYPH_VERSUS: Icon =
    Icon { name: "glyph-versus", shapes: &[boxed(5, 9, 9, 15), fill(18, 8, 10, 17), line(&[(16, 5), (16, 27)])] };

/// `WorldIcons.GLYPH_TIMER`.
pub const GLYPH_TIMER: Icon = Icon {
    name: "glyph-timer",
    shapes: &[
        arc(16, 18, 10, 0, 360),
        line(&[(16, 18), (16, 12)]),
        line(&[(16, 18), (21, 18)]),
        line(&[(13, 4), (19, 4)]),
    ],
};

/// `WorldIcons.GLYPH_CHECK`.
pub const GLYPH_CHECK: Icon =
    Icon { name: "glyph-check", shapes: &[boxed(5, 5, 22, 22), line(&[(10, 16), (14, 20), (22, 11)])] };

/// `WorldIcons.GLYPH_SEARCH`.
pub const GLYPH_SEARCH: Icon =
    Icon { name: "glyph-search", shapes: &[boxed(6, 6, 14, 14), line(&[(20, 20), (26, 26)])] };

/// `WorldIcons.GLYPH_NOTE`.
pub const GLYPH_NOTE: Icon = Icon {
    name: "glyph-note",
    shapes: &[
        boxed(7, 5, 18, 22),
        line(&[(11, 11), (21, 11)]),
        line(&[(11, 16), (21, 16)]),
        line(&[(11, 21), (17, 21)]),
    ],
};

/// A pen at a slant, its nib at the bottom left.
pub const SIGN_WRITE: Icon = Icon {
    name: "sign-write",
    shapes: &[closed(&[(6, 26), (8, 20), (22, 6), (26, 10), (12, 24)]), line(&[(8, 20), (12, 24)])],
};

/// Play.
pub const SIGN_RUN: Icon = Icon { name: "sign-run", shapes: &[closed(&[(10, 6), (25, 16), (10, 26)])] };

/// An open book.
pub const SIGN_READ: Icon = Icon {
    name: "sign-read",
    shapes: &[closed(&[(4, 8), (16, 11), (16, 26), (4, 23)]), closed(&[(16, 11), (28, 8), (28, 23), (16, 26)])],
};

/// A globe: the web.
pub const SIGN_BROWSE: Icon = Icon {
    name: "sign-browse",
    shapes: &[
        arc(16, 16, 12, 0, 360),
        line(&[(4, 16), (28, 16)]),
        line(&[(16, 4), (11, 10), (10, 16), (11, 22), (16, 28)]),
        line(&[(16, 4), (21, 10), (22, 16), (21, 22), (16, 28)]),
    ],
};

/// A pointer pressing.
pub const SIGN_PRESS: Icon = Icon {
    name: "sign-press",
    shapes: &[closed(&[(8, 4), (8, 24), (13, 19), (17, 27), (21, 25), (17, 18), (24, 18)])],
};

/// Three squares: thinking.
pub const SIGN_THINK: Icon =
    Icon { name: "sign-think", shapes: &[fill(5, 14, 4, 4), fill(14, 14, 4, 4), fill(23, 14, 4, 4)] };

/// A question, squared off.
pub const SIGN_ASK: Icon = Icon {
    name: "sign-ask",
    shapes: &[line(&[(9, 11), (9, 6), (23, 6), (23, 14), (16, 14), (16, 20)]), fill(14, 23, 4, 4)],
};

/// `WorldIcons.SIGN_DONE`.
pub const SIGN_DONE: Icon = Icon { name: "sign-done", shapes: &[line(&[(6, 16), (13, 23), (26, 9)])] };

/// `WorldIcons.SIGN_FAILED`.
pub const SIGN_FAILED: Icon =
    Icon { name: "sign-failed", shapes: &[line(&[(8, 8), (24, 24)]), line(&[(24, 8), (8, 24)])] };

/// `WorldIcons.ALL`: every distinct icon.
pub const ALL: &[Icon] = &[
    FILES,
    EDITOR,
    TERMINAL,
    BROWSER,
    THOUGHTS,
    INSTRUMENTS,
    LIBRARY,
    EFFECTS,
    LAUNCHER,
    NOTICES,
    NEW_WORLD,
    PAGE_MARKDOWN,
    PAGE_CHART,
    PAGE_GRAPH,
    PAGE_FLOW,
    PAGE_TABLE,
    PAGE_STAT,
    PAGE_CARDS,
    PAGE_BOARD,
    PAGE_LINE,
    PAGE_IMAGE,
    PAGE_HOME,
    GLYPH_DICE,
    GLYPH_HAND,
    GLYPH_DECK,
    GLYPH_TALLY,
    GLYPH_VERSUS,
    GLYPH_TIMER,
    GLYPH_CHECK,
    GLYPH_SEARCH,
    GLYPH_NOTE,
    SIGN_WRITE,
    SIGN_RUN,
    SIGN_READ,
    SIGN_BROWSE,
    SIGN_PRESS,
    SIGN_THINK,
    SIGN_ASK,
    SIGN_DONE,
    SIGN_FAILED,
];

/// `WorldIcons.GLYPHS`: the fifteen by the word Ai names them with.
pub const GLYPHS: &[(&str, Icon)] = &[
    ("odds", PAGE_STAT),
    ("dice", GLYPH_DICE),
    ("hand", GLYPH_HAND),
    ("deck", GLYPH_DECK),
    ("line", PAGE_LINE),
    ("tally", GLYPH_TALLY),
    ("versus", GLYPH_VERSUS),
    ("web", PAGE_GRAPH),
    ("flow", PAGE_FLOW),
    ("table", PAGE_TABLE),
    ("bars", PAGE_CHART),
    ("timer", GLYPH_TIMER),
    ("check", GLYPH_CHECK),
    ("search", GLYPH_SEARCH),
    ("note", GLYPH_NOTE),
];

/// `sign(s)`.
#[must_use]
pub fn sign(s: AvatarSign) -> Icon {
    match s {
        AvatarSign::Write => SIGN_WRITE,
        AvatarSign::Run => SIGN_RUN,
        AvatarSign::Read => SIGN_READ,
        AvatarSign::Browse => SIGN_BROWSE,
        AvatarSign::Show => PAGE_CHART,
        AvatarSign::App => LAUNCHER,
        AvatarSign::Press => SIGN_PRESS,
        AvatarSign::Think => SIGN_THINK,
        AvatarSign::Say => THOUGHTS,
        AvatarSign::Ask => SIGN_ASK,
        AvatarSign::Done => SIGN_DONE,
        AvatarSign::Failed => SIGN_FAILED,
    }
}

/// `builtIn(app)`.
#[must_use]
pub fn built_in(app: BuiltInApp) -> Icon {
    match app {
        BuiltInApp::Files => FILES,
        BuiltInApp::Editor => EDITOR,
        BuiltInApp::Terminal => TERMINAL,
        BuiltInApp::Browser => BROWSER,
        BuiltInApp::Thoughts => THOUGHTS,
        BuiltInApp::Instruments => INSTRUMENTS,
        BuiltInApp::Library => LIBRARY,
        BuiltInApp::Effects => EFFECTS,
    }
}

/// `page(kind)`: a page's tab glyph; a kind from a newer build draws as markdown.
#[must_use]
pub fn page(kind: Option<BoardKind>) -> Icon {
    match kind {
        Some(BoardKind::Markdown) | None => PAGE_MARKDOWN,
        Some(BoardKind::Chart) => PAGE_CHART,
        Some(BoardKind::Graph) => PAGE_GRAPH,
        Some(BoardKind::Flow) => PAGE_FLOW,
        Some(BoardKind::Table) => PAGE_TABLE,
        Some(BoardKind::Stat) => PAGE_STAT,
        Some(BoardKind::Cards) => PAGE_CARDS,
        Some(BoardKind::Board) => PAGE_BOARD,
        Some(BoardKind::Line) => PAGE_LINE,
        Some(BoardKind::Image) => PAGE_IMAGE,
    }
}

/// `defaultGlyph(kind)`: the glyph an app wears when it names none.
#[must_use]
pub fn default_glyph(kind: AppKind) -> &'static str {
    match kind {
        AppKind::Calculator => "odds",
        AppKind::Explorer => "line",
        AppKind::Tracker => "tally",
        AppKind::Simulator => "dice",
        AppKind::Viewer => "table",
        AppKind::Drill => "check",
        AppKind::Planner => "flow",
        AppKind::Notebook => "note",
    }
}

/// `monogram(name, given)`: one or two of `A` to `Z` and `0` to `9`: what was given, else the name's initials.
#[must_use]
pub fn monogram(name: &str, given: Option<&str>) -> String {
    let upper = kotlin::uppercase(given.unwrap_or_default());
    let clean: String = upper.chars().filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit()).take(2).collect();
    if !clean.is_empty() {
        return clean;
    }
    let words = name.split(|c: char| !c.is_ascii_alphanumeric()).filter_map(|w| w.chars().next());
    let initials: String = words.take(2).map(|c| c.to_ascii_uppercase()).collect();
    if initials.is_empty() { "AI".to_string() } else { initials }
}

fn glyph(word: &str) -> Option<Icon> {
    GLYPHS.iter().find(|(w, _)| *w == word).map(|(_, icon)| *icon)
}

/// `tile(name, kind, glyph, monogram)`: the glyph if it is one of the fifteen, else its kind's.
#[must_use]
pub fn tile(name: &str, kind: AppKind, given: Option<&str>, letters: Option<&str>) -> Tile {
    let asked = given.map(|g| kotlin::lowercase(kotlin::trim(g)));
    let icon = asked.and_then(|g| glyph(&g)).or_else(|| glyph(default_glyph(kind))).unwrap_or(PAGE_STAT);
    Tile { glyph: icon, monogram: monogram(name, letters) }
}
