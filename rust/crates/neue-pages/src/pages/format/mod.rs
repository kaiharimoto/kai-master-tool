//! `04 Format` (`FormatPage.kt`): the webs of decks. A web is the field expected at an event: the decks to be faced, and the
//! person's own among them, marked, with notes about the room and each deck's share where it is known. A press on a tile
//! opens its deck on the builder, whose bar then steps through the web. A web goes out as one `.ydkw` and comes back in the
//! same way.

mod event;
mod matchups;

use neue_core::ai::questions::reading;
use neue_core::kotlin;
use neue_core::stored::generated::DeckWeb;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_store::decks::StoredDeck;
use skia_safe::textlayout::TextAlign;

use neue_core::input::back_chain::{BackFlags, Unwind};

use crate::cursor;
use crate::desk::{Input, Outcome};
use crate::faces::Slot;
use crate::field;
use crate::library;
use crate::menus::{Ask, From};
use crate::parts::{self, Writing, Wrote};
use crate::prep::Prep;
use crate::shell::{App, Bar, Claim, Confirm, Drawn, Field, Menu, Page, PageId, Room, Row};
use crate::siding_guide;
use crate::webs::{self, View, Webs};
use neue_kit::reader::{Is, What};

/// The webs' page.
#[derive(Default)]
pub(super) struct Format {
    /// The web's name or its notes, while one of them is written.
    writing: Option<Writing>,
    /// The deck whose tile the pointer is on.
    hovered: Option<String>,
    /// Which of the person's decks the matchups are read from the side of, and which the event is: the first of them as it is
    /// come to, and whoever that was from then on, for as long as the one web is looked at that way.
    own: Option<String>,
    read_as: Option<String>,
    /// The web that is of.
    of: Option<String>,
}

/// The page's own things to press.
const NEW: &str = "format:new";
const FIRST: &str = "format:first";
const OPEN: &str = "format:open";
const NAME: &str = "format:name";
const NOTES: &str = "format:notes";
const IMPORT: &str = "format:import";
const LIBRARY: &str = "format:library";
const EXPORT: &str = "format:export";
const DELETE: &str = "format:delete";
/// A web in the list, by its id; what its page shows, by its place; and a deck's tile with what stands on it, by its id.
const WEB: &str = "format:web:";
const VIEW: &str = "format:view:";
const TILE: &str = "format:tile:";
const MINE: &str = "format:mine:";
const MORE: &str = "format:more:";
/// The tiles' scrolling box.
const GRID: &str = "scroll:format";
/// The list of webs' own.
const LISTS: &str = "scroll:format:webs";

/// The shares offered for a deck, in percent of the field.
const SHARES: [i32; 9] = [5, 10, 15, 20, 25, 30, 35, 40, 50];

/// Sizes in dp: the list of webs, a row of it, a cover, and the least a tile is wide.
const LIST: f32 = 248.0;

/// The page's width, in dp, under which its webs stand over the one open, as on a phone.
const ONE_COLUMN: f32 = 460.0;
const LISTED: f32 = 36.0;
const COVER: (f32, f32) = (40.0, 58.0);
const TILE_LEAST: f32 = 208.0;
const PHONE_TILE_LEAST: f32 = 160.0;

const NOTES_SAY: &str = "Notes about the room: what is popular, what people side, what to expect.";

impl Page for Format {
    fn id(&self) -> PageId {
        PageId::Format
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let Some(webs) = app.held::<Webs>() else { return Node::space().with(Modifier::FillMaxSize) };
        Sheet { kit, app, webs, page: self, phone: parts::headed_under(kit, app, room, ONE_COLUMN) }.draw(room)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        if parts::headed(kit, app, room) {
            return Bar::Claim(Claim::default());
        }
        Bar::Claim(Claim { subject: Some(subject(app)), actions: actions(kit), ..Claim::default() })
    }

    fn open(&mut self, app: &mut App, _about: Option<&str>) {
        self.writing = None;
        self.hovered = None;
        self.of = None;
        app.with(|webs: &mut Webs, app| webs.reread(app));
        app.with(|prep: &mut Prep, _| prep.look_again());
        Self::event_read(app);
    }

    fn close(&mut self, app: &mut App) {
        self.writing = None;
        webs::keep_typed(app);
        self.hovered = None;
    }

