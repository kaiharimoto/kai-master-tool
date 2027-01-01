//! Files (`FilesApp.kt`, `docs/world/DESKTOP.md` §3): the world's own files as a tree, and the code of the apps Ai made. A
//! click picks a file, a double-click or a finger's tap opens it, and its menu runs, renames and deletes it. A file's name is
//! only ever words: it is drawn as it is written, and read as nothing else.

use neue_core::world::apps::app_codec::{CODE_FILE, ROOT};
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::world::YOU;
use neue_core::world::world_codec::lang;
use neue_core::world::world_limits::RUN_SECONDS;
use neue_kit::kit::Role;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::view::View;
use super::{FILE, NEW_FILE, launcher};
use crate::shell::{App, Row};
use crate::world::{LineKind, Worlds, on_worlds, opens_as_page};

/// What the box its rows scroll in is called.
pub(super) const SCROLL: &str = "scroll:world:files";

/// One row of the tree: a folder's heading, or a file (`TreeRow`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeRow {
    /// Its path, a folder's ending in `/`.
    pub path: String,
    /// Its own part of it.
    pub name: String,
    /// How deep it stands.
    pub depth: i32,
    /// Whether it is a folder's heading.
    pub folder: bool,
    /// The app whose code it is.
    pub app: Option<String>,
}

impl TreeRow {
    fn new(path: String, name: &str, depth: usize, folder: bool) -> Self {
        TreeRow { path, name: name.to_string(), depth: i32::try_from(depth).unwrap_or(i32::MAX), folder, app: None }
    }
}

/// `tree(files)`: each file once, in the order of their paths, under its folders' names, each folder named once.
pub fn tree(files: &[String]) -> Vec<TreeRow> {
    let mut sorted: Vec<&String> = files.iter().collect();
    // As Kotlin orders words: by UTF-16 units.
    sorted.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    sorted.dedup();
    let (mut rows, mut open) = (Vec::new(), Vec::new());
    for path in sorted {
        let parts: Vec<&str> = path.split('/').collect();
        let Some((name, folders)) = parts.split_last() else { continue };
        let shared = folders.iter().zip(&open).take_while(|(a, b)| a == b).count();
        for d in shared..folders.len() {
            rows.push(TreeRow::new(format!("{}/", folders[..=d].join("/")), folders[d], d + 1, true));
        }
        open = folders.to_vec();
        rows.push(TreeRow::new(path.clone(), name, folders.len() + 1, false));
    }
    rows
}

/// Every row of Files: the world's own files, then Ai's apps.
pub fn rows(worlds: &Worlds) -> Vec<TreeRow> {
    let mut rows = vec![TreeRow::new("files/".into(), "files", 0, true)];
    rows.extend(tree(&worlds.files));
    if !worlds.desk.apps.is_empty() {
        rows.push(TreeRow::new(format!("{ROOT}/"), ROOT, 0, true));
    }
    for a in &worlds.desk.apps {
        let slug = &a.slug;
        rows.push(TreeRow::new(format!("{ROOT}/{slug}/"), slug, 1, true));
        let code = TreeRow::new(format!("{ROOT}/{slug}/{CODE_FILE}"), CODE_FILE, 2, false);
        rows.push(TreeRow { app: Some(slug.clone()), ..code });
    }
    rows
}

/// A click on the file `path`, or what opens it.
pub(super) fn clicked(app: &mut App, w: &mut Worlds, path: &str, opens: bool) {
    let made = rows(w).into_iter().find(|row| row.path == path).and_then(|row| row.app);
    match made {
        _ if !opens => w.picked = Some(path.to_string()),
        Some(slug) => w.desk.open(&AppRef::Made(slug)),
        None => w.open_file(app, path),
    }
}

/// What one click does to a file or an icon, `picked` already or not: a finger's tap opens it, and a mouse's opens it by two.
pub(super) fn clicks(picked: bool, finger: bool) -> &'static str {
    match (finger, picked) {
        (true, _) => "Open",
        (false, true) => "Double-click to open",
        (false, false) => "Select",
    }
}

