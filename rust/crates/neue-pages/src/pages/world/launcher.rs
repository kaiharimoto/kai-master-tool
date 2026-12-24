//! What stands over the desktop (`Launcher.kt`, `docs/world/DESKTOP.md` §2.4, §6.3): the launcher, the strip of windows while
//! its key is held, one notice at a time over the tray's corner, the tray, and the desk's own dialogs.

use neue_core::kotlin;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::world_address::{self, WorldAddress};
use neue_core::world::desk::world_notices::{Notice, NoticeKind};
use neue_core::world::world::YOU;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use super::view::View;
use super::{ALL_WORLDS, ASK_FIELD, CLEAR, FOUND, NAMED, NEW, OPEN, SEARCH, SETTINGS, SHOW, TOAST, VEIL, WALKED};
use crate::cursor;
use crate::shell::{After, App, Dialog, Field, Stands, WALL};
use crate::world::desk::STRIP_AFTER_MS;
use crate::world::{Worlds, on_worlds};

/// How many worlds the launcher shows before it is asked for all of them.
const WORLDS: usize = 5;
/// The most the launcher's search finds.
const MOST: usize = 40;

/// Something the launcher's search found (`Found`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// What it is: `App`, `World`, `Page` or `File`.
    pub kind: &'static str,
    /// Its name.
    pub title: String,
    /// What opens it.
    pub opens: Opens,
}

/// What a thing found opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opens {
    /// An app.
    App(AppRef),
    /// A world, by its id.
    World(String),
    /// A page of the world open, by its id.
    Page(String),
    /// A file of it.
    File(String),
}

/// What the launcher finds by `query`: the apps, Ai's own, the worlds, then the open world's pages and files.
pub fn found(worlds: &Worlds, query: &str) -> Vec<Found> {
    let needle = kotlin::lowercase(kotlin::trim(query));
    if needle.is_empty() {
        return Vec::new();
    }
    let one = |kind, title: String, opens| Found { kind, title, opens };
    let built_in = BuiltInApp::ENTRIES.into_iter().map(|a| one("App", a.title().to_string(), Opens::App(a.app())));
    let made = worlds.desk.apps.iter().map(|a| one("App", a.title(), Opens::App(AppRef::Made(a.slug.clone()))));
    let others = worlds.list.iter().map(|w| one("World", w.title.clone(), Opens::World(w.id.clone())));
    let boards = worlds.open.iter().flat_map(|w| &w.boards);
    let pages = boards.map(|b| one("Page", b.title.clone(), Opens::Page(b.id.clone())));
    let files = worlds.files.iter().map(|f| one("File", f.clone(), Opens::File(f.clone())));
    let all = built_in.chain(made).chain(others).chain(pages).chain(files);
    all.filter(|f| kotlin::lowercase(&f.title).contains(&needle)).take(MOST).collect()
}

/// Opens what was found.
pub(super) fn open_found(app: &mut App, w: &mut Worlds, found: &Found) {
    match &found.opens {
        Opens::App(to) => w.desk.open(to),
        Opens::World(id) => {
            w.open_world(app, id);
        }
        Opens::Page(id) => w.open_address(&WorldAddress::Board(id.clone())),
        Opens::File(path) => w.open_file(app, path),
    }
}