    fn typing<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.writing.as_ref().map(|w| w.name.as_str())
    }

    fn many_lines(&self) -> bool {
        self.writing.as_ref().is_some_and(Writing::many_lines)
    }

    fn edits(&mut self, _app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        self.writing.as_ref().map(|w| w.field.text())
    }

    fn unwinds(&self, _app: &App, flags: &mut BackFlags) {
        flags.focus = self.writing.is_some();
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        if what == Unwind::Focus {
            self.writing = None;
            webs::keep_typed(app);
        }
    }

    fn rests(&mut self, _app: &mut App, drawn: &Drawn<'_>, at: (f32, f32)) -> bool {
        self.hover(tile_under(drawn, at)).redraw
    }

    fn settle(&mut self, app: &mut App, _drawn: &Drawn<'_>) -> bool {
        app.with(|webs: &mut Webs, app| {
            let moved = webs.follow(app);
            self.stand(webs);
            moved
        })
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, _time: i64) -> Outcome {
        match input {
            Input::Moved(x, y) => return self.hover(tile_under(drawn, (x, y))),
            Input::Left => return self.hover(None),
            Input::Pressed(..) if self.writing.take().is_some() => {
                webs::keep_typed(app);
                return Outcome::done();
            }
            _ => {}
        }
        let Some(writing) = &mut self.writing else { return Outcome::default() };
        match writing.takes(&input) {
            Wrote::Nothing => return Outcome::default(),
            Wrote::Moved => {}
            // Let go of, what was typed is kept at once.
            Wrote::Done => {
                self.writing = None;
                webs::keep_typed(app);
            }
            Wrote::Changed => {
                let (name, said) = (writing.name.clone(), writing.field.text().to_string());
                app.with(|webs: &mut Webs, app| {
                    let Some(web) = webs.selected().map(|w| w.id.clone()) else { return };
                    if name == NAME { webs.rename(app, &web, &said) } else { webs.set_notes(app, &web, &said) }
                });
            }
        }
        Outcome::done()
    }

    fn menu(&mut self, app: &mut App, _drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        let Some(id) = name.strip_prefix(TILE) else { return Outcome::default() };
        app.menu = tile_menu(app, id, at);
        Outcome::done()
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        self.writing = None;
        if let Some(id) = name.strip_prefix(matchups::OWN) {
            self.own = Some(id.to_string());
            return Outcome::done();
        }
        if let Some(id) = name.strip_prefix(event::AS) {
            self.read_as = Some(id.to_string());
            return Outcome::done();
        }
        let web = selected(app);
        match (name, &web) {
            (event::READ, _) => field::read_again(app),
            (NEW, _) => create(app, "New web"),
            (FIRST, _) => create(app, "Spring Regional"),
            (OPEN, _) => app.asked.push(Ask::Web { into: None, from: From::File }),
            (NAME, Some(web)) => self.writing = Some(Writing::new(NAME, &web.name, false)),
            (NOTES, Some(web)) => self.writing = Some(Writing::new(NOTES, &web.notes, true)),
            (IMPORT, Some(web)) if app.builder.form.touch() => {
                app.menu = Some(import_menu(&web.id, drawn.below(IMPORT)));
            }
            (IMPORT, Some(web)) => app.asked.push(Ask::Web { into: Some(web.id.clone()), from: From::File }),
            (LIBRARY, Some(web)) => app.menu = Some(library_menu(app, &web.id, drawn.below(LIBRARY))),
            (EXPORT, Some(web)) if app.shares => app.menu = Some(export_menu(&web.id, drawn.below(EXPORT))),
            (EXPORT, Some(web)) => export(app, &web.id, false),
            (DELETE, Some(web)) => ask_delete(app, web),
            (matchups::GUIDE, _) => {
                let own = app.held::<Webs>().and_then(|webs| matchups::own(webs, self.own.as_deref()));
                if let Some(me) = own {
                    siding_guide::deliver(app, &me, false);
                }
            }
            _ => return self.chose_one(app, drawn, name),
        }
        Outcome::done()
    }
}

impl Format {
    fn hover(&mut self, on: Option<String>) -> Outcome {
        let redraw = self.hovered != on;
        self.hovered = on;
        Outcome { redraw, ..Outcome::default() }
    }

