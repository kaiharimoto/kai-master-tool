//! The desktop (`WorldDeskPage.kt`, `docs/world/DESKTOP.md` §2.1): the page's own ground, the icons in their cells, the plate
//! while no window is open, and the windows over them.

use std::collections::BTreeMap;

use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::desk_grid::{GAP, INSET, MADE_HEAD, TILE_H, TILE_W};
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::geometry::DeskArea;
use neue_core::world::desk::{desk_grid, world_home};
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node, kotlin_round};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::view::{self, View};
use super::{DESKTOP, ICON, NEW, PLATE_ASK, SUGGEST, WHAT, icons};
use crate::cursor;
use crate::shell::{App, PageId, Row};
use crate::world::{Worlds, on_worlds};

/// How wide the plate is at the most, dp.
const PLATE_W: f64 = 520.0;
/// What the plate of an empty world offers to ask.
pub(super) const SUGGESTIONS: [&str; 3] =
    ["Study my deck's openings", "Build me a hand-odds calculator", "Map how my cards search each other"];
/// Opens the Browser from the plate.
pub(super) const BROWSER: &str = "world:plate:browser";

/// `defaultCells(apps, rows)`: each icon's own cell, before the person moves any: the built-ins down the first column, Ai's
/// apps from the second.
pub fn default_cells(apps: &[AppManifest], rows: i32) -> Vec<(String, (i32, i32))> {
    let built_in = BuiltInApp::ENTRIES.into_iter().zip(0..).map(|(app, i)| (app.id().to_string(), (0, i)));
    let made = apps.iter().zip(0..).map(|(a, i)| (AppRef::Made(a.slug.clone()).key(), (1 + i / rows, i % rows)));
    built_in.chain(made).collect()
}

/// `cellAt(col, row)`: where a cell stands on the desktop, dp.
pub(super) fn cell_at((col, row): (i32, i32)) -> (f32, f32) {
    let head = if col >= 1 { MADE_HEAD } else { 0.0 };
    let x = INSET + (TILE_W + GAP) * f64::from(col);
    (x as f32, (INSET + head + TILE_H * f64::from(row)) as f32)
}

/// `cellUnder(x, y)`: the cell under a point of the desktop, dp.
pub fn cell_under(x: f32, y: f32) -> (i32, i32) {
    let col = kotlin_round((x - INSET as f32) / (TILE_W + GAP) as f32).max(0);
    let top = INSET as f32 + if col >= 1 { MADE_HEAD as f32 } else { 0.0 };
    (col, kotlin_round((y - top) / TILE_H as f32).max(0))
}

