//! The Browser's pages (`browser/BrowserPages.kt`, `docs/world/DESKTOP.md` §4): a board, a file, a run, an instrument, every
//! page of the world, and the page that says there is no such page. Each is its kind, its title, Ai's note, where it came from
//! with ways there, and its body at the page's width. **What a page holds is read, never run**: words, numbers and pictures.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::desk::{browser_tabs, world_home};
use neue_core::world::world::{AI, Board, BoardKind, EventKind, WorldEvent};
use neue_core::world::world_codec::lang;
use neue_core::world::{instrument_form, instruments};
use neue_kit::kit::{ActionStyle, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, Turned, measure};
use neue_kit::press::Press;
use skia_safe::textlayout::TextAlign;

use super::boards::{Paints, written};
use super::lazy::{AT_ONCE, List};
use super::studies::capital;
use super::view::View;
use crate::parts;
use crate::world::{Stamp, Worlds};

/// `<address>`: a page in a list, opened here, and with the middle button beside this one.
pub(super) const ROW: &str = "world:browser:row:";
/// `<address>`: a word that leads to a page.
pub(super) const GO: &str = "world:browser:go:";
/// `<folder>`: one of Ai's apps, in its window.
pub(super) const APP: &str = "world:browser:app:";
/// `<name>`: an instrument, on its form.
pub(super) const STUDY: &str = "world:browser:study:";
/// The file in view, in the Editor, and run.
pub(super) const EDIT: &str = "world:browser:edit";
pub(super) const RUN: &str = "world:browser:run";
/// What home is filtered by.
pub(super) const FILTER: &str = "world:field:pages";
/// What a page's own list scrolls in, and home's.
pub(super) const SCROLL: &str = "scroll:world:page";
pub(super) const HOME: &str = "scroll:world:home";
/// A page's head, where Ai stands as it shows one.
pub(super) const HEAD: &str = "world:head";

/// How many rows of a file of values are read (`WorldTableRows`).
const TABLE_ROWS: usize = 300;

const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "gif", "webp"];

/// A file as its page reads it.
struct Text {
    whole: String,
    /// What it is shown as, when that is not its own words: a table's JSON, or a document's set out.
    shown: Option<String>,
    /// Where each line of what is shown lies.
    lines: Vec<(usize, usize)>,
}

impl Text {
    fn of(whole: String, ext: &str) -> Self {
        let shown = match ext {
            "csv" => Some(table_of(&whole, ',')),
            "tsv" => Some(table_of(&whole, '\t')),
            "json" => json::parse(&whole).ok().and_then(|e| json::write_pretty(&e).ok()),
            _ => None,
        };
        let text = shown.as_deref().unwrap_or(&whole);
        let of = |line: &str| (line.as_ptr() as usize - text.as_ptr() as usize, line.len());
        let lines = kotlin::lines(text).into_iter().map(of).collect();
        Text { whole, shown, lines }
    }

    fn shown(&self) -> &str {
        self.shown.as_deref().unwrap_or(&self.whole)
    }
}

/// The files read for their pages, each once and again when it is another.
#[derive(Default)]
pub(super) struct Texts(RefCell<HashMap<String, (Stamp, Rc<Text>)>>);

impl Texts {
    fn of(&self, worlds: &Worlds, path: &str) -> Option<Rc<Text>> {
        let stamp = worlds.stamp(path)?;
        let key = format!("{}/{path}", worlds.open.as_ref()?.id);
        let mut kept = self.0.borrow_mut();
        if let Some((read, text)) = kept.get(&key)
            && *read == stamp
        {
            return Some(Rc::clone(text));
        }
        let text = Rc::new(Text::of(worlds.peek(path)?, &extension(path)));
        kept.insert(key, (stamp, Rc::clone(&text)));
        Some(text)
    }
}

/// `path.substringAfterLast('.', "").lowercase()`.
fn extension(path: &str) -> String {
    path.rsplit_once('.').map(|(_, ext)| kotlin::lowercase(ext)).unwrap_or_default()
}

