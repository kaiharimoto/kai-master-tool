//! `02 Decks` (`DecksPage.kt`): every saved deck in a list, the last changed first. A press opens one on the builder; its row
//! has the rest of what can be done with it, under the pointer on a desk and behind More to a finger. The search finds a deck
//! by its name, by a card in it or by a tag read off its cards, and a tag above the list keeps to the decks that carry it.
//!
//! What the page shows is [`Library`]'s, read as it is turned to and whenever what it was read from has changed.

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::library::deck_library::deck_covers;
use neue_core::model::card::Card;
use neue_kit::grounds::Ground;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use crate::covers::Covers;
use crate::deck_files::{self, Which};
use crate::desk::{Input, Outcome};
use crate::faces::{self, Shown, Slot};
use crate::library::{self, Library};
use crate::menus::{self, Ask};
use crate::shell::{After, App, Bar, Claim, Confirm, Dialog, Drawn, Menu, Page, PageId, Room, Row};
use crate::versions::Versions;

/// The library's page.
pub(super) struct Decks;

/// The list's scrolling box.
const LIST: &str = "scroll:decks";
/// The field, and the page's own actions.
const FIND: &str = "decks:find";
const NEW: &str = "decks:new";
const IMPORT: &str = "decks:import";
const ALL: &str = "decks:all";
/// A tag over the list, by its place there: `decks:strip:0`.
const STRIP: &str = "decks:strip:";
/// A phone's one line of them, which a finger runs along.
const TAGS: &str = "scroll:across:tags";
/// A tag in a row: `decks:tag:<its place in the deck's own>:<deck>`.
const TAG: &str = "decks:tag:";
/// A deck's row, and what stands on it, each with the deck's id after it.
const ROW: &str = "decks:row:";
const COVERS: &str = "decks:covers:";
const OPEN: &str = "decks:open:";
const COPY: &str = "decks:copy:";
const EXPORT: &str = "decks:export:";
const DEFAULT: &str = "decks:default:";
const VERSIONS: &str = "decks:versions:";
const DELETE: &str = "decks:delete:";
const MORE: &str = "decks:more:";

/// One cover in a row, the counts' column and the date's, in dp.
const COVER: (f32, f32) = (44.0, 64.0);
const COUNTS: f32 = 128.0;
const CHANGED: f32 = 96.0;
/// Under this many dp a page's head stands on the page and not in the bar (`PageHeader`).
const HEADED: f32 = 600.0;
/// How many of the cards a deck was found by are named.
const NAMED: usize = 3;

impl Page for Decks {
    fn id(&self) -> PageId {
        PageId::Decks
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let Some(library) = app.held::<Library>() else { return Node::space().with(Modifier::FillMaxSize) };
        let page = Sheet { kit, app, library, phone: app.builder.form.phone(), touch: app.builder.form.touch() };
        page.draw(room)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        if headed(kit, app, room) {
            return Bar::Claim(Claim::default());
        }
        Bar::Claim(Claim { subject: Some(subject(app)), actions: actions(kit), ..Claim::default() })
    }

    fn open(&mut self, app: &mut App, _about: Option<&str>) {
        app.with(|library: &mut Library, app| {
            library.finding = false;
            library.hovered = None;
            library.read(app);
        });
    }

    fn close(&mut self, app: &mut App) {
        app.with(|library: &mut Library, _| {
            library.finding = false;
            library.hovered = None;
        });
    }

