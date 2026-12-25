//! `core/world/World.kt`: a small computer of Ai's own, as `world.json` keeps it, its boards, and what happened in it, as
//! `log.jsonl` does.
//!
//! Parity lane: `world-kept`.

use crate::kotlin;
use crate::{kotlinx_class, kotlinx_enum};

/// `WorldEvent.AI`.
pub const AI: &str = "ai";
/// `WorldEvent.YOU`.
pub const YOU: &str = "you";

/// `World.MAX_BOARDS`.
pub const MAX_BOARDS: usize = 60;
/// `World.SCOPE_DECK`.
pub const SCOPE_DECK: &str = "deck:";
/// `World.SCOPE_WEB`.
pub const SCOPE_WEB: &str = "web:";

/// `WorldCanvas.WIDTH`.
pub const WIDTH: f64 = 520.0;
/// `WorldCanvas.HEIGHT`.
pub const HEIGHT: f64 = 380.0;
/// `WorldCanvas.GAP`.
pub const GAP: f64 = 32.0;
/// `WorldCanvas.COLUMNS`.
pub const COLUMNS: i32 = 3;

kotlinx_class! {
    /// `Board`: its kind is kept as its word, so one a newer build adds outlives an older build's save.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Board {
        /// Its id.
        "id" => pub id: String,
        /// Its title.
        "title" => pub title: String = String::new(),
        /// A [`BoardKind`]'s id.
        "kind" => pub kind: String = "markdown".to_string(),
        /// The kind's own text.
        "payload" => pub payload: String = String::new(),
        /// Where it stands on the canvas.
        "x" => pub x: f64 = 0.0,
        /// Down.
        "y" => pub y: f64 = 0.0,
        /// Its width.
        "w" => pub w: f64 = WIDTH,
        /// Its height.
        "h" => pub h: f64 = HEIGHT,
        /// The file whose run made it.
        "source" => pub source: Option<String> = None,
        /// When it was last pinned.
        "updated" => pub updated: i64 = 0,
        /// Ai's one line on what it shows and why.
        "note" => pub note: String = String::new(),
    }
}

impl Board {
    /// `Board(id)`, the rest at their defaults.
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            title: String::new(),
            kind: "markdown".to_string(),
            payload: String::new(),
            x: 0.0,
            y: 0.0,
            w: WIDTH,
            h: HEIGHT,
            source: None,
            updated: 0,
            note: String::new(),
        }
    }

    /// `type`: what it draws, none for a kind from a newer build.
    #[must_use]
    pub fn draws(&self) -> Option<BoardKind> {
        BoardKind::of(&self.kind)
    }
}

kotlinx_enum! {
    /// `BoardKind`.
    pub enum BoardKind {
        /// The chat's markdown.
        Markdown = "markdown",
        /// Bars, lines, points and heat.
        Chart = "chart",
        /// A web.
        Graph = "graph",
        /// The same as a flowchart.
        Flow = "flow",
        /// A table.
        Table = "table",
        /// One big number.
        Stat = "stat",
        /// Card art.
        Cards = "cards",
        /// A field.
        Board = "board",
        /// A line of play.
        Line = "line",
        /// A picture a run saved.
        Image = "image",
    }
}

impl BoardKind {
    /// `BoardKind.of(id)`, in any case.
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        let id = kotlin::lowercase(id);
        Self::ENTRIES.iter().copied().find(|k| k.serial_name() == id)
    }
}

kotlinx_class! {
    /// `World`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct World {
        /// Its id, its folder's name.
        "id" => pub id: String,
        /// Its title.
        "title" => pub title: String = "World".to_string(),
        /// What it is about: `deck:<id>` or `web:<id>`.
        "scope" => pub scope: Option<String> = None,
        /// When it was made.
        "created" => pub created: i64 = 0,
        /// When it was last changed.
        "updated" => pub updated: i64 = 0,
        /// What Ai chose to show, in the order it was pinned.
        "boards" => pub boards: Vec<Board> = Vec::new(),
        /// The file the editor last had open.
        "open" => pub open: Option<String> = None,
    }
}