/// `csvTable(text, sep)`: a file of values as the World's table, its first row the columns, a quoted value read whole.
pub fn table_of(text: &str, sep: char) -> String {
    let fields = |line: &str| {
        let (mut out, mut field, mut quoted) = (Vec::new(), String::new(), false);
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if quoted && c == '"' && chars.peek() == Some(&'"') {
                field.push('"');
                chars.next();
            } else if c == '"' {
                quoted = !quoted;
            } else if c == sep && !quoted {
                out.push(std::mem::take(&mut field));
            } else {
                field.push(c);
            }
        }
        out.push(field);
        out
    };
    let mut rows =
        kotlin::lines(text).into_iter().filter(|line| !kotlin::is_blank(line)).take(TABLE_ROWS + 1).map(fields);
    let head = rows.next().unwrap_or_default();
    let row = |r: Vec<String>| {
        let mut cells = r.into_iter();
        Element::Array(head.iter().map(|_| Element::string(cells.next().unwrap_or_default())).collect())
    };
    let body = Element::Array(rows.map(row).collect());
    let mut table = Object::default();
    table.put("columns", Element::Array(head.iter().map(|name| Element::string(name.clone())).collect()));
    table.put("rows", body);
    json::to_text(&Element::Object(table))
}

/// `runOf(id)`: the run that pinned a board, the newest.
fn run_of<'w>(w: &'w Worlds, id: &str) -> Option<&'w WorldEvent> {
    let pinned = |e: &&WorldEvent| e.run.as_ref().is_some_and(|r| r.boards.iter().any(|b| b == id));
    w.activity.iter().rev().filter(|e| e.kind == EventKind::Run).find(pinned)
}

/// The run that began at `t`: a page it pinned may be written down in the same millisecond, and is no run (B1268).
fn run_at(w: &Worlds, t: i64) -> Option<&WorldEvent> {
    w.activity.iter().find(|e| e.t == t && e.kind == EventKind::Run)
}

fn board<'w>(w: &'w Worlds, id: &str) -> Option<&'w Board> {
    w.open.as_ref()?.boards.iter().find(|b| b.id == id)
}

/// A board's name: its title, else its id.
fn title_of(b: &Board) -> &str {
    if kotlin::is_blank(&b.title) { &b.id } else { &b.title }
}

/// Its kind in a word.
fn kind_of(b: &Board) -> &str {
    &b.kind
}

fn app_title(w: &Worlds, slug: &str) -> String {
    w.desk.apps.iter().find(|a| a.slug == slug).map_or_else(|| slug.to_string(), AppManifest::title)
}

/// `pageTitle(a)`: a page's name on its tab.
pub(super) fn page_title(w: &Worlds, a: &WorldAddress) -> String {
    match a {
        WorldAddress::Home(q) => q.as_ref().map_or_else(|| "Home".into(), |q| format!("Pages \u{b7} {q}")),
        WorldAddress::Board(id) => board(w, id).map_or("Taken down", title_of).to_string(),
        WorldAddress::File(path) => path.rsplit('/').next().unwrap_or(path).to_string(),
        WorldAddress::Run(t) => {
            let run = run_at(w, *t);
            run.map_or_else(|| "A run".into(), ran)
        }
        WorldAddress::Instrument(name) => capital(&name.replace('_', " ")),
        WorldAddress::App(slug) => app_title(w, slug),
        WorldAddress::Unknown(..) => "No such page".into(),
    }
}

/// What a run was of.
fn ran(e: &WorldEvent) -> String {
    let path = e.path.clone().or_else(|| e.run.as_ref().and_then(|r| r.path.clone()));
    path.unwrap_or_else(|| e.text.clone())
}

/// `runOf(…)` for the menu: the address of the run that pinned the board in view.
pub(super) fn run_address(w: &Worlds, id: &str) -> Option<String> {
    run_of(w, id).map(|e| WorldAddress::Run(e.t).format())
}

/// What a page is laid out in, and whether it is a picture of itself: nothing in one is pressed, scrolled or reported.
#[derive(Clone, Copy)]
struct Sheet {
    size: (i32, i32),
    still: bool,
}