impl View<'_> {
    /// Every icon's cell now: the person's own where they moved it.
    pub(super) fn cells(&self, rows: i32) -> Vec<(String, (i32, i32))> {
        let desk = &self.worlds.desk;
        let own: BTreeMap<&str, (i32, i32)> =
            desk.desk.icons.iter().map(|c| (c.app.as_str(), (c.col, c.row))).collect();
        let cells = default_cells(&desk.apps, rows).into_iter();
        cells.map(|(app, cell)| (own.get(app.as_str()).copied().unwrap_or(cell), app)).map(|(c, a)| (a, c)).collect()
    }

    /// The desktop over the taskbar, `size` pixels.
    pub(super) fn desktop(&self, size: (i32, i32)) -> Node {
        let area = view::area(size, self.kit.density, self.worlds.desk.apps.len());
        let ground = Node::space().outside(vec![
            Modifier::Width(size.0),
            Modifier::Height(size.1),
            Modifier::Named(DESKTOP.into()),
            // Its name is for a screen reader: a pointer over it is told nothing, as in Kotlin.
            Modifier::Press(
                Press { shows_words: true, ..Press::labelled(DESKTOP, "The desktop") }.with_menu().handed(),
            ),
        ]);
        let (mut at, mut on) = (vec![(0, 0)], vec![ground]);
        let mut put = |x: i32, y: i32, node: Node| {
            at.push((x, y));
            on.push(node);
        };
        let rows = desk_grid::rows(area.full.h);
        if !self.worlds.desk.apps.is_empty() {
            let (x, _) = cell_at((1, 0));
            let label = self.kit.label("Made by Ai", false).with(Modifier::Padding(0, 0, 0, self.px(6.0)));
            let head = Node::stack((Bias::CENTER, Bias::END), vec![label]).outside(vec![
                Modifier::Width(self.px(TILE_W as f32)),
                Modifier::Height(self.px(MADE_HEAD as f32 - 4.0)),
            ]);
            put(self.px(x), self.px(INSET as f32), head);
        }
        for (key, cell) in self.cells(rows) {
            let Some(app) = AppRef::parse(&key) else { continue };
            let (x, y) = cell_at(cell);
            let (dx, dy) = self.page.hands.icon_drag(&key);
            put(self.px(x + dx), self.px(y + dy), self.icon(&app, &key));
        }
        let visible = self.worlds.desk.desk.visible();
        if visible.is_empty() {
            let (x, y, plate) = self.plate(&area);
            put(x, y, plate);
        }
        for w in visible {
            if let Some((x, y, frame)) = self.window(w, &area) {
                put(x, y, frame);
            }
        }
        if let Some(r) = self.page.hands.snap {
            let outline = Node::space().outside(vec![
                Modifier::Width(self.px(r.w as f32)),
                Modifier::Height(self.px(r.h as f32)),
                super::marks::snap(self.kit.colors.ink, self.kit.density),
                Modifier::Named("world:snap".into()),
            ]);
            put(self.px(r.x as f32), self.px(r.y as f32), outline);
        }
        // Not clipped: a window as large as the desktop has its edge just outside it.
        Node::place(at, on).outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)])
    }

    /// `DeskIcon`: an app's icon and its name.
    fn icon(&self, app: &AppRef, key: &str) -> Node {
        let desk = &self.worlds.desk;
        let selected = desk.selected_icon.as_deref() == Some(key);
        let made =
            matches!(app, AppRef::Made(_)).then(|| desk.apps.iter().find(|a| app.key() == made_key(a))).flatten();
        let width = Modifier::Width(self.px(TILE_W as f32));
        let picture = icons::app(app, self.px(32.0), &desk.apps, self.kit.colors.ink);
        let mark = cursor::focus_mark(self.kit, selected).outside(vec![Modifier::Padding(self.px(12.0), 0, 0, 0)]);
        let mark = Node::stack((Bias::START, Bias::CENTER), vec![mark]).with(width.clone());
        let role = if selected { Role::TextMedium } else { Role::Text };
        let name = self
            .kit
            .nu_text(&desk.title(key), role, self.kit.colors.ink, Some(2), TextAlign::Center)
            .outside(vec![Modifier::WidthIn(0, self.px(TILE_W as f32 - 8.0))]);
        let mut parts = vec![Node::stack((Bias::CENTER, Bias::CENTER), vec![picture, mark]).with(width.clone()), name];
        parts.extend(made.filter(|a| desk.is_new(a)).map(|_| self.kit.label("New", false)));
        let caption = if self.finger() || selected { "Open" } else { "Select" };
        Node::column(self.px(6.0), Bias::CENTER, parts).outside(vec![
            width,
            Modifier::Height(self.px(TILE_H as f32)),
            Modifier::Press(Press::new(format!("{ICON}{key}")).caption(caption).with_menu().handed()),
            Modifier::Padding(0, self.px(8.0), 0, 0),
        ])
    }

    /// `Plate`: what the place is for, or what is in it, and where it stands.
    fn plate(&self, area: &DeskArea) -> (i32, i32, Node) {
        let worlds = self.worlds;
        let work = area.work().unwrap_or(area.full);
        let x = work.x + ((work.w - PLATE_W) * 0.35).max(32.0);
        let y = (area.full.h * 0.24).clamp(32.0, 220.0);
        let ai = crate::pages::duel::ai_name(self.app);
        let kit = self.kit;
        let title = |words: &str| kit.nu_text(words, Role::Title, kit.colors.ink, Some(2), TextAlign::Left);
        let quiet = |words: &str| kit.words(words, false, true);
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        let mut said = Vec::new();
        match &worlds.open {
            Some(w) if !w.boards.is_empty() || worlds.files.len() > 1 || !worlds.desk.apps.is_empty() => {
                let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
                let (pages, files) = (count(w.boards.len()), count(worlds.files.len()));
                said.push(title(&w.title));
                said.push(quiet(&world_home::summary(pages, files, count(worlds.desk.apps.len()))));
                let mut ways = vec![self.act_flush("Open the browser", goes, Press::new(BROWSER))];
                if self.ai() {
                    ways.push(self.act(&format!("What {ai} did last"), goes, Press::new(WHAT)));
                }
                said.push(Node::row(self.px(12.0), Bias::START, ways));
                said.extend(self.ai().then(|| self.ask(PLATE_ASK)));
            }
            open => {
                let none = open.is_none();
                let (first, then) = if none {
                    let does = format!(
                        "A world is {ai}'s own small computer: it writes code there, runs it, and shows you what it finds \u{2014} \
                         every app it opens, as it opens it."
                    );
                    ("No world yet.".to_string(), does)
                } else {
                    let does = format!(
                        "Ask {ai} a question it can answer by running something. You will see it open each app it uses."
                    );
                    (format!("A computer for {ai}'s experiments."), does)
                };
                said.extend([title(&first), quiet(&then)]);
                if none {
                    let style = ActionStyle { primary: true, ..ActionStyle::default() };
                    said.push(self.act_flush("New world", style, Press::new(NEW)));
                }
                if self.ai() {
                    said.push(self.ask(PLATE_ASK));
                    let ways = SUGGESTIONS.iter().zip(0..);
                    let ways = ways.map(|(q, i)| self.act_flush(q, goes, Press::new(format!("{SUGGEST}{i}"))));
                    said.push(Node::column(0, Bias::START, ways.collect()));
                }
            }
        }
        let most = self.px(PLATE_W as f32);
        let plate = Node::column(self.px(14.0), Bias::START, said).outside(vec![
            // `offset` within the desktop: no wider than it, whatever the plate would like.
            Modifier::WidthIn(0, most.min(self.px(area.full.w as f32))),
            Modifier::HeightIn(0, INFINITY),
        ]);
        (self.px(x as f32), self.px(y as f32), plate)
    }
}