    /// Whose side the web is read from now.
    fn stand(&mut self, webs: &Webs) {
        let web = webs.selected().map(|web| web.id.clone());
        if self.of != web {
            (self.own, self.read_as, self.of) = (None, None, web);
        }
        let first = matchups::own(webs, None);
        let stays =
            |on: bool, was: &mut Option<String>| *was = first.clone().filter(|_| on).map(|id| was.take().unwrap_or(id));
        stays(webs.view == View::Matchups, &mut self.own);
        stays(webs.view == View::Event, &mut self.read_as);
    }

    /// What the event is read from asked for, while it is what the page shows.
    fn event_read(app: &mut App) {
        if app.held::<Webs>().is_some_and(|webs| webs.view == View::Event) {
            field::load(app);
        }
    }

    /// A press on one of several: a web, a view, a tile or a matchup.
    fn chose_one(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        let of = |prefix: &str| name.strip_prefix(prefix);
        if let Some(id) = of(WEB) {
            app.with(|webs: &mut Webs, _| webs.select(id));
            app.scrolls.remove(GRID);
            app.scrolls.remove(matchups::SCROLL);
            app.scrolls.remove(event::SCROLL);
        } else if let Some(view) = of(VIEW).and_then(|at| at.parse::<usize>().ok()).and_then(|at| View::ALL.get(at)) {
            app.with(|webs: &mut Webs, _| webs.view = *view);
            Self::event_read(app);
        } else if let Some(id) = of(MINE) {
            turn_mine(app, id);
        } else if let Some(id) = of(MORE) {
            app.menu = tile_menu(app, id, drawn.below(name));
        } else if let Some(id) = of(TILE) {
            library::open_kept(app, id);
        } else if let Some(against) = of(event::SIDE) {
            app.with(|webs: &mut Webs, app| {
                let Some(me) = matchups::own(webs, self.read_as.as_deref()) else { return };
                webs.side(app, &me, Some(against));
            });
        } else if let Some(against) = of(matchups::SIDE) {
            app.with(|webs: &mut Webs, app| {
                let Some(me) = matchups::own(webs, self.own.as_deref()) else { return };
                webs.side(app, &me, Some(against));
            });
        } else {
            return Outcome::default();
        }
        Outcome::done()
    }
}

/// The deck whose tile is under a point.
fn tile_under(drawn: &Drawn<'_>, (x, y): (f32, f32)) -> Option<String> {
    drawn.placed.hit(TILE, x, y).and_then(|name| name.strip_prefix(TILE).map(String::from))
}

/// The web open on the page.
fn selected(app: &App) -> Option<DeckWeb> {
    app.held::<Webs>()?.selected().cloned()
}

// ---- what is done to a web -------------------------------------------------------------------------------------------

fn create(app: &mut App, name: &str) {
    app.with(|webs: &mut Webs, app| webs.create(app, name));
    // Its page opens under the keys.
    app.says(&format!("{name}, opened."));
}

/// What was done, or why it was not: said either way, and the library read again.
fn said(app: &mut App, done: Result<String, String>) {
    app.note_ended(done.map_err(|why| format!("The library could not be written: {why}")));
    library::reread(app);
}

fn turn_mine(app: &mut App, deck: &str) {
    app.with(|webs: &mut Webs, app| {
        let Some(web) = webs.selected() else { return };
        let (id, mine) = (web.id.clone(), web.entry(deck).is_some_and(|e| e.mine));
        webs.star(app, &id, deck, !mine);
    });
}

/// Import on a touch screen: a file, or a deck's code, into the web.
fn import_menu(web: &str, at: (f32, f32)) -> Menu {
    let ask = |key: &str, label: &str, from: From| {
        let into = Some(web.to_string());
        Row::new(key, label, move |app: &mut App| app.asked.push(Ask::Web { into: into.clone(), from }))
    };
    let rows = vec![
        ask("file", "A .ydk or .ydkx file", From::File),
        ask("camera", "Scan a QR code", From::Camera).hint("Camera").apart(true),
        ask("picture", "A picture of a QR code", From::Picture),
    ];
    Menu::new("webimport", at, rows)
}