/// `node` with nothing in it for a hand: what it says, and none of its presses, scrolls and names.
fn stilled(mut node: Node) -> Node {
    let still = |m: Modifier| match m {
        Modifier::Named(_) => None,
        Modifier::Press(p) => p.label.filter(|_| !p.shows_words).map(Modifier::Describes),
        Modifier::VerticalScrolled(out, _) => Some(Modifier::VerticalScrolled(out, 0)),
        m => Some(m),
    };
    node.modifiers = node.modifiers.into_iter().filter_map(still).collect();
    node.children = node.children.into_iter().map(stilled).collect();
    node
}

impl View<'_> {
    /// `PageAt`: the page in view, `size` pixels.
    pub(super) fn page_at(&self, a: &WorldAddress, size: (i32, i32)) -> Node {
        self.page_on(a, Sheet { size, still: false })
    }

    /// `PagePreview`: a page as a picture of itself, laid out at the size a window would give it and drawn at `scale`.
    pub(super) fn page_small(&self, a: &WorldAddress, (width, height): (f32, f32), scale: f32) -> Node {
        let whole = |dp: f32| neue_kit::layout::kotlin_round(dp * self.kit.density / scale);
        let size = (whole(width), whole(height));
        let page = stilled(self.page_on(a, Sheet { size, still: true })).outside(vec![
            Modifier::Turned(Turned { degrees: 0.0, scale, about: (0.0, 0.0) }),
            Modifier::Width(size.0),
            Modifier::Height(size.1),
        ]);
        Node::place(vec![(0, 0)], vec![page]).outside(vec![
            Modifier::Width(self.px(width)),
            Modifier::Height(self.px(height)),
            Modifier::Clip,
        ])
    }

    fn page_on(&self, a: &WorldAddress, sheet: Sheet) -> Node {
        match a {
            WorldAddress::Home(q) => self.home(q.as_deref(), sheet),
            WorldAddress::Board(id) => self.board_page(id, sheet),
            WorldAddress::File(path) => self.file_page(path, sheet),
            WorldAddress::Run(t) => self.run_page(*t, sheet),
            WorldAddress::Instrument(name) => self.instrument_page(name, sheet),
            WorldAddress::App(_) => self.no_page(a, "an app opens in its own window, never a tab", sheet),
            WorldAddress::Unknown(_, why) => self.no_page(a, why, sheet),
        }
    }

    /// `PageColumn` and `PageHead`: the kind, the title, the note and where it came from, and `body` in the room under them.
    fn column(&self, sheet: Sheet, head: Vec<Node>, body: impl FnOnce((i32, i32)) -> Node) -> Node {
        let (across, down, gap) = (self.px(24.0), self.px(16.0), self.px(8.0));
        let room = ((sheet.size.0 - 2 * across).max(0), (sheet.size.1 - 2 * down).max(0));
        let head = Node::column(self.px(4.0), Bias::START, head).named(HEAD);
        let tall = measure(&head, Constraints::up_to(room.0, INFINITY)).bounds.height;
        let left = (room.0, (room.1 - tall - gap).max(0));
        let body = body(left).outside(vec![Modifier::Width(left.0), Modifier::Height(left.1)]);
        Node::column(gap, Bias::START, vec![head, body]).outside(vec![
            Modifier::Width(sheet.size.0),
            Modifier::Height(sheet.size.1),
            Modifier::Padding(across, down, across, down),
        ])
    }

    fn head(&self, kind: &str, title: &str, note: &str) -> Vec<Node> {
        let kit = self.kit;
        let title = kit.nu_text(title, Role::Title, kit.colors.ink, Some(2), TextAlign::Left);
        let mut head = vec![kit.label(kind, true), title];
        if !kotlin::is_blank(note) {
            head.push(kit.nu_text(note, Role::Text, kit.colors.quiet, Some(4), TextAlign::Left));
        }
        head
    }

    /// A list that scrolls under a head, its rows `space` dp apart.
    fn scrolls(&self, room: (i32, i32), space: f32, rows: Vec<Node>) -> Node {
        Node::column(self.px(space), Bias::START, rows).outside(vec![
            Modifier::Width(room.0),
            Modifier::Height(room.1),
            Modifier::Named(SCROLL.into()),
            Modifier::VerticalScrolled(0, self.app.scrolled(SCROLL)),
        ])
    }

    // ---- A board ----

    fn board_page(&self, id: &str, sheet: Sheet) -> Node {
        let (kit, w) = (self.kit, self.worlds);
        let none = |why| self.no_page(&WorldAddress::Board(id.to_string()), why, sheet);
        if w.open.is_none() {
            return none("no world is open");
        }
        let Some(b) = board(w, id) else { return none("this page was taken down, or never pinned") };
        let mut head = self.head(&capital(kind_of(b)), title_of(b), &b.note);
        let plain = ActionStyle::default();
        let mut from = Vec::new();
        if let Some(source) = &b.source {
            from.push(self.quiet("from"));
            let made = source.strip_prefix("apps/").map(|rest| rest.split('/').next().unwrap_or(rest));
            let (words, press) = if let Some(slug) = made {
                (app_title(w, slug), format!("{APP}{slug}"))
            } else {
                (source.clone(), format!("{GO}{}", WorldAddress::File(source.clone()).format()))
            };
            from.push(self.act(&words, plain, Press::new(press)));
        }
        if let Some(run) = run_of(w, id) {
            let words = format!("ran {}", self.app.clock(run.t));
            let press = Press::new(format!("{GO}{}", WorldAddress::Run(run.t).format()));
            if b.source.is_some() {
                from.push(self.quiet("\u{b7}"));
                from.push(self.act(&words, plain, press));
            } else {
                from.push(self.act_flush(&words, plain, press));
            }
            from.extend(run.run.as_ref().map(|r| self.quiet(&format!("\u{b7} {} ms", r.ms))));
        } else if b.updated > 0 {
            let dot = if b.source.is_some() { "\u{b7} " } else { "" };
            from.push(self.quiet(&format!("{dot}pinned {}", self.app.clock(b.updated))));
        }
        head.push(Node::row(0, Bias::CENTER, from));
        let body = |(wide, tall): (i32, i32)| {
            let over = kit.px(8.0);
            self.board_body(b, (wide, (tall - over).max(0))).outside(vec![Modifier::Padding(0, over, 0, 0)])
        };
        self.column(sheet, head, body)
    }

    /// `BoardBody`. What is words is set as an answer of Ai's is (`words.rs`); the rest is the boards' own paint.
    fn board_body(&self, b: &Board, size: (i32, i32)) -> Node {
        if let Some(kind @ (BoardKind::Markdown | BoardKind::Cards | BoardKind::Board | BoardKind::Line)) = b.draws() {
            let pad = self.px(12.0);
            return self.markdown(&written(kind, &b.payload), size.0 - 2 * pad).outside(vec![
                Modifier::Width(size.0),
                Modifier::Height(size.1),
                Modifier::Named(SCROLL.into()),
                Modifier::VerticalScrolled(0, self.app.scrolled(SCROLL)),
                Modifier::Padding(pad, pad, pad, pad),
            ]);
        }
        Paints { kit: self.kit, app: self.app, worlds: self.worlds, pictures: &self.page.pictures }.body(b, size)
    }

    // ---- A file ----

    fn file_page(&self, path: &str, sheet: Sheet) -> Node {
        let w = self.worlds;
        if w.open.is_none() {
            return self.no_page(&WorldAddress::File(path.to_string()), "no world is open", sheet);
        }
        let ext = extension(path);
        let picture = PICTURES.contains(&ext.as_str());
        let text = if picture { None } else { self.page.surf.texts.of(w, path) };
        let goes = ActionStyle { goes: true, ..ActionStyle::default() };
        let mut does = vec![self.act("Open in the Editor", goes, Press::new(EDIT))];
        if lang(path).is_some() {
            does.push(self.act("Run", ActionStyle::default(), Press::new(RUN)));
        }
        let mut head = self.head("File", path, "");
        head.push(Node::row(0, Bias::START, does).outside(vec![self.kit.flush_start()]));
        let over = self.px(8.0);
        let shown = |kind: &str, payload: &str, (wide, tall): (i32, i32)| {
            let mut b = Board::new("file");
            (b.kind, b.title, b.payload) = (kind.into(), path.into(), payload.into());
            self.board_body(&b, (wide, (tall - over).max(0))).outside(vec![Modifier::Padding(0, over, 0, 0)])
        };
        self.column(sheet, head, |room| match text {
            _ if picture => shown("image", path, room),
            None if w.files.iter().any(|f| f == path) => self.quiet("Reading\u{2026}"),
            None => self.quiet(&format!("There is no {path} in this world.")),
            Some(text) => match ext.as_str() {
                "md" | "markdown" | "txt" => shown("markdown", &text.whole, room),
                "csv" | "tsv" => shown("table", text.shown(), room),
                _ => self.lines((path, &text), room, sheet.still),
            },
        })
    }

    /// `Lines`: a file's lines numbered, only those in sight laid out.
    fn lines(&self, (path, text): (&str, &Text), (width, height): (i32, i32), still: bool) -> Node {
        let kit = self.kit;
        let (over, after) = (self.px(8.0), self.px(12.0));
        let figures = text.lines.len().to_string().len();
        let shown = text.shown();
        let list = List {
            name: if still { "still" } else { SCROLL },
            size: (width, (height - over).max(0)),
            pad: (0, 0, 0),
            many: text.lines.len(),
            at: if still { 0 } else { self.app.scrolled(SCROLL) },
            at_once: AT_ONCE,
            gone: 0,
            loose: false,
        };
        let of = (path, shown.len(), text.lines.len(), kit.sp(Role::Text).to_bits());
        let list = self.page.lazy.column(
            &list,
            of,
            |_| (20.0 * kit.sp(Role::Text)).round() as i32,
            |i| {
                let (from, long) = text.lines[i];
                let number = format!("{:>figures$}", i + 1);
                let number = kit.nu_text(&number, Role::Text, kit.colors.quiet, None, TextAlign::Right);
                let line = kit.words(&shown[from..from + long], false, false);
                Node::row(0, Bias::START, vec![number.outside(vec![Modifier::Padding(0, 0, after, 0)]), line])
            },
        );
        list.outside(vec![Modifier::Padding(0, over, 0, 0)])
    }

    // ---- A run ----

    fn run_page(&self, at: i64, sheet: Sheet) -> Node {
        let (kit, w) = (self.kit, self.worlds);
        let Some(e) = run_at(w, at) else {
            return self.no_page(&WorldAddress::Run(at), "no run at that time in what this world remembers", sheet);
        };
        let who = if e.by == AI { crate::pages::duel::ai_name(self.app) } else { "you" };
        let went = e.run.as_ref().map(|r| format!(" \u{b7} {} ms \u{b7} {}", r.ms, if r.ok { "ok" } else { "failed" }));
        let mut head = self.head("Run", &ran(e), "");
        head.push(self.quiet(&format!("{} \u{b7} {who}{}", self.app.clock(e.t), went.unwrap_or_default())));
        self.column(sheet, head, |room| {
            let Some(r) = &e.run else { return self.scrolls(room, 12.0, vec![self.quiet(&e.text)]) };
            let part = |of: &str, rows: Vec<Node>| {
                let rows = std::iter::once(kit.label(of, true)).chain(rows).collect();
                Node::column(0, Bias::START, rows)
            };
            let mut said = Vec::new();
            if !kotlin::is_blank(&r.out) {
                said.push(part("Output", vec![kit.words(&r.out, false, false)]));
                if r.cut {
                    said.push(self.quiet(
                        "The output ran past what is kept: the whole of it is in out/, if it was written there.",
                    ));
                }
            }
            if !kotlin::is_blank(&r.err) {
                said.push(part("Error", vec![kit.words(&r.err, true, false)]));
            }
            if !r.boards.is_empty() {
                let row = |id: &String| {
                    let (b, to) = (board(w, id), WorldAddress::Board(id.clone()).format());
                    let title = b.map_or_else(|| format!("{id} (taken down)"), |b| b.title.clone());
                    let kind = b.filter(|b| b.draws().is_some()).map_or("", kind_of);
                    self.page_row(&to, &title, kind, "")
                };
                said.push(part("Pages it pinned", r.boards.iter().map(row).collect()));
            }
            if let Some(path) = r.path.as_ref().filter(|_| r.lang != "instrument") {
                let press = Press::new(format!("{GO}{}", WorldAddress::File(path.clone()).format()));
                let goes = ActionStyle { goes: true, ..ActionStyle::default() };
                said.push(self.act_flush(&format!("Open {path}"), goes, press));
            }
            self.scrolls(room, 12.0, said)
        })
    }

    // ---- An instrument ----

    fn instrument_page(&self, name: &str, sheet: Sheet) -> Node {
        let kit = self.kit;
        let Some(spec) = instruments::SPECS.iter().find(|s| s.name == name) else {
            return self.no_page(&WorldAddress::Instrument(name.to_string()), "there is no such instrument", sheet);
        };
        let form = instrument_form::of(name);
        let head = self.head("Instrument", form.map_or(spec.short, |f| f.question), spec.summary);
        self.column(sheet, head, |room| {
            let mut said = vec![kit.label("Its arguments", true)];
            match form {
                Some(form) => said.extend(form.fields.iter().map(|f| {
                    let hint = if kotlin::is_blank(f.hint) { String::new() } else { format!(" \u{2014} {}", f.hint) };
                    let unless =
                        if kotlin::is_blank(f.default) { String::new() } else { format!(" (default {})", f.default) };
                    let name = kit.words_line(f.name, false, TextAlign::Left);
                    let name = name.outside(vec![Modifier::WidthIn(self.px(120.0), INFINITY)]);
                    Node::row(self.px(12.0), Bias::START, vec![name, self.quiet(&format!("{}{hint}{unless}", f.label))])
                })),
                None => said.push(self.quiet(spec.args)),
            }
            said.push(kit.label("From code", true));
            said.push(self.quiet(&format!("ygo.tools.run('{name}', {{ \u{2026} }})   \u{b7}   world_tool {name}")));
            let style = ActionStyle { primary: true, goes: true, ..ActionStyle::default() };
            said.push(self.act_flush("Run it in Instruments", style, Press::new(format!("{STUDY}{name}"))));
            self.scrolls(room, 10.0, said)
        })
    }

    // ---- Home, and no page ----

    /// `HomePage`: every page of the world, the newest first, by what made them; its files; Ai's apps.
    fn home(&self, q: Option<&str>, sheet: Sheet) -> Node {
        let (kit, w) = (self.kit, self.worlds);
        let ai = crate::pages::duel::ai_name(self.app);
        let Some(world) = &w.open else {
            let line = format!("Open one from the world's name, or ask {ai} to try something here.");
            return parts::empty(kit, "No world open.", &line, None);
        };
        let filter = if sheet.still { q.unwrap_or_default() } else { self.page.filter(w) };
        let needle = kotlin::lowercase(kotlin::trim(filter));
        let has = |text: &str| needle.is_empty() || kotlin::lowercase(text).contains(&needle);
        let groups = world_home::groups(world, &w.activity, Some(filter));
        let files: Vec<&String> = w.files.iter().filter(|f| has(f)).collect();
        let apps: Vec<_> = w.desk.apps.iter().filter(|a| has(&a.title()) || has(&a.description)).collect();

        // Each row's own drawing, in their order: only those in sight are laid out.
        let mut rows: Vec<Box<dyn Fn() -> Node + '_>> = Vec::new();
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let holds = world_home::summary(count(world.boards.len()), count(w.files.len()), count(w.desk.apps.len()));
        rows.push(Box::new(move || {
            let (said, caret) = parts::written(self.page.writing.as_ref(), FILTER, filter);
            let field = kit.dense_typed(said, "Filter the pages, files and apps", caret).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Padding(0, self.px(8.0), 0, 0),
                Modifier::Named(FILTER.into()),
                Modifier::Press(Press::field(FILTER)),
            ]);
            let title = kit.nu_text(&world.title, Role::Title, kit.colors.ink, Some(2), TextAlign::Left);
            let holds = if holds.is_empty() { "Nothing here yet" } else { &holds };
            let said = vec![kit.label("Home", true), title, self.quiet(holds), field];
            Node::column(self.px(8.0), Bias::START, said)
        }));
        if groups.is_empty() {
            let words = if needle.is_empty() {
                format!(
                    "No pages yet. What {ai} shows you \u{2014} charts, webs, tables, cards \u{2014} opens here, a page a tab."
                )
            } else {
                "No page matches.".into()
            };
            let over = self.px(16.0);
            rows.push(Box::new(move || self.quiet(&words).outside(vec![Modifier::Padding(0, over, 0, 0)])));
        }
        for g in &groups {
            rows.push(Box::new(move || {
                let goes = ActionStyle { goes: true, ..ActionStyle::default() };
                let title = match g.run {
                    Some(run) => {
                        let press = Press::new(format!("{GO}{}", WorldAddress::Run(run).format()));
                        self.act_flush(&g.title, goes, press)
                    }
                    None => kit.label(&g.title, false),
                };
                let at = kit.label(&self.app.clock(g.at), true);
                Node::row(self.px(8.0), Bias::CENTER, vec![title, at])
                    .outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, self.px(20.0), 0, self.px(4.0))])
            }));
            for b in &g.boards {
                let to = WorldAddress::Board(b.id.clone()).format();
                rows.push(Box::new(move || self.page_row(&to, title_of(b), kind_of(b), &b.note)));
            }
        }
        let section = |words: &'static str| -> Box<dyn Fn() -> Node + '_> {
            let (over, under) = (self.px(24.0), self.px(4.0));
            Box::new(move || kit.label(words, false).outside(vec![Modifier::Padding(0, over, 0, under)]))
        };
        if !files.is_empty() {
            rows.push(section("Files"));
        }
        for path in files {
            let to = WorldAddress::File(path.clone()).format();
            let ext = path.rsplit_once('.').map_or("", |(_, ext)| ext);
            rows.push(Box::new(move || self.page_row(&to, path, ext, "")));
        }
        if !apps.is_empty() {
            rows.push(section("Apps"));
        }
        for a in apps {
            rows.push(Box::new(move || {
                self.row_of(Press::new(format!("{APP}{}", a.slug)), &a.title(), &a.description, "by Ai")
            }));
        }
        let (across, down) = (self.px(24.0), self.px(16.0));
        let list = List {
            name: if sheet.still { "still" } else { HOME },
            size: sheet.size,
            pad: (down, down, across),
            many: rows.len(),
            at: if sheet.still { 0 } else { self.app.scrolled(HOME) },
            at_once: AT_ONCE,
            gone: 0,
            loose: false,
        };
        let kinds: Vec<&str> = w.desk.apps.iter().map(|a| a.slug.as_str()).collect();
        let of = (&world.id, filter, world.boards.len(), &w.files, kinds, groups.len(), kit.sp(Role::Text).to_bits());
        self.page.lazy.column(&list, of, |_| self.px(32.0), |i| rows[i]())
    }

    /// `PageRow`: a page in a list, its title, its note and its kind.
    fn page_row(&self, address: &str, title: &str, kind: &str, note: &str) -> Node {
        self.row_of(Press::new(format!("{ROW}{address}")), title, note, kind)
    }

    fn row_of(&self, press: Press, title: &str, note: &str, kind: &str) -> Node {
        let kit = self.kit;
        let mut said = vec![kit.words_line(title, false, TextAlign::Left)];
        if !kotlin::is_blank(note) {
            said.push(kit.words_line(note, true, TextAlign::Left));
        }
        let mut row = vec![Node::column(0, Bias::START, said).weighted(1.0, true)];
        if !kotlin::is_blank(kind) {
            row.push(kit.label(kind, true));
        }
        let down = self.px(6.0);
        Node::row(self.px(12.0), Bias::CENTER, row).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(press.caption("Open")),
            Modifier::Padding(0, down, 0, down),
        ])
    }

    /// `NoPage`: that there is none, why, and the pages whose names are nearest.
    fn no_page(&self, a: &WorldAddress, why: &str, sheet: Sheet) -> Node {
        let raw = a.format();
        let head = self.head(
            "No such page",
            if kotlin::is_blank(&raw) { "Nothing" } else { &raw },
            &format!("There is no page here: {why}."),
        );
        let boards = self.worlds.open.as_ref().map_or(&[][..], |w| w.boards.as_slice());
        let near = near(&raw, boards);
        self.column(sheet, head, |_| {
            let row = |b: &&Board| {
                let to = WorldAddress::Board(b.id.clone()).format();
                self.page_row(&to, title_of(b), kind_of(b), "Did you mean this?")
            };
            let mut said: Vec<Node> = near.iter().map(row).collect();
            let goes = ActionStyle { goes: true, ..ActionStyle::default() };
            let home = Press::new(format!("{GO}{}", neue_core::world::desk::world_address::HOME));
            let home = self.act_flush("Every page of this world", goes, home);
            said.push(home.outside(vec![Modifier::Padding(0, self.px(8.0), 0, 0)]));
            Node::column(self.px(4.0), Bias::START, said)
        })
    }
}