    fn field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        app.held::<Library>().filter(|library| library.finding).map(|library| library.filter.text())
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        flags.focus = self.field(app).is_some();
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        if what == Unwind::Focus {
            app.with(|library: &mut Library, _| library.finding = false);
        }
    }

    fn settle(&mut self, app: &mut App, _drawn: &Drawn<'_>) -> bool {
        app.with(|library: &mut Library, app| library.follow(app))
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, _time: i64) -> Outcome {
        app.with(|library: &mut Library, app| match input {
            Input::Moved(x, y) => hover(library, under(drawn, (x, y))),
            Input::Left => hover(library, None),
            // A press on the page's own paper lets go of the field, as a press on anything does.
            Input::Pressed(..) if library.finding => {
                library.finding = false;
                Outcome::done()
            }
            Input::Key(key, false, _, false) | Input::Again(key, false, _, false) if library.finding => {
                if !library.filter.key(key) {
                    return Outcome::default();
                }
                found_again(library, app)
            }
            Input::Typed(words) if library.finding && library.filter.typed(words) => found_again(library, app),
            Input::Query(words) if library.finding && library.filter.text() != words => {
                library.filter = crate::shell::Field::new(words);
                found_again(library, app)
            }
            _ => Outcome::default(),
        })
    }

    fn menu(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        let Some(id) = name.strip_prefix(ROW) else { return Outcome::default() };
        app.menu = row_menu(app, id, at);
        Outcome::done()
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        app.with(|library: &mut Library, _| library.finding = name == FIND);
        match name {
            FIND => {}
            NEW => new_deck(app),
            IMPORT if app.builder.form.touch() => app.menu = Some(menus::import_menu(drawn.below(IMPORT))),
            IMPORT => {
                app.asked.push(Ask::ImportFile);
                app.go(PageId::Builder, None);
            }
            ALL => keep_to(app, |_| None),
            _ => return row_chose(app, drawn, name),
        }
        Outcome::done()
    }
}

/// What a press on a tag or on a row does.
fn row_chose(app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
    let of = |prefix: &str| name.strip_prefix(prefix);
    if let Some(at) = of(STRIP).and_then(|at| at.parse::<usize>().ok()) {
        keep_to(app, |library| library.all_tags().get(at).map(|(tag, _)| tag.clone()));
    } else if let Some((at, id)) = of(TAG).and_then(|rest| rest.split_once(':')) {
        let at = at.parse::<usize>().unwrap_or(usize::MAX);
        keep_to(app, |library| {
            let deck = library.decks()?.iter().position(|d| d.entry.id == id)?;
            library.tags(deck).get(at).cloned()
        });
    } else if let Some(id) = of(ROW).or_else(|| of(OPEN)) {
        open_deck(app, id);
    } else if let Some(id) = of(COVERS) {
        pick_covers(app, id);
    } else if let Some(id) = of(COPY) {
        duplicate(app, id);
    } else if let Some(id) = of(EXPORT) {
        app.menu = Some(export_menu(app, id, drawn.below(name)));
    } else if let Some(id) = of(DEFAULT) {
        turn_default(app, id);
    } else if let Some(id) = of(VERSIONS) {
        versions(app, id);
    } else if let Some(id) = of(DELETE) {
        ask_delete(app, id);
    } else if let Some(id) = of(MORE) {
        app.menu = row_menu(app, id, drawn.below(name));
    } else {
        return Outcome::default();
    }
    Outcome::done()
}

fn found_again(library: &mut Library, app: &mut App) -> Outcome {
    library.find(app);
    Outcome::done()
}

fn hover(library: &mut Library, on: Option<String>) -> Outcome {
    let redraw = library.hovered != on;
    library.hovered = on;
    Outcome { redraw, ..Outcome::default() }
}

/// The deck whose row is under a point, whatever of it the point is on.
fn under(drawn: &Drawn<'_>, (x, y): (f32, f32)) -> Option<String> {
    let presses = drawn.placed.presses();
    let row =
        presses.iter().find(|(press, r)| press.name.starts_with(ROW) && x >= r[0] && x < r[2] && y >= r[1] && y < r[3]);
    row.and_then(|(press, _)| press.name.strip_prefix(ROW)).map(String::from)
}

// ---- what is done to a deck ------------------------------------------------------------------------------------------

fn new_deck(app: &mut App) {
    app.builder.new_deck();
    app.go(PageId::Builder, None);
}

fn keep_to(app: &mut App, tag: impl FnOnce(&Library) -> Option<String>) {
    app.with(|library: &mut Library, app| {
        let tag = tag(library);
        library.keep_to(app, tag.as_deref());
    });
}

/// The deck's name, as the page last read it.
fn name_of(app: &App, id: &str) -> Option<String> {
    app.held::<Library>()?.deck(id).map(|d| d.entry.name.clone())
}

/// Says that the library could not be written, and why.
fn failed(app: &mut App, what: &str, why: &str) {
    app.note(format!("{what}: {why}"));
}