/// The library's decks, a copy of each a press away.
fn library_menu(app: &App, web: &str, at: (f32, f32)) -> Menu {
    let line = |key: &str, words: &str| Row::new(key, words, |_: &mut App| {}).unless(true, "");
    let decks: Vec<&StoredDeck> = app.held::<Webs>().map(|w| w.loose().collect()).unwrap_or_default();
    if decks.is_empty() {
        return Menu::new("weblibrary", at, vec![line("none", "Your library has no decks yet")]);
    }
    let mut rows = vec![line("said", "A copy comes into the web; the library keeps its own")];
    rows.extend(decks.iter().enumerate().map(|(i, stored)| {
        let stored = library::as_it_stands(app, (*stored).clone());
        let (web, id, name) = (web.to_string(), stored.entry.id, stored.entry.name);
        Row::new(id.clone(), name.clone(), move |app: &mut App| {
            let done = app.with(|webs: &mut Webs, app| {
                let into = webs.library().by_id(Some(&web)).map(|w| w.name.clone()).unwrap_or_default();
                let changed = library::changed(app, &id);
                let said = library::with_changes(format!("Copied \u{201c}{name}\u{201d} into {into}"), changed);
                webs.add_from_library(app, &web, &id).map(|_| said)
            });
            said(app, done);
        })
        .hint(stored.entry.deck.main.len().to_string())
        .apart(i == 0)
    }));
    Menu::new("weblibrary", at, rows)
}

fn export_menu(web: &str, at: (f32, f32)) -> Menu {
    let row = |key: &str, label: &str, share: bool| {
        let web = web.to_string();
        Row::new(key, label, move |app: &mut App| export(app, &web, share))
    };
    let rows = vec![row("save", "Save the .ydkw file", false), row("share", "Share the .ydkw file\u{2026}", true)];
    Menu::new("webexport", at, rows)
}

/// The web as a `.ydkw`, kept where the person says or handed to the share sheet.
fn export(app: &mut App, web: &str, share: bool) {
    let Some(web) = app.held::<Webs>().and_then(|webs| webs.library().by_id(Some(web))).cloned() else { return };
    let name = format!("{}.ydkw", if kotlin::is_blank(&web.name) { "web" } else { &web.name });
    match app.with(|webs: &mut Webs, app| webs.file_text(app, &web)) {
        Ok(text) if share => app.asked.push(Ask::ShareFile { name, text }),
        Ok(text) => app.asked.push(Ask::Keep { name, text }),
        Err(why) => app.failed(format!("{name} could not be written: {why}")),
    }
}

/// The most of a name in a question: a web may be a friend's, and its names whatever its file says.
const NAME_MOST: usize = 160;

/// The question before a web goes, and every deck in it.
fn ask_delete(app: &mut App, web: &DeckWeb) {
    let (id, name) = (web.id.clone(), web.name.clone());
    let here = if app.builder.form.touch() { "device" } else { "computer" };
    app.open_dialog(Confirm {
        title: format!("Delete {}", reading::quote(&name, NAME_MOST)),
        words: format!(
            "The web and its {} decks will be removed from this {here}. Export it as a .ydkw first to keep a copy. This \
             cannot be undone.",
            web.entries.len()
        ) + crate::sync::deletes_too(app),
        does: "Delete the web".into(),
        width: 420.0,
        deed: std::rc::Rc::new(move |app: &mut App| {
            let done = app.with(|webs: &mut Webs, app| webs.delete(app, &id));
            said(app, done.map(|()| format!("Deleted \u{201c}{name}\u{201d}")));
        }),
    });
}

/// The question before a deck leaves its web, which is the only place it is.
pub(in crate::pages) fn ask_remove(app: &mut App, deck: &str) {
    let Some((web, name)) = app.held::<Webs>().and_then(|webs| {
        let web = webs.library().web_of(Some(deck))?;
        Some((web.clone(), webs.deck(deck)?.entry.name.clone()))
    }) else {
        return;
    };
    let id = deck.to_string();
    app.open_dialog(Confirm {
        title: format!("Remove {}", reading::quote(&name, NAME_MOST)),
        words: format!(
            "The deck leaves {} and is deleted: a web's decks are nowhere else. Copy it to your library first to \
             keep it. This cannot be undone.",
            reading::quote(&web.name, NAME_MOST)
        ) + crate::sync::deletes_too(app),
        does: "Remove the deck".into(),
        width: 420.0,
        deed: std::rc::Rc::new(move |app: &mut App| {
            let done = app.with(|webs: &mut Webs, app| webs.remove(app, &web.id, &id));
            said(app, done.map(|()| format!("Removed \u{201c}{name}\u{201d}")));
        }),
    });
}