/// The three boards whose names hold the most words of an address nothing is at.
fn near<'b>(raw: &str, boards: &'b [Board]) -> Vec<&'b Board> {
    let last = kotlin::lowercase(raw.rsplit('/').next().unwrap_or(raw));
    let words: Vec<&str> =
        last.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()).filter(|w| w.len() >= 3).collect();
    let holds = |b: &Board| {
        let (title, id) = (kotlin::lowercase(&b.title), kotlin::lowercase(&b.id));
        words.iter().filter(|w| title.contains(**w) || id.contains(**w)).count()
    };
    let mut near: Vec<(&Board, usize)> = boards.iter().map(|b| (b, holds(b))).filter(|(_, n)| *n > 0).collect();
    near.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    near.into_iter().take(3).map(|(b, _)| b).collect()
}

/// `pageSource(a)`: where a page came from, in a line.
pub(super) fn page_source(view: &View<'_>, a: &WorldAddress) -> String {
    let (w, app) = (view.worlds, view.app);
    match a {
        WorldAddress::Board(id) => {
            let Some(b) = board(w, id) else { return "taken down".into() };
            let run = run_of(w, id);
            let at = run.map(|e| e.t).or(Some(b.updated).filter(|at| *at > 0));
            let how = if run.is_some() { "ran" } else { "pinned" };
            let from = b.source.as_ref().map(|s| format!("from {s}"));
            let at = at.map(|at| format!("{how} {}", app.clock(at)));
            let said: Vec<String> = [from, at].into_iter().flatten().collect();
            if said.is_empty() { "a page of this world".into() } else { said.join(" \u{b7} ") }
        }
        WorldAddress::Home(_) => "every page of this world".into(),
        WorldAddress::File(path) => path.clone(),
        WorldAddress::Run(t) => format!("a run \u{b7} {}", app.clock(*t)),
        WorldAddress::Instrument(_) => "an instrument".into(),
        WorldAddress::App(_) => "an app".into(),
        WorldAddress::Unknown(raw, _) => raw.clone(),
    }
}

/// The card a tab's page is about, when it is about one.
pub(super) fn lead(w: &Worlds, tab: &browser_tabs::Tab) -> Option<String> {
    let WorldAddress::Board(id) = tab.parsed() else { return None };
    neue_core::world::desk::page_lead::card(board(w, &id)?)
}

/// The board a tab is on.
pub(super) fn board_of<'w>(w: &'w Worlds, a: &WorldAddress) -> Option<&'w Board> {
    let WorldAddress::Board(id) = a else { return None };
    board(w, id)
}

/// The built-in app the file in view is written in.
pub(super) const EDITOR: BuiltInApp = BuiltInApp::Editor;