/// Opening a deck replaces the one on the builder (`openDeck`): with Auto save off, one saved before is saved first, and one
/// never saved is asked about.
fn open_deck(app: &mut App, id: &str) {
    let state = &app.builder;
    if state.deck_id.as_deref() == Some(id) || !state.dirty || state.prefs.auto_save {
        go(app, id);
    } else if state.deck_id.is_some() {
        match library::save_builder(app) {
            Ok(()) => go(app, id),
            Err(why) => failed(app, "The deck was not saved", &why),
        }
    } else if state.deck.total_cards() == 0 {
        go(app, id);
    } else {
        app.open_dialog(Unsaved(id.to_string()));
    }
}

/// The deck put on the builder, and the builder turned to.
fn go(app: &mut App, id: &str) {
    if library::load(app, id) {
        app.go(PageId::Builder, None);
    } else {
        // Deleted since the list was read: the list is read again.
        library::reread(app);
    }
}

fn duplicate(app: &mut App, id: &str) {
    let Some(name) = name_of(app, id) else { return };
    match library::duplicate(app, id) {
        Ok(_) => app.note(format!("Duplicated \u{201c}{name}\u{201d}")),
        Err(why) => failed(app, "The deck was not duplicated", &why),
    }
    library::reread(app);
}

fn turn_default(app: &mut App, id: &str) {
    app.update_settings(|s| {
        s.default_deck_id = (s.default_deck_id.as_deref() != Some(id)).then(|| id.to_string());
    });
}

fn pick_covers(app: &mut App, id: &str) {
    let stored = app.held::<Library>().and_then(|library| library.deck(id));
    if let Some(picker) = stored.map(Covers::of) {
        app.open_dialog(picker);
    }
}

fn versions(app: &mut App, id: &str) {
    if let Some(name) = name_of(app, id) {
        let read = Versions::open(app, id, &name);
        app.open_dialog(read);
    }
}

/// The question before a deck is deleted: the one thing here that cannot be undone.
fn ask_delete(app: &mut App, id: &str) {
    let Some(name) = name_of(app, id) else { return };
    let id = id.to_string();
    app.open_dialog(Confirm {
        title: "Delete deck".into(),
        words: format!("\u{201c}{name}\u{201d} will be removed from this computer. This cannot be undone."),
        does: "Delete the deck".into(),
        deed: std::rc::Rc::new(move |app: &mut App| {
            if let Err(why) = library::delete(app, &id) {
                failed(app, "The deck was not deleted", &why);
            }
            library::reread(app);
        }),
    });
}

/// Which deck is written out: the live one when it is on the builder.
fn which(app: &App, id: &str) -> Which {
    if app.builder.deck_id.as_deref() == Some(id) { Which::Builder } else { Which::Stored(id.into()) }
}

/// A row's Export: the deck as it is saved, but for its code to scan and the share sheet, which take the live one.
fn export_menu(app: &App, id: &str, at: (f32, f32)) -> Menu {
    deck_files::export_menu(app, &Which::Stored(id.into()), &which(app, id), at)
}

/// Everything a row can do (`rowMenu`), for a right-click, a finger held on it, and More.
fn row_menu(app: &App, id: &str, at: (f32, f32)) -> Option<Menu> {
    name_of(app, id)?;
    let does = |key: &str, words: &str, deed: fn(&mut App, &str)| {
        let id = id.to_string();
        Row::new(key, words, move |app: &mut App| deed(app, &id))
    };
    let default = app.settings().default_deck_id.as_deref() == Some(id);
    let export = {
        let id = id.to_string();
        Row::new("export", "Export\u{2026}", move |app: &mut App| app.menu = Some(export_menu(app, &id, at)))
    };
    let rows = vec![
        does("open", "Open", open_deck),
        does("guide", "Player's guide", |app, _| app.missing("The player\u{2019}s guide")),
        does("copy", "Duplicate", duplicate),
        does("versions", "Versions\u{2026}", versions),
        does("default", if default { "Not default" } else { "Make default" }, turn_default),
        does("covers", "Choose covers\u{2026}", pick_covers),
        export,
        does("delete", "Delete\u{2026}", ask_delete).apart(true),
    ];
    Some(Menu::new("deck", at, rows))
}

/// Before an unsaved deck gives way to another (`unsavedBeforeOpen`).
struct Unsaved(String);