impl View<'_> {
    /// `DeskOverlays`: over a desk `size` pixels, the taskbar's `bottom` at its foot.
    pub(super) fn overlays(&self, size: (i32, i32), bottom: i32, taskbar: &Node) -> Vec<Node> {
        let desk = &self.worlds.desk;
        let mut over = Vec::new();
        let kit = self.kit;
        if desk.launcher_open {
            let veil = Node::space().outside(vec![
                Modifier::Width(size.0),
                Modifier::Height((size.1 - bottom).max(0)),
                Modifier::Ground(Ground::Veil(kit.colors.veil)),
                Modifier::Named(format!("{WALL}veil")),
                Modifier::Press(Press::new(VEIL)),
            ]);
            over.push(veil);
            let start = self.px(8.0);
            let most = self.px(640.0).min((size.1 - bottom - start).max(0));
            let launcher = self.launcher("scroll:world:launcher").outside(vec![
                Modifier::Width(self.px(560.0).min((size.0 - start).max(0))),
                Modifier::HeightIn(0, most),
                Modifier::Ground(Ground::Over(kit.colors.paper)),
                Modifier::Named(format!("{WALL}launcher")),
                Modifier::Press(Press::hold()),
            ]);
            over.push(corner(launcher, size, (Bias::START, Bias::END), (start, 0, 0, bottom + start)));
        }
        over.extend(self.strip().map(|strip| corner(strip, size, (Bias::CENTER, Bias::CENTER), (0, 0, 0, 0))));
        over.extend(desk.tray_open.then(|| self.tray(size, bottom)));
        if let Some(toast) = &desk.notices.toast {
            // Over the tray's corner: its right edge on the tray's own word.
            let bar = neue_kit::layout::measure(taskbar, neue_kit::layout::Constraints::up_to(size.0, bottom));
            let edge = bar.press_at(super::NOTICES).map_or(0, |r| size.0 - r[2].round() as i32);
            let end = edge.max(self.px(12.0));
            let down = self.px(bottom as f32 / kit.density + 12.0);
            over.push(corner(self.toast(toast), size, (Bias::END, Bias::END), (0, 0, end, down)));
        }
        over
    }

    /// `LauncherContent`: over the desktop, or a phone's whole page.
    pub(super) fn launcher(&self, scroll: &str) -> Node {
        let (worlds, kit) = (self.worlds, self.kit);
        let (gutter, half) = (self.px(tokens().grid.gutter as f32), self.px((tokens().grid.unit * 2) as f32));
        let query = self.page.drafts.get(SEARCH).map_or("", String::as_str);
        let mut parts = vec![self.field(SEARCH, None, "Find an app, a world, a page or a file")];
        let section = |words: &str| kit.label(words, false).with(Modifier::Padding(0, half, 0, 0));
        if kotlin::is_blank(query) {
            let recent = worlds.desk.desk.recent();
            if !recent.is_empty() && !self.phone() {
                parts.push(section("Open"));
                parts.push(self.names("open", recent.iter().filter_map(|w| w.app_ref())));
            }
            parts.push(section("Apps"));
            parts.push(self.names("apps", BuiltInApp::ENTRIES.into_iter().map(BuiltInApp::app)));
            if !worlds.desk.apps.is_empty() {
                parts.push(section("Made by Ai"));
                let made = worlds.desk.apps.iter().map(|a| {
                    let mut said = vec![kit.words_line(&a.title(), false, TextAlign::Left)];
                    if !kotlin::is_blank(&a.description) {
                        said.push(kit.words_line(&a.description, true, TextAlign::Left));
                    }
                    let named = Node::column(0, Bias::START, said).weighted(1.0, true);
                    self.launcher_row(Press::new(format!("{OPEN}made:app:{}", a.slug)).caption("Open"), vec![named])
                });
                parts.push(Node::column(0, Bias::START, made.collect()));
            }
            parts.push(section("Worlds"));
            parts.push(self.worlds_listed());
            if self.ai() {
                parts.push(section("Ask Ai"));
                parts.push(self.ask(ASK_FIELD));
            }
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            parts.push(self.act_flush("World settings: Python, typing, the avatar", goes, Press::new(SETTINGS)));
        } else {
            let found = found(worlds, query);
            if found.is_empty() {
                parts.push(kit.words("Nothing here is called that.", false, true));
            }
            let rows = found.iter().zip(0..).map(|(f, i)| {
                let kind = kit.label(f.kind, true).outside(vec![Modifier::Width(self.px(56.0))]);
                let title = kit.words_line(&f.title, false, TextAlign::Left).weighted(1.0, true);
                self.launcher_row(Press::new(format!("{FOUND}{i}")).caption("Open"), vec![kind, title])
            });
            parts.push(Node::column(0, Bias::START, rows.collect()));
        }
        Node::column(half, Bias::START, parts)
            .outside(vec![
                Modifier::FillMaxWidth,
                Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(scroll)),
                Modifier::Padding(gutter, gutter, gutter, gutter),
            ])
            .named(scroll)
    }

    fn worlds_listed(&self) -> Node {
        let worlds = self.worlds;
        let folded = worlds.list.len() > WORLDS && !self.page.all_worlds;
        let shown = if self.page.all_worlds { worlds.list.len() } else { WORLDS };
        let mut rows: Vec<Node> = Vec::new();
        for w in worlds.list.iter().take(shown) {
            let open = worlds.open.as_ref().is_some_and(|o| o.id == w.id);
            let hint = if open { "open".to_string() } else { format!("{} pages", w.boards.len()) };
            let role = if open { Role::TextMedium } else { Role::Text };
            let title = self.kit.nu_text(&w.title, role, self.kit.colors.ink, Some(1), TextAlign::Left);
            let mut press = Press::new(format!("{SHOW}{}", w.id));
            press.caption = (!open).then(|| "Open".to_string());
            rows.push(self.launcher_row(press, vec![title.weighted(1.0, true), self.kit.label(&hint, true)]));
        }
        let plain = ActionStyle::default;
        let new = Press::new(NEW);
        let ways = if folded {
            vec![self.act_flush("All worlds", plain(), Press::new(ALL_WORLDS)), self.act("New world", plain(), new)]
        } else {
            vec![self.act_flush("New world", plain(), new)]
        };
        rows.push(Node::row(0, Bias::START, ways));
        Node::column(0, Bias::START, rows)
    }

    /// `Names`: apps by name, on lines that wrap.
    fn names(&self, of: &str, apps: impl Iterator<Item = AppRef>) -> Node {
        let one = |app: AppRef| {
            let key = app.key();
            let press = Press::new(format!("{OPEN}{of}:{key}")).caption("Open");
            self.act(&self.worlds.desk.title(&key), ActionStyle::default(), press)
        };
        Node::flow(0, neue_kit::layout::Along::Start, 0, apps.map(one).collect())
            .outside(vec![Modifier::FillMaxWidth, self.kit.flush_start()])
    }

    /// `LauncherRow`.
    fn launcher_row(&self, press: Press, inside: Vec<Node>) -> Node {
        let grid = tokens().grid;
        let unit = self.px(grid.unit as f32);
        Node::row(self.px(grid.gutter as f32), Bias::CENTER, inside).outside(vec![
            Modifier::FillMaxWidth,
            self.row_height(),
            Modifier::Press(press),
            Modifier::Padding(0, unit, 0, unit),
        ])
    }

    /// `SwitchStrip`: the open windows while the key that walks them is held, once it has been held a moment.
    fn strip(&self) -> Option<Node> {
        let desk = &self.worlds.desk;
        let walk = desk.switching.as_ref().filter(|s| self.worlds.now() - s.since >= STRIP_AFTER_MS)?;
        let grid = tokens().grid;
        let (gutter, unit) = (self.px(grid.gutter as f32), self.px(grid.unit as f32));
        let half = self.px((grid.unit * 2) as f32);
        let names = walk.order.iter().enumerate().filter(|(_, app)| AppRef::parse(app).is_some()).map(|(i, app)| {
            let (chosen, title) = (i == walk.at, desk.title(app));
            let role = if chosen { Role::TextMedium } else { Role::Text };
            let words = self.kit.nu_text(&title, role, self.kit.colors.ink, Some(1), TextAlign::Left);
            let press = Press { label: Some(title), ..Press::new(format!("{WALKED}{i}")) }.caption("Show");
            Node::row(unit, Bias::CENTER, vec![cursor::focus_mark(self.kit, chosen), words])
                .outside(vec![Modifier::HeightIn(self.px(grid.line as f32), INFINITY), Modifier::Press(press)])
        });
        Some(Node::row(gutter, Bias::CENTER, names.collect()).outside(vec![
            Modifier::Ground(Ground::Over(self.kit.colors.paper)),
            Modifier::Named(format!("{WALL}strip")),
            Modifier::Padding(gutter, half, gutter, half),
        ]))
    }

    /// `Toast`: one notice, over the tray's corner.
    fn toast(&self, n: &Notice) -> Node {
        let grid = tokens().grid;
        let gutter = self.px(grid.gutter as f32);
        let half = self.px((grid.unit * 2) as f32);
        let words = |words: &str| {
            let words = self.kit.nu_text(words, Role::Text, self.kit.colors.ink, Some(2), TextAlign::Left);
            words.weighted(1.0, false)
        };
        let mut row = if kotlin::is_blank(&n.text) {
            vec![words(&n.title)]
        } else {
            vec![self.kit.label(&n.title, false), words(&n.text)]
        };
        if n.kind != NoticeKind::WindowClosed {
            let style = ActionStyle { primary: true, ..ActionStyle::default() };
            row.push(self.act(n.kind.action(), style, Press::new(format!("{NAMED}toast:{}", n.id))));
        }
        Node::row(gutter, Bias::CENTER, row).outside(vec![
            Modifier::WidthIn(0, self.px(420.0)),
            Modifier::Ground(Ground::Over(self.kit.colors.paper)),
            Modifier::Named(format!("{WALL}toast")),
            // Its page hears the pointer on it, which holds it.
            Modifier::Press(Press::new(TOAST).handed()),
            Modifier::Padding(gutter, half, gutter, half),
        ])
    }

    /// `Tray`: the last notices, the newest first, each with its action.
    pub(super) fn tray(&self, size: (i32, i32), bottom: i32) -> Node {
        let grid = tokens().grid;
        let gutter = self.px(grid.gutter as f32);
        let half = self.px((grid.unit * 2) as f32);
        let notices = &self.worlds.desk.notices;
        let head = vec![
            self.kit.label("Notices", true),
            Node::space().weighted(1.0, true),
            self.act("Clear", ActionStyle::default(), Press::new(CLEAR)),
        ];
        let head = Node::row(0, Bias::CENTER, head)
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(gutter, half, half, 0));
        let mut rows = Vec::new();
        if notices.tray.is_empty() {
            let pad = Modifier::Padding(gutter, gutter, gutter, gutter);
            rows.push(self.kit.words("Nothing new.", false, true).with(pad));
        }
        for n in &notices.tray {
            let mut said = vec![self.kit.words_line(&n.title, false, TextAlign::Left)];
            if !kotlin::is_blank(&n.text) {
                said.push(self.kit.nu_text(&n.text, Role::Text, self.kit.colors.quiet, Some(2), TextAlign::Left));
            }
            let mut row = vec![Node::column(0, Bias::START, said).weighted(1.0, true)];
            if n.kind != NoticeKind::WindowClosed {
                let press = Press::new(format!("{NAMED}tray:{}", n.id));
                row.push(self.act(n.kind.action(), ActionStyle::default(), press));
            }
            rows.push(Node::row(gutter, Bias::CENTER, row).with(Modifier::FillMaxWidth).with(Modifier::Padding(
                gutter,
                self.px((grid.unit * 3) as f32),
                half,
                0,
            )));
        }
        let scroll = "scroll:world:tray";
        let rows = Node::column(0, Bias::START, rows)
            .outside(vec![
                Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(scroll)),
                Modifier::Padding(0, 0, 0, half),
            ])
            .named(scroll);
        let edge = self.px(8.0);
        let tray = Node::column(0, Bias::START, vec![head, rows]).outside(vec![
            Modifier::Width(self.px(380.0).min((size.0 - 2 * edge).max(0))),
            Modifier::HeightIn(0, self.px(520.0).min((size.1 - bottom - edge).max(0))),
            Modifier::Ground(Ground::Over(self.kit.colors.paper)),
            Modifier::Named(format!("{WALL}tray")),
            Modifier::Press(Press::hold()),
        ]);
        corner(tray, size, (Bias::END, Bias::END), (0, 0, edge, bottom + edge))
    }
}