/// Everything a deck of the web can do (`tileMenu`), for a right-click, a finger held on its tile, and More.
fn tile_menu(app: &App, deck: &str, at: (f32, f32)) -> Option<Menu> {
    let webs = app.held::<Webs>()?;
    let web = webs.selected()?;
    let entry = web.entry(deck)?.clone();
    let place = i32::try_from(web.position(deck)?).ok()?;
    let size = i32::try_from(web.entries.len()).ok()?;
    let does = |key: &str, words: &str, deed: fn(&mut App, &str)| {
        let deck = deck.to_string();
        Row::new(key, words, move |app: &mut App| deed(app, &deck))
    };
    let moved = |key: &str, words: &str, to: i32| {
        let (web, deck) = (web.id.clone(), deck.to_string());
        Row::new(key, words, move |app: &mut App| {
            app.with(|webs: &mut Webs, app| webs.move_to(app, &web, &deck, to));
        })
    };
    let share = {
        let deck = deck.to_string();
        Row::new("share", "Share of the field\u{2026}", move |app: &mut App| app.menu = share_menu(app, &deck, at))
            .hint(entry.share.map_or_else(|| "\u{2014}".to_string(), |s| format!("{s}%")))
    };
    let rows = vec![
        does("open", "Open in the builder", library::open_kept),
        does("side", "Side this deck", |app, deck| app.with(|webs: &mut Webs, app| webs.side(app, deck, None)))
            .hint("Matchups"),
        does("mine", if entry.mine { "Not one of mine" } else { "\u{2605} One of mine" }, turn_mine),
        share,
        moved("earlier", "Earlier in the web", place - 2).unless(place <= 1, "").apart(true),
        moved("later", "Later in the web", place).unless(place >= size, ""),
        does("copy", "Copy to my library", copy_out).apart(true),
        does("remove", "Remove from the web", ask_remove).apart(true),
    ];
    Some(Menu::new("tile", at, rows))
}

fn copy_out(app: &mut App, deck: &str) {
    let done = app.with(|webs: &mut Webs, app| {
        let stands = webs.deck(deck).map(|d| library::as_it_stands(app, d.clone()));
        let name = stands.map(|d| d.entry.name).unwrap_or_default();
        let changed = library::changed(app, deck);
        let said = library::with_changes(format!("\u{201c}{name}\u{201d} copied to your library"), changed);
        webs.copy_to_library(app, deck).map(|_| said)
    });
    said(app, done);
}

/// A deck's share of the field, where it was asked for.
fn share_menu(app: &App, deck: &str, at: (f32, f32)) -> Option<Menu> {
    let web = app.held::<Webs>()?.selected()?;
    let now = web.entry(deck)?.share;
    let row = |key: String, words: String, share: Option<i32>| {
        let (web, deck) = (web.id.clone(), deck.to_string());
        Row::new(key, words, move |app: &mut App| {
            app.with(|webs: &mut Webs, app| webs.share(app, &web, &deck, share));
        })
        .chosen(now == share)
    };
    let mut rows = vec![row("unknown".into(), "Unknown".into(), None)];
    rows.extend(SHARES.map(|s| row(s.to_string(), format!("{s}%"), Some(s))));
    Some(Menu::new("share", at, rows))
}

// ---- how it is drawn -------------------------------------------------------------------------------------------------

/// The web open, how many decks it has and how many are the person's; else how many webs there are.
fn subject(app: &App) -> String {
    let Some(webs) = app.held::<Webs>() else { return String::new() };
    match webs.selected() {
        Some(web) => {
            let decks = if web.entries.len() == 1 { "deck" } else { "decks" };
            format!("{} \u{b7} {} {decks} \u{b7} {} yours", web.name, web.entries.len(), web.mine().count())
        }
        None => format!("{} webs", webs.library().webs.len()),
    }
}

/// The page's own actions.
fn actions(kit: &Kit) -> Vec<Node> {
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    vec![
        kit.action("New web", ActionStyle::default()).pressing(Press::new(NEW)),
        kit.action("Open a .ydkw", opens).pressing(Press::new(OPEN)),
    ]
}

/// The page being drawn.
struct Sheet<'a> {
    kit: &'a Kit,
    app: &'a App,
    webs: &'a Webs,
    page: &'a Format,
    phone: bool,
}