impl Dialog for Unsaved {
    fn title(&self, _: &App) -> String {
        "Keep the unsaved deck?".into()
    }

    fn describes(&self, app: &App) -> Option<String> {
        let name = library::named(&app.builder.name);
        Some(format!("\u{201c}{name}\u{201d} has never been saved. Opening another deck replaces it on the builder."))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let save = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Discard it", ActionStyle::default()).pressing(Press::new("unsaved:discard")),
            kit.action("Save it", save).pressing(Press::new("unsaved:save")),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == "unsaved:save"
            && let Err(why) = library::save_builder(app)
        {
            failed(app, "The deck was not saved", &why);
            return After::Stays;
        }
        go(app, &self.0);
        After::Closes
    }
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

/// How many decks there are.
fn subject(app: &App) -> String {
    match app.held::<Library>().and_then(Library::decks).map(<[_]>::len) {
        None => "Loading".into(),
        Some(1) => "1 deck".into(),
        Some(n) => format!("{n} decks"),
    }
}

/// Whether the page's head stands on the page: a phone's, whose bar names the page, and a narrow window's.
fn headed(kit: &Kit, app: &App, room: Room) -> bool {
    app.builder.form.phone() || (room.width as f32 / kit.density) < HEADED
}

/// The page's own actions.
fn actions(kit: &Kit) -> Vec<Node> {
    let new = ActionStyle { goes: true, ..ActionStyle::default() };
    let import = ActionStyle { opens: true, ..ActionStyle::default() };
    vec![
        kit.action("New deck", new).pressing(Press::new(NEW)),
        kit.action("Import", import).pressing(Press::new(IMPORT)),
    ]
}

/// The page being drawn.
struct Sheet<'a> {
    kit: &'a Kit,
    app: &'a App,
    library: &'a Library,
    phone: bool,
    touch: bool,
}