/// `node` within a box `size` pixels, against the sides `to` says, so many pixels in from each edge.
pub(super) fn corner(node: Node, size: (i32, i32), to: (Bias, Bias), pad: (i32, i32, i32, i32)) -> Node {
    Node::stack(to, vec![node]).outside(vec![
        Modifier::Width(size.0),
        Modifier::Height(size.1),
        Modifier::Padding(pad.0, pad.1, pad.2, pad.3),
    ])
}

/// `actOn(n)`: what a notice's one action does.
pub(super) fn act_on(w: &mut Worlds, id: i64) {
    let notices = &w.desk.notices;
    let Some(n) = notices.tray.iter().chain(&notices.toast).find(|n| n.id == id).cloned() else { return };
    w.desk.notices = w.desk.notices.acted(id);
    w.desk.tray_open = false;
    match n.kind {
        NoticeKind::RunFinished | NoticeKind::RunFailed => w.desk.open(&BuiltInApp::Terminal.app()),
        NoticeKind::Waiting => w.desk.open(&BuiltInApp::Thoughts.app()),
        NoticeKind::AiIsIn => {
            if let Some(to) = n.address.as_deref().and_then(AppRef::parse) {
                w.desk.open(&to);
            }
        }
        NoticeKind::AppFailed | NoticeKind::AppMade | NoticeKind::NewPages => {
            if let Some(address) = &n.address {
                w.open_address(&world_address::parse(address));
            }
        }
        NoticeKind::WindowClosed => {}
    }
}