impl View<'_> {
    /// `FilesTools`: New file, once a world is open.
    pub(super) fn files_tools(&self) -> Vec<Node> {
        let new = Press::new(NEW_FILE).tip("A new file in this world", None);
        self.worlds.open.iter().map(|_| self.bar_action("New file", true, new.clone())).collect()
    }

    /// `FilesApp`.
    pub(super) fn files(&self, (width, height): (i32, i32)) -> Node {
        let kit = self.kit;
        if self.worlds.open.is_none() {
            let pad = self.px(12.0);
            let none = kit.words("No world is open.", false, true).with(Modifier::Padding(pad, pad, pad, pad));
            return Node::stack((Bias::START, Bias::START), vec![none]);
        }
        let tall = self.px(if self.finger() { 40.0 } else { 28.0 });
        let start = |depth: i32| self.px((12 + depth * 12) as f32);
        let row = |row: TreeRow| {
            if row.folder {
                let words = kit.label(&format!("{}/", row.name), true);
                return Node::row(0, Bias::START, vec![words]).outside(vec![
                    Modifier::FillMaxWidth,
                    Modifier::Padding(start(row.depth), self.px(8.0), 0, self.px(2.0)),
                ]);
            }
            let picked = self.worlds.picked.as_ref() == Some(&row.path);
            let role = if picked { Role::TextMedium } else { Role::Text };
            let name = kit.nu_text(&row.name, role, kit.colors.ink, Some(1), TextAlign::Left);
            let mut said = vec![name.weighted(1.0, true)];
            if self.worlds.editor_path.as_ref() == Some(&row.path) && !picked {
                said.push(kit.label("open", true));
            }
            said.extend(lang(&row.path).map(|lang| kit.label(lang, true)));
            let press = Press::new(format!("{FILE}{}", row.path)).caption(clicks(picked, self.finger()));
            Node::row(self.px(6.0), Bias::CENTER, said).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Height(tall),
                Modifier::Press(press.with_menu().handed()),
                Modifier::Padding(start(row.depth), 0, self.px(10.0), 0),
            ])
        };
        let edge = self.px(6.0);
        let list = Node::column(0, Bias::START, rows(self.worlds).into_iter().map(row).collect())
            .outside(vec![
                Modifier::Width(width),
                Modifier::Height(height),
                Modifier::VerticalScrolled(0, self.app.scrolled(SCROLL)),
                Modifier::Padding(0, edge, 0, edge),
            ])
            .named(SCROLL);
        let mut layers = vec![list];
        if self.worlds.files.is_empty() {
            let none = kit.words("No files yet.", false, true);
            layers.push(none.with(Modifier::Padding(self.px(24.0), self.px(40.0), 0, 0)));
        }
        Node::stack((Bias::START, Bias::START), layers)
    }
}

/// The menu of the file `path`.
pub(super) fn menu(worlds: &Worlds, path: &str) -> Vec<Row> {
    let Some(row) = rows(worlds).into_iter().find(|row| row.path == path && !row.folder) else { return Vec::new() };
    if let Some(slug) = row.app {
        let open = move |app: &mut App| on_worlds(app, |w, _| w.desk.open(&AppRef::Made(slug.clone())));
        return vec![Row::new("open", "Open", open).hint("Its window")];
    }
    let code = lang(path).is_some();
    let why = if code { "Something is running" } else { "Only .js and .py files run" };
    let on = |does: fn(&mut App, &str)| {
        let path = path.to_string();
        move |app: &mut App| does(app, &path)
    };
    vec![
        Row::new("open", "Open", on(|app, path| on_worlds(app, |w, app| w.open_file(app, path))))
            .hint(if opens_as_page(path) { "As a page" } else { "In the Editor" }),
        Row::new("page", "Open as page", on(open_as_page)).hint("In the Browser"),
        Row::new("run", "Run", on(run)).unless(!code || worlds.running().is_some(), why),
        Row::new("rename", "Rename\u{2026}", on(launcher::rename)).apart(true),
        Row::new("delete", "Delete\u{2026}", on(launcher::delete)),
    ]
}

/// The file as a page of the Browser.
pub(super) fn open_as_page(app: &mut App, path: &str) {
    on_worlds(app, |w, _| w.open_address(&WorldAddress::File(path.to_string())));
}

fn run(app: &mut App, path: &str) {
    on_worlds(app, |w, app| {
        if let Err(why) = w.run(app, Some(path), None, None, RUN_SECONDS, YOU) {
            w.line(LineKind::Err, why);
        }
        w.desk.open(&BuiltInApp::Terminal.app());
    });
}