impl Sheet<'_> {
    fn px(&self, dp: i32) -> i32 {
        self.kit.px(dp as f32)
    }

    /// The page's margin, in pixels.
    fn margin(&self) -> i32 {
        let grid = tokens().grid;
        self.px(if self.phone { grid.phone_margin } else { grid.margin })
    }

    fn draw(&self, room: Room) -> Node {
        let mut above = Vec::new();
        if headed(self.kit, self.app, room) {
            above.push(self.head());
        }
        above.push(self.find());
        above.extend(self.strip());
        let above = Node::column(0, Bias::START, above).with(Modifier::FillMaxWidth);
        let taken = measure(&above, Constraints::up_to(room.width, INFINITY)).bounds.height;
        let list = self.list((room.width, (room.height - taken).max(0)));
        Node::column(0, Bias::START, vec![above, list.weighted(1.0, true)]).with(Modifier::FillMaxSize)
    }

    /// `PageHeader` where no bar has it: how many, then the actions, wrapping.
    fn head(&self) -> Node {
        let grid = tokens().grid;
        let (margin, down) = (self.px(grid.phone_margin), self.px(grid.unit * 3));
        let between = self.px(grid.unit * 2);
        let said = self.kit.words(&subject(self.app), false, true);
        let actions = Node::flow(self.px(grid.phone_gutter), Along::Start, between, actions(self.kit));
        Node::column(between, Bias::START, vec![said, actions])
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(margin, down, margin, down))
    }

    /// The field decks are found by, the page's first line.
    fn find(&self) -> Node {
        let field = &self.library.filter;
        let caret = self.library.finding.then(|| field.caret());
        let field =
            self.kit.field_typed(field.text(), None, "Find a deck, or a card in one", caret, None).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Padding(self.margin(), self.px(tokens().grid.unit * 2), self.margin(), 0),
                Modifier::Press(Press::field(FIND)),
            ]);
        field.named(FIND)
    }

    /// Every tag in the library, the most used first: on a desk they wrap, on a phone they are one line that runs on.
    fn strip(&self) -> Option<Node> {
        let all = self.library.all_tags();
        if all.is_empty() {
            return None;
        }
        let kept = self.library.tag.as_deref();
        let tag = |words: &str, chosen: bool, count: Option<&str>, name: String, caption: &str| {
            self.kit.tag(words, chosen, count).pressing(Press::new(name).caption(caption))
        };
        let mut tags = vec![tag("All", kept.is_none(), None, ALL.into(), "Every deck")];
        tags.extend(all.iter().enumerate().map(|(i, (words, n))| {
            let chosen = kept == Some(words.as_str());
            let caption = if chosen { "Clear" } else { "Filter" };
            tag(words, chosen, Some(&n.to_string()), format!("{STRIP}{i}"), caption)
        }));
        let unit = tokens().grid.unit;
        Some(if self.phone {
            let (across, top, foot) = (self.px(16), self.px(8), self.px(12));
            // Wrapped, forty tags would take half a phone.
            Node::row(self.px(6), Bias::START, tags).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Named(TAGS.into()),
                Modifier::HorizontalScrolled(self.app.scrolled(TAGS)),
                Modifier::Padding(across, top, across, foot),
            ])
        } else {
            Node::flow(self.px(unit * 2), Along::Start, 0, tags).with(Modifier::FillMaxWidth).with(Modifier::Padding(
                self.margin(),
                0,
                self.margin(),
                self.px(unit * 2),
            ))
        })
    }

    /// The decks, or why there are none, in `room` pixels.
    fn list(&self, room: (i32, i32)) -> Node {
        let Some(decks) = self.library.decks() else { return Node::space() };
        if decks.is_empty() {
            let line = "Build a deck and save it, or import a .ydk file, and it is kept here.";
            let style = ActionStyle { primary: true, goes: true, ..ActionStyle::default() };
            // The page's bar says it too; this one is the one to press.
            let new = self.kit.action("New deck", style).pressing(Press::new(NEW));
            return self.empty("Nothing yet.", line, Some(new));
        }
        let found = self.library.found();
        if found.is_empty() {
            let line = "No saved deck has that in its name, in its cards or in its tags.";
            return self.empty("No matches.", line, None);
        }
        // Only the rows in sight are made, and their pictures with them; the rest are their height.
        let scrolled = self.app.scrolled(LIST);
        let heads = (!self.phone).then(|| self.heads());
        let mut top =
            heads.as_ref().map_or(0, |heads| measure(heads, Constraints::up_to(room.0, INFINITY)).bounds.height);
        let rows: Vec<(usize, &[String], i32)> =
            found.iter().map(|f| (f.at, f.cards.as_slice(), self.tall(&decks[f.at], &f.cards))).collect();
        let whole = top + rows.iter().map(|(_, _, tall)| tall).sum::<i32>();
        let from = scrolled.min(whole - room.1).max(0);
        let mut lines: Vec<Node> = heads.into_iter().collect();
        for (at, cards, tall) in rows {
            let seen = top + tall > from - room.1 && top < from + 2 * room.1;
            top += tall;
            lines.push(if seen {
                self.row(at, &decks[at], cards)
            } else {
                Node::space().with(Modifier::Height(tall)).with(Modifier::FillMaxWidth)
            });
        }
        Node::column(0, Bias::START, lines)
            .with(Modifier::FillMaxWidth)
            .outside(vec![Modifier::VerticalScrolled(self.px(30), scrolled)])
            .named(LIST)
    }

    /// Nothing to list (`EmptyState`).
    fn empty(&self, title: &str, line: &str, action: Option<Node>) -> Node {
        let grid = tokens().grid;
        let title = self
            .kit
            .nu_text(title, Role::Title, self.kit.colors.ink, Some(3), TextAlign::Left)
            .outside(vec![Modifier::WidthIn(0, self.px(672))]);
        let line = self.kit.words(line, false, false).outside(vec![Modifier::WidthIn(0, self.px(448))]);
        let mut said = vec![title, line];
        said.extend(action.map(|node| node.outside(vec![Modifier::Padding(0, self.px(grid.unit * 2), 0, 0)])));
        let (across, down) = (self.px(32), self.px(grid.line * 2));
        Node::column(self.px(grid.unit * 2), Bias::START, said).with(Modifier::Padding(across, down, across, down))
    }

    /// The heads over a desk's rows, each over its column.
    fn heads(&self) -> Node {
        let grid = tokens().grid;
        let end = |words: &str| self.kit.nu_text(words, Role::Label, self.kit.colors.ink, Some(1), TextAlign::Right);
        let columns = vec![
            Node::space().with(Modifier::Width(self.covers_wide())),
            self.kit.label("Deck", false).weighted(1.0, true),
            self.kit.label("Main \u{b7} Extra \u{b7} Side", false).outside(vec![self.wide(COUNTS)]),
            self.kit.label("Tags", false).weighted(1.0, true),
            end("Changed").outside(vec![self.wide(CHANGED)]),
        ];
        let margin = self.margin();
        Node::row(self.px(grid.gutter), Bias::START, columns).with(Modifier::FillMaxWidth).with(Modifier::Padding(
            margin,
            self.px(grid.unit * 3),
            margin,
            self.px(grid.unit),
        ))
    }

    fn wide(&self, dp: f32) -> Modifier {
        Modifier::Width(self.kit.px(dp))
    }

    /// How wide the covers' column is: three places, one on a phone.
    fn covers_wide(&self) -> i32 {
        let most = if self.phone { 1 } else { deck_covers::MAX as i32 };
        self.kit.px(COVER.0) * most + self.px(tokens().grid.unit * 2) * (most - 1)
    }

    /// The deck's faces: the cards chosen for it that are still in it, else its most-played.
    fn faces(&self, stored: &StoredDeck) -> Vec<&Card> {
        let chosen = library::covers(self.app, &stored.entry.id);
        let shown = deck_covers::shown(chosen, &stored.entry.deck);
        shown.into_iter().filter_map(|id| self.app.builder.cards.by_id(id)).collect()
    }

    /// What the deck is to the app: on the builder, and what it opens with.
    fn standing(&self, id: &str) -> String {
        let current = self.app.builder.deck_id.as_deref() == Some(id);
        let default = self.app.settings().default_deck_id.as_deref() == Some(id);
        let said = [(current, "On the builder"), (default, "Default \u{b7} opens in the Builder")];
        said.into_iter().filter(|(is, _)| *is).map(|(_, words)| words).collect::<Vec<_>>().join(" \u{b7} ")
    }

    /// How tall a deck's row is.
    fn tall(&self, stored: &StoredDeck, cards: &[String]) -> i32 {
        let words = measure(&self.named(0, stored, cards), Constraints::up_to(self.px(400), INFINITY)).bounds.height;
        let finger = if self.touch { self.kit.line() } else { 0 };
        words.max(self.kit.px(COVER.1)).max(finger) + 2 * self.px(tokens().grid.unit * 2)
    }

    /// The deck's name with what it is under it, its counts and tags too on a phone, and the cards it was found by.
    fn named(&self, at: usize, stored: &StoredDeck, cards: &[String]) -> Node {
        let kit = self.kit;
        let entry = &stored.entry;
        let current = self.app.builder.deck_id.as_deref() == Some(entry.id.as_str());
        let role = if current { Role::TextMedium } else { Role::Text };
        let mut said = vec![kit.nu_text(&entry.name, role, kit.colors.ink, Some(1), TextAlign::Left)];
        let standing = self.standing(&entry.id);
        if !standing.is_empty() {
            said.push(kit.label(&standing, !current));
        }
        if self.phone {
            said.push(kit.label(&format!("{} \u{b7} {}", counts(stored), self.age(stored)), true));
            if !self.library.tags(at).is_empty() {
                said.push(self.tags(at, None));
            }
        }
        if !cards.is_empty() {
            let more = cards.len().saturating_sub(NAMED);
            let more = if more > 0 { format!(" and {more} more") } else { String::new() };
            let named = cards.iter().take(NAMED).map(String::as_str).collect::<Vec<_>>().join(", ");
            said.push(kit.label(&format!("With {named}{more}"), true));
        }
        Node::column(0, Bias::START, said)
    }

    fn age(&self, stored: &StoredDeck) -> String {
        library::ago(stored.entry.updated_at, self.library.read_at())
    }

    /// A deck's tags as words with `·` between them, the one kept to in medium; each a press where `id` says whose they are.
    fn tags(&self, at: usize, id: Option<&str>) -> Node {
        let kit = self.kit;
        let kept = self.library.tag.as_deref();
        let mut said = Vec::new();
        for (i, tag) in self.library.tags(at).iter().enumerate() {
            if i > 0 {
                said.push(kit.words(" \u{b7} ", false, true));
            }
            let chosen = kept == Some(tag.as_str());
            let role = if chosen { Role::TextMedium } else { Role::Text };
            let words = kit.nu_text(tag, role, kit.colors.ink, Some(1), TextAlign::Left);
            said.push(match id {
                Some(id) => {
                    let press = Press::new(format!("{TAG}{i}:{id}"));
                    words.pressing(press.caption(if chosen { "Clear" } else { "Filter" }))
                }
                None => words,
            });
        }
        Node::row(0, Bias::CENTER, said)
    }

    fn row(&self, at: usize, stored: &StoredDeck, cards: &[String]) -> Node {
        let (kit, grid) = (self.kit, tokens().grid);
        let id = stored.entry.id.as_str();
        let mut columns = vec![self.covers(stored), self.named(at, stored, cards).weighted(1.0, true)];
        let more = || {
            let style = ActionStyle { opens: true, ..ActionStyle::default() };
            kit.action("More", style).pressing(Press::new(format!("{MORE}{id}")))
        };
        if self.phone {
            columns.push(more());
        } else {
            columns.push(kit.words_line(&counts(stored), false, TextAlign::Left).outside(vec![self.wide(COUNTS)]));
            // A finger keeps to a tag from the line over the list; here they are words to it.
            let tags = self.tags(at, (!self.touch).then_some(id));
            let mut cell = vec![Node::stack((Bias::START, Bias::START), vec![tags]).with(Modifier::FillMaxWidth)];
            if self.touch {
                cell.push(more());
            } else if self.library.hovered.as_deref() == Some(id) {
                cell.push(self.actions(id));
            }
            columns.push(Node::stack((Bias::END, Bias::START), cell).weighted(1.0, true));
            let age = kit.words_line(&self.age(stored), false, TextAlign::Right);
            columns.push(age.outside(vec![self.wide(CHANGED)]));
        }
        let (margin, down) = (self.margin(), self.px(grid.unit * 2));
        let gap = if self.phone { self.px(12) } else { self.px(grid.gutter) };
        Node::row(gap, Bias::START, columns).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new(format!("{ROW}{id}")).caption("Open").with_menu()),
            Modifier::Padding(margin, down, margin, down),
        ])
    }

    /// Three places, so every name starts on one line. To a finger they open the deck like the rest of the row.
    fn covers(&self, stored: &StoredDeck) -> Node {
        let (wide, high) = (self.kit.px(COVER.0), self.kit.px(COVER.1));
        let most = if self.phone { 1 } else { deck_covers::MAX };
        let face = |card: &&Card| {
            faces::face(self.kit, &self.app.faces, Slot::Cover(card.id.0), card, wide, high, Shown::default())
        };
        let faces: Vec<Node> = self.faces(stored).iter().take(most).map(face).collect();
        let row = Node::row(self.px(tokens().grid.unit * 2), Bias::START, faces);
        let mut chain = vec![Modifier::Width(self.covers_wide())];
        if !self.touch {
            chain.push(Modifier::Press(Press::new(format!("{COVERS}{}", stored.entry.id)).caption("Covers")));
        }
        row.outside(chain)
    }

    /// The row's actions, over the end of its tags while the pointer is on it.
    fn actions(&self, id: &str) -> Node {
        let default = self.app.settings().default_deck_id.as_deref() == Some(id);
        let plain = ActionStyle::default();
        let (goes, opens) = (ActionStyle { goes: true, ..plain }, ActionStyle { opens: true, ..plain });
        let actions = [
            ("Open", OPEN, goes),
            ("Duplicate", COPY, plain),
            ("Export", EXPORT, opens),
            (if default { "Not default" } else { "Make default" }, DEFAULT, plain),
            ("Versions", VERSIONS, opens),
            ("Delete", DELETE, opens),
        ];
        let made = actions
            .map(|(words, name, style)| self.kit.action(words, style).pressing(Press::new(format!("{name}{id}"))));
        Node::row(0, Bias::START, made.into()).outside(vec![Modifier::Ground(Ground::Paper(self.kit.colors.paper))])
    }
}

/// `40 · 15 · 15`.
fn counts(stored: &StoredDeck) -> String {
    let deck = &stored.entry.deck;
    format!("{} \u{b7} {} \u{b7} {}", deck.main.len(), deck.extra.len(), deck.side.len())
}