// ---- The desk's dialogs -------------------------------------------------------------------------------------------

const CANCEL: &str = "world:dialog:cancel";
const DO_IT: &str = "world:dialog:do";
const NAME: &str = "world:dialog:name";

/// What a name is asked for (`DeskDialog`).
enum Naming {
    /// A new file.
    New,
    /// Another name for this one.
    Rename(String),
}

/// `NameDialog`.
struct Name {
    of: Naming,
    field: Field,
    /// Why the name was refused, until it is another.
    refused: Option<String>,
}

/// Asks for a new file's path.
pub fn new_file(app: &mut App) {
    app.open_dialog(Name { of: Naming::New, field: Field::new(""), refused: None });
}

/// Asks for another path for `path`.
pub fn rename(app: &mut App, path: &str) {
    app.open_dialog(Name { of: Naming::Rename(path.to_string()), field: Field::new(path), refused: None });
}

fn last_part(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

impl Name {
    fn submit(&mut self, app: &mut App) -> After {
        let name = kotlin::trim(self.field.text()).to_string();
        if name.is_empty() {
            return After::Stays;
        }
        let done = on_worlds(app, |w, app| match &self.of {
            Naming::New => w.new_file(app, &name).map(|path| w.open_file(app, &path)),
            Naming::Rename(path) => w.rename(app, path, &name).map(drop),
        });
        // One that is refused stays, with what was typed and why.
        self.refused = done.err();
        if self.refused.is_some() { After::Stays } else { After::Closes }
    }
}

impl Dialog for Name {
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn title(&self, _: &App) -> String {
        match &self.of {
            Naming::New => "New file".into(),
            Naming::Rename(path) => format!("Rename {}", last_part(path)),
        }
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(match self.of {
            Naming::New => "A path in this world: notes.md, lib/hands.js".into(),
            Naming::Rename(_) => "Its new path in this world".into(),
        })
    }

    fn body(&self, kit: &Kit, _: &App, _room: i32) -> Option<Node> {
        let field = kit.field_typed(self.field.text(), Some("Path"), "", Some(self.field.caret()), None);
        let field = field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(NAME))]);
        let why = self.refused.as_ref().map(|why| kit.words(why, false, false));
        Some(Node::column(kit.px(8.0), Bias::START, std::iter::once(field).chain(why).collect()))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let none = kotlin::is_blank(self.field.text());
        let does = if matches!(self.of, Naming::New) { "Make" } else { "Rename" };
        let style = ActionStyle { primary: true, disabled: none, ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action(does, style).pressing(Press::new(DO_IT).unless(none, Some("Give it a name"))),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            CANCEL => After::Closes,
            DO_IT => self.submit(app),
            _ => After::Stays,
        }
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.refused = None;
        self.field.typed(words)
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.refused = None;
        self.field = Field::new(words.replace('\n', " "));
        true
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        if key == "enter" {
            if self.submit(app) == After::Closes {
                app.finish_dialog();
            }
            return true;
        }
        let was = self.field.text().len();
        let took = self.field.key(key);
        self.refused.take_if(|_| self.field.text().len() != was);
        took
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        change(&mut self.field);
        true
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        change(&mut self.field);
        true
    }

    fn field(&self) -> Option<&str> {
        Some(self.field.text())
    }
}

/// Asks before `path` is deleted.
pub fn delete(app: &mut App, path: &str) {
    app.open_dialog(Delete(path.to_string()));
}

struct Delete(String);

impl Dialog for Delete {
    fn stands(&self) -> Stands {
        Stands::Page
    }

    fn title(&self, _: &App) -> String {
        format!("Delete {}?", last_part(&self.0))
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(format!("{} goes from this world. Its runs and pages stay.", self.0))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let style = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("Delete it", style).pressing(Press::new(DO_IT)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == DO_IT {
            on_worlds(app, |w, app| drop(w.delete(app, &self.0, YOU)));
        }
        if name == DO_IT || name == CANCEL { After::Closes } else { After::Stays }
    }
}