impl Sheet<'_> {
    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    fn gutter(&self) -> i32 {
        self.px(if self.phone { 16.0 } else { 32.0 })
    }

    fn draw(&self, room: Room) -> Node {
        let mut above = Vec::new();
        if parts::headed(self.kit, self.app, room) {
            above.push(parts::head(self.kit, &subject(self.app), None, actions(self.kit)));
        }
        let Some(web) = self.webs.selected() else {
            let style = ActionStyle { primary: true, goes: true, ..ActionStyle::default() };
            let new = self.kit.action("New web", style).pressing(Press::new(FIRST));
            let line = "A web is the field you expect at an event: the decks you will face, and yours among them. Start \
                        one, then import the decks.";
            above.push(parts::empty(self.kit, "No webs yet.", line, Some(new)));
            return Node::column(0, Bias::START, above).with(Modifier::FillMaxSize);
        };
        let page = if self.phone {
            above.push(self.chips(web));
            self.web(web, room.width)
        } else {
            let list = self.px(LIST);
            let page = self.web(web, room.width - list).weighted(1.0, true);
            Node::row(0, Bias::START, vec![self.list(web), page]).with(Modifier::FillMaxSize)
        };
        if self.phone {
            // The whole page scrolls as one: its head, the webs and the notes alone are taller than a phone lying down (B81).
            above.push(page);
            return Node::column(0, Bias::START, above)
                .with(Modifier::FillMaxWidth)
                .outside(vec![
                    Modifier::FillMaxSize,
                    Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(GRID)),
                ])
                .named(GRID);
        }
        above.push(page.weighted(1.0, true));
        Node::column(0, Bias::START, above).with(Modifier::FillMaxSize)
    }

    /// A phone's webs, chips over the page and not a column beside it.
    fn chips(&self, open: &DeckWeb) -> Node {
        let (gap, across, down) = (self.px(6.0), self.px(16.0), self.px(10.0));
        let tags = self.webs.library().webs.iter().map(|w| {
            let count = w.entries.len().to_string();
            let press = Press::new(format!("{WEB}{}", w.id)).caption("Open");
            self.kit.tag(&w.name, w.id == open.id, Some(&count)).pressing(press)
        });
        Node::flow(gap, Along::Start, gap, tags.collect())
            .with(Modifier::FillMaxWidth)
            .with(Modifier::Padding(across, down, across, down))
    }

    /// The webs down the left, the open one marked.
    fn list(&self, open: &DeckWeb) -> Node {
        let (kit, unit) = (self.kit, self.px(8.0));
        let mut lines = vec![kit.section("Webs").with(Modifier::Padding(unit, 0, 0, unit))];
        lines.extend(self.webs.library().webs.iter().map(|w| {
            let on = w.id == open.id;
            let name = if kotlin::is_blank(&w.name) { "Untitled web" } else { &w.name };
            let role = if on { Role::TextMedium } else { Role::Text };
            let press = Press::new(format!("{WEB}{}", w.id));
            let row = vec![
                cursor::focus_mark(kit, on).outside(vec![Modifier::Padding(0, 0, unit, 0)]),
                kit.nu_text(name, role, kit.colors.ink, Some(1), TextAlign::Left).weighted(1.0, true),
                kit.label(&w.entries.len().to_string(), !on),
            ];
            let decks = if w.entries.len() == 1 { "deck" } else { "decks" };
            let said = Is::a(What::Choice).on(on).called(format!("{name}, {} {decks}", w.entries.len()));
            Node::row(0, Bias::CENTER, row)
                .with(Modifier::Is(Box::new(said)))
                .with(Modifier::FillMaxWidth)
                .with(Modifier::Height(self.px(LISTED)))
                .with(Modifier::Press(if on { press } else { press.caption("Open") }))
        }));
        let (across, down) = (self.px(16.0), self.px(20.0));
        Node::column(self.px(2.0), Bias::START, lines)
            .with(Modifier::Padding(across, down, across, down))
            .outside(vec![
                Modifier::Width(self.px(LIST)),
                Modifier::FillMaxHeight,
                // A web past the window's foot could not be opened (B82).
                Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(LISTS)),
            ])
            .named(LISTS)
    }

    /// The open web: its name and notes, what can be done to it, and what it shows, `width` pixels wide.
    fn web(&self, web: &DeckWeb, width: i32) -> Node {
        let gutter = self.gutter();
        let decks = self.webs.decks_of(web);
        let shown = match self.webs.view {
            View::Matchups => matchups::table(self, web, &decks, width),
            View::Event => event::view(self, web, &decks, width),
            View::Field if decks.is_empty() => {
                let line = "Import the decks you expect to face, or copy yours in from the library. Each is a deck of \
                            its own, editable in the builder.";
                parts::empty(self.kit, "No decks in this web yet.", line, None)
            }
            View::Field => {
                self.tiles(web, &decks, width - 2 * gutter).outside(vec![Modifier::Padding(gutter, 0, gutter, 0)])
            }
        };
        let above = vec![self.about(web, gutter), self.views(web, gutter)];
        if self.phone {
            let parts = above.into_iter().chain([shown]).collect();
            return Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth);
        }
        let parts = above.into_iter().chain([shown.weighted(1.0, true)]).collect();
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxSize)
    }

    /// The web's name, its actions and its notes.
    fn about(&self, web: &DeckWeb, gutter: i32) -> Node {
        let writing = self.page.writing.as_ref();
        let notes = parts::written(writing, NOTES, &web.notes);
        let down = self.px(16.0);
        Node::column(
            self.px(10.0),
            Bias::START,
            vec![self.name(web), self.about_actions(web), parts::notes(self.kit, self.app, NOTES, notes, NOTES_SAY)],
        )
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Padding(gutter, down, gutter, down))
    }

    /// The web's name, written where it stands.
    fn name(&self, web: &DeckWeb) -> Node {
        let (said, caret) = parts::written(self.page.writing.as_ref(), NAME, &web.name);
        let mut field = self.kit.typed_as(said, Role::Title, caret, None);
        let mut high = self.px(4.0) + (28.0 * self.kit.sp(Role::Title)).ceil() as i32;
        if self.kit.touch {
            // As high as a finger is given, the space under it with it (B1053).
            let least = self.px(44.0);
            field = Node::stack((Bias::START, Bias::CENTER), vec![field]).with(Modifier::HeightIn(least, INFINITY));
            high = high.max(self.px(4.0) + least);
        }
        field.outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(0, high),
            Modifier::Clip,
            Modifier::Press(Press::field(NAME).caption("Rename")),
            Modifier::Padding(0, 0, 0, self.px(4.0)),
            Modifier::Named(NAME.into()),
            Modifier::Editable(said.to_string()),
            Modifier::Silent,
        ])
    }

    fn about_actions(&self, web: &DeckWeb) -> Node {
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let bare = web.entries.is_empty();
        let does =
            |words: &str, name: &str, style: ActionStyle| self.kit.action(words, style).pressing(Press::new(name));
        let export = self
            .kit
            .action("Export .ydkw", ActionStyle { primary: true, disabled: bare, ..opens })
            .pressing(Press::new(EXPORT).unless(bare, Some("The web has no decks")));
        let gap = self.px(8.0);
        Node::flow(
            gap,
            Along::Start,
            gap,
            vec![
                does("Import deck", IMPORT, opens),
                does("Add from library", LIBRARY, opens),
                export,
                does("Delete web", DELETE, opens),
            ],
        )
    }

    /// What the web's page shows, and a line of what that is.
    fn views(&self, web: &DeckWeb, gutter: i32) -> Node {
        let kit = self.kit;
        let view = self.webs.view;
        let words = View::ALL.iter().enumerate().map(|(i, v)| {
            let on = *v == view;
            kit.chosen_word(v.title(), on, on).pressing(Press::new(format!("{VIEW}{i}")))
        });
        let mut line = vec![kit.across(0, words.collect())];
        if !self.phone {
            let said = match view {
                View::Matchups => "How each of your decks sides against the field.".to_string(),
                View::Event => {
                    "Where the event is won or lost: your match win against each deck, and what each costs you.".into()
                }
                View::Field if web.total_share() > 0 => {
                    format!("Shares written down add up to {}%.", web.total_share())
                }
                View::Field => "Star the decks you play; click one to open it in the builder.".into(),
            };
            line.push(kit.words(&said, false, true));
        }
        // The line goes under the views where there is no room beside them: squeezed there, it ran down a letter at a time.
        Node::flow(self.px(10.0), Along::Start, 0, line).with(Modifier::FillMaxWidth).with(Modifier::Padding(
            gutter,
            0,
            gutter,
            self.px(8.0),
        ))
    }

    /// The web's decks as tiles, `width` pixels of them across.
    fn tiles(&self, web: &DeckWeb, decks: &[&StoredDeck], width: i32) -> Node {
        let between = self.px(10.0);
        let least = self.px(if self.phone { PHONE_TILE_LEAST } else { TILE_LEAST });
        let wide = if self.phone {
            // A page's own rows share it alike, where a list's columns give the pixels over to the first.
            let n = ((width + between) / (least + between)).max(1);
            parts::shares(width - between * (n - 1), n)
        } else {
            parts::columns(width, least, between)
        };
        let rows = decks.chunks(wide.len()).map(|decks| {
            let cells =
                decks.iter().zip(&wide).map(|(deck, w)| self.tile(web, deck).outside(vec![Modifier::Width(*w)]));
            Node::row(between, Bias::START, cells.collect())
        });
        let rows = Node::column(between, Bias::START, rows.collect()).with(Modifier::FillMaxWidth);
        if self.phone {
            return rows;
        }
        rows.outside(vec![Modifier::VerticalScrolled(self.px(30.0), self.app.scrolled(GRID))]).named(GRID)
    }

    /// A deck of the field: its faces, whether it is the person's, its name, its counts and its share.
    fn tile(&self, web: &DeckWeb, stored: &StoredDeck) -> Node {
        let (kit, unit) = (self.kit, self.px(8.0));
        let (id, deck) = (stored.entry.id.as_str(), &stored.entry.deck);
        let (mine, share) = web.entry(id).map_or((false, None), |e| (e.mine, e.share));
        let current = self.app.builder.deck_id.as_deref() == Some(id);
        let mut faces: Vec<Node> = parts::known_by(self.app, stored)
            .into_iter()
            .map(|card| parts::small(kit, self.app, Slot::Tile(card.id.0), card, COVER))
            .collect();
        if faces.is_empty() {
            // Their room stays, so the tiles' names stand on one line.
            faces.push(Node::space().with(Modifier::Width(self.px(COVER.0))).with(Modifier::Height(self.px(COVER.1))));
        }
        let name = stored.entry.name.as_str();
        let turn = Press::new(format!("{MINE}{id}")).told(format!("Mine, {name}")).caption(if mine {
            "Turn off"
        } else {
            "Turn on"
        });
        let mut side = vec![kit.toggle(mine, "Mine", true).pressing(turn)];
        side.extend(share.map(|s| kit.label(&format!("{s}%"), false)));
        let top = vec![
            Node::row(self.px(3.0), Bias::START, faces),
            Node::space().weighted(1.0, true),
            Node::column(self.px(6.0), Bias::END, side),
        ];
        let mut named = Vec::new();
        if current {
            named.push(cursor::focus_mark(kit, true).outside(vec![Modifier::Padding(0, 0, unit, 0)]));
        }
        named.push(kit.nu_text(&stored.entry.name, Role::TextMedium, kit.colors.ink, Some(2), TextAlign::Left));
        let on = if current { " \u{b7} on the builder" } else { "" };
        let counts = format!("{} \u{b7} {} \u{b7} {}{on}", deck.main.len(), deck.extra.len(), deck.side.len());
        // Its name first: what stands on its faces is not what it is called.
        let part = share.map(|s| format!(", {s}%")).unwrap_or_default();
        let called = format!(
            "{name}{part}, main {}, extra {}, side {}{}",
            deck.main.len(),
            deck.extra.len(),
            deck.side.len(),
            if current { ", on the builder" } else { "" }
        );
        let words =
            vec![Node::row(0, Bias::CENTER, named), kit.label(&counts, self.page.hovered.as_deref() != Some(id))];
        let mut lines = vec![
            Node::row(0, Bias::START, top).with(Modifier::FillMaxWidth),
            Node::column(self.px(3.0), Bias::START, words),
        ];
        if self.app.builder.form.touch() {
            let press = Press::new(format!("{MORE}{id}")).told(format!("More for {name}"));
            lines.push(kit.action("More", ActionStyle::default()).pressing(press));
        }
        Node::column(unit, Bias::START, lines).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Named(format!("{TILE}{id}")),
            Modifier::Press(Press::new(format!("{TILE}{id}")).told(called).caption("Open").with_menu()),
            Modifier::Padding(0, unit, 0, unit),
        ])
    }
}