fn made_key(a: &AppManifest) -> String {
    AppRef::Made(a.slug.clone()).key()
}

/// `desktopMenu`.
pub(super) fn menu(worlds: &Worlds) -> Vec<Row> {
    let desk = &worlds.desk.desk;
    let op = |op: DeskOp| move |app: &mut App| on_worlds(app, |w, _| w.desk.apply(&op));
    vec![
        Row::new("show", "Show desktop", op(DeskOp::MinimiseAll))
            .hint("Minimise every window")
            .unless(desk.visible().is_empty(), "Nothing is open"),
        Row::new("away", "Put windows away", op(DeskOp::PutAway))
            .hint("All but the kept")
            .unless(desk.windows.is_empty(), "Nothing is open"),
        Row::new("tidy", "Tidy icons", tidy).unless(desk.icons.is_empty(), "They are in order"),
        Row::new("new", "New world", super::new_world).hint("Alt N").apart(true),
        Row::new("settings", "World settings", |app: &mut App| app.go(PageId::Settings, None))
            .hint("Python, typing, the avatar"),
    ]
}

/// `tidyIcons`: every icon the person moved back to its own cell, in order.
fn tidy(app: &mut App) {
    on_worlds(app, |w, _| {
        for (app, (col, row)) in default_cells(&w.desk.apps, i32::MAX) {
            if w.desk.desk.icons.iter().any(|c| c.app == app) {
                w.desk.apply(&DeskOp::MoveIcon { app, col, row });
            }
        }
    });
}

/// `iconMenu`.
pub(super) fn icon_menu(on: &App, app: &AppRef) -> Vec<Row> {
    let key = app.key();
    let pinned = on.settings().world.pinned.contains(&key);
    let opens = app.clone();
    let mut rows = vec![
        Row::new("open", "Open", move |app: &mut App| on_worlds(app, |w, _| w.desk.open(&opens))),
        Row::new("pin", if pinned { "Unpin" } else { "Pin" }, move |app: &mut App| super::pin(app, &key, !pinned))
            .hint("To the taskbar"),
    ];
    if let AppRef::Made(slug) = app {
        let files = |app: &mut App| on_worlds(app, |w, _| w.desk.open(&BuiltInApp::Files.app()));
        rows.push(Row::new("code", "Show code", files).hint(format!("apps/{slug}/main.js")).apart(true));
    }
    rows
}