impl World {
    /// `World(id, title)`, the rest at their defaults.
    #[must_use]
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.to_string(),
            title: title.to_string(),
            scope: None,
            created: 0,
            updated: 0,
            boards: Vec::new(),
            open: None,
        }
    }

    /// `board(id)`.
    #[must_use]
    pub fn board(&self, id: &str) -> Option<&Board> {
        self.boards.iter().find(|b| b.id == id)
    }

    /// `put(b)`: in place of the board with its id, or at the end.
    #[must_use]
    pub fn put(&self, b: &Board) -> Self {
        let mut out = self.clone();
        let mut there = false;
        for x in out.boards.iter_mut().filter(|x| x.id == b.id) {
            *x = b.clone();
            there = true;
        }
        if !there {
            out.boards.push(b.clone());
        }
        out
    }

    /// `drop(id)`.
    #[must_use]
    pub fn without(&self, id: &str) -> Self {
        let mut out = self.clone();
        out.boards.retain(|b| b.id != id);
        out
    }
}

kotlinx_enum! {
    /// `WorldEvent.Kind`.
    pub enum EventKind {
        /// The world was made.
        New = "new",
        /// A file was written.
        Write = "write",
        /// A file was deleted.
        Delete = "delete",
        /// A run.
        Run = "run",
        /// A board was pinned.
        Show = "show",
        /// A board was taken down.
        Unshow = "unshow",
        /// A line of words.
        Note = "note",
        /// An app made, changed, deleted, or one that threw.
        App = "app",
    }
}

kotlinx_class! {
    /// `RunRecord`: what ran, how it ended and what it said, and the boards it pinned.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RunRecord {
        /// The language.
        "lang" => pub lang: String = "js".to_string(),
        /// The file.
        "path" => pub path: Option<String> = None,
        /// Whether it ended well.
        "ok" => pub ok: bool = true,
        /// How long it took.
        "ms" => pub ms: i64 = 0,
        /// What it printed.
        "out" => pub out: String = String::new(),
        /// Why it failed.
        "err" => pub err: String = String::new(),
        /// The boards it pinned.
        "boards" => pub boards: Vec<String> = Vec::new(),
        /// Whether more was printed than was kept.
        "cut" => pub cut: bool = false,
    }
}

kotlinx_class! {
    /// `WorldEvent`: one thing that happened in a world.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct WorldEvent {
        /// When.
        "t" => pub t: i64 = 0,
        /// What kind of thing.
        "kind" => pub kind: EventKind = EventKind::Note,
        /// Who did it.
        "by" => pub by: String = AI.to_string(),
        /// The file.
        "path" => pub path: Option<String> = None,
        /// The board.
        "board" => pub board: Option<String> = None,
        /// One line, in words.
        "text" => pub text: String = String::new(),
        /// The run.
        "run" => pub run: Option<RunRecord> = None,
        /// The app, by its slug.
        "app" => pub app: Option<String> = None,
    }
}

/// `WorldCanvas.slot(n)`: the place for the `n`th board.
#[must_use]
pub fn slot(n: i32) -> (f64, f64) {
    (f64::from(n % COLUMNS) * (WIDTH + GAP), f64::from(n / COLUMNS) * (HEIGHT + GAP))
}

/// `WorldCanvas.free(boards)`: the first slot no board covers.
#[must_use]
pub fn free(boards: &[Board]) -> (f64, f64) {
    // A column's first free row is found past the foot of whatever covers it, however far down that is.
    let mut best: Option<(f64, i32)> = None;
    for column in 0..COLUMNS {
        let x = slot(column).0;
        let mut row = 0.0_f64;
        while row < best.map_or(f64::MAX, |(row, _)| row) {
            let y = row * (HEIGHT + GAP);
            let covers = |b: &&Board| x < b.x + b.w && b.x < x + WIDTH && y < b.y + b.h && b.y < y + HEIGHT;
            let Some(foot) = boards.iter().filter(covers).map(|b| b.y + b.h).reduce(f64::max) else {
                best = Some((row, column));
                break;
            };
            row = (row + 1.0).max((foot / (HEIGHT + GAP)).floor()).max(row * (1.0 + 1e-12));
        }
    }
    best.map_or(slot(0), |(row, column)| (slot(column).0, row * (HEIGHT + GAP)))
}
