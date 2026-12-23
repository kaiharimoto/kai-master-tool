//! The builder (`BuilderPage.kt`, `BuilderBar.kt`) as the window's first page: what [`crate::builder`] draws and
//! [`crate::desk`] does, through the seam, and its part of the bar.

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use crate::art_crop::ArtCrop;
use crate::builder::{self, Arrangement};
use crate::deck_files::{self, Which};
use crate::desk::{Input, Outcome, View};
use crate::inspector::{ART_BACK, ART_ON, ART_OWN, ART_REMOVE};
use crate::legality::{self, Legality, STANDING};
use crate::menus::{self, Ask, IMPORT, MORE};
use crate::pages::decks::open_deck;
use crate::parts::{Writing, Wrote};
use crate::rules;
use crate::shell::{App, Bar, Drawn, Menu, More, Page, PageId, Room, Row, keys};
use crate::webs::{self, Asked, Webs};
use crate::{inspector, library, own_art, shot};

/// The builder. Its state is the app's own ([`App::builder`], [`App::desk`]), which every page may read.
#[derive(Default)]
pub(super) struct Builder {
    /// The deck's name while it is being written.
    naming: Option<Writing>,
}

/// The deck's name in the bar.
const NAME: &str = "action:name";
/// What a deck is called until it is given a name.
const UNNAMED: &str = "Untitled Deck";

impl Builder {
    /// The name as it is written so far, given to the deck.
    fn named(&self, app: &mut App) {
        let Some(writing) = &self.naming else { return };
        let written = writing.field.text();
        app.builder.rename(if kotlin::is_blank(written) { UNNAMED } else { written });
    }
}

/// What the bar's other actions are called.
const GUIDE: &str = "action:guide";
const UNDO: &str = "action:undo";
const REDO: &str = "action:redo";
const HISTORY: &str = "action:history";
const PLAYED: &str = "action:play";
const EXPORT: &str = "action:export";
const PICTURE: &str = "action:picture";
const AUTO: &str = "action:auto-save";
const SAVE: &str = "action:save";
const DECKS: &str = "action:decks";
const WEB: &str = "action:web";
const WEB_BEFORE: &str = "action:web-previous";
const WEB_AFTER: &str = "action:web-next";

/// The builder's part of the bar has every action from this many dp up, and the fewest below this many.
const FULL: f32 = 900.0;
const LEAST: f32 = 540.0;
/// A phone's bar has Undo and Redo of its own from this many dp up.
const PHONE_UNDO: f32 = 316.0;

impl Page for Builder {
    fn id(&self) -> PageId {
        PageId::Builder
    }

    /// Turned to for Legality (`afterStart`), that is open over it.
    fn open(&mut self, app: &mut App, about: Option<&str>) {
        if about == Some(legality::TITLE) {
            Legality::open(app);
        }
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        builder::body(&plain(kit), &app.builder, &app.faces, (room.width, room.height))
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        Bar::Own {
            // The deck's name stands on the deck's own edge (NEUE-UI §7).
            edge: Some(room.left + app.builder.frame().map_or(0, |frame| frame.deck_left + frame.inset)),
            before: Some(decks(kit)),
            items: Box::new(move |room| bar(kit, app, self.naming.as_ref(), room)),
            switches: true,
        }
    }

    fn phone_bar(&self, kit: &Kit, app: &App, room: f32) -> Option<Node> {
        Some(phone_bar(kit, app, self.naming.as_ref(), room / kit.text_scale.max(1.0)))
    }

    fn count(&self, app: &App) -> Option<String> {
        Some(app.builder.deck.main.len().to_string())
    }

    fn more(&self, app: &App, at: (f32, f32)) -> More {
        let state = &app.builder;
        let [undo, redo] = menus::undo_redo(app);
        let out = state.groups_on;
        let groups = Row::new("groups", if out { "Hide the groups" } else { "Groups" }, |app: &mut App| {
            app.run(DeskAction::ToggleKeys);
        })
        .hint("The deck in pieces");
        let sets = Row::new("sets", "Sets of groups\u{2026}", |app: &mut App| {
            app.missing("\u{201c}Sets of groups\u{201d}");
        })
        .hint(state.groups.sets.current().name.clone());
        let then = vec![groups, sets, menus::history(app, at), menus::played(app, at), menus::legality(app)];
        More { first: vec![undo, redo], apart: false, then, last: web_steps(app) }
    }

    fn over(&self, kit: &Kit, app: &App, _window: (i32, i32)) -> Vec<Node> {
        builder::carried(&plain(kit), &app.builder, &app.faces).into_iter().collect()
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        self.naming = None;
        match name {
            NAME => {
                app.builder.let_go_of_search();
                // A name of its own is written over the one every deck begins with.
                let now = Some(app.builder.name.as_str()).filter(|name| *name != UNNAMED).unwrap_or_default();
                self.naming = Some(Writing::new(NAME, now, false));
            }
            builder::SEARCH => app.builder.search_focused = true,
            builder::CLEAR => {
                app.builder.search_focused = true;
                app.builder.search_for(String::new());
            }
            STANDING => app.run(DeskAction::Issues),
            GUIDE => app.missing("The player\u{2019}s guide"),
            UNDO => app.run(DeskAction::Undo),
            REDO => app.run(DeskAction::Redo),
            HISTORY => app.menu = Some(menus::history_menu(app, drawn.below(HISTORY))),
            PLAYED => app.menu = Some(menus::play_menu(app, drawn.under_choice(PLAYED), false)),
            IMPORT if app.builder.form.touch() => app.menu = Some(menus::import_menu(drawn.below(IMPORT))),
            IMPORT => app.menu = Some(menus::desk_import_menu(drawn.below(IMPORT))),
            EXPORT => app.run(DeskAction::Export),
            PICTURE => app.run(DeskAction::Screenshot),
            AUTO => app.update_settings(|s| s.auto_save_on = !s.auto_save_on),
            SAVE => app.run(DeskAction::Save),
            DECKS => app.menu = Some(decks_menu(app, drawn.below(DECKS))),
            WEB => app.menu = web_menu(app, drawn.below(WEB)),
            WEB_BEFORE => step_web(app, -1),
            WEB_AFTER => step_web(app, 1),
            MORE => {
                let least = drawn.placed.press_at(UNDO).is_none();
                let mut more = menus::builder_more(app, drawn.below(MORE), least);
                if drawn.placed.press_at(DECKS).is_none() {
                    more.rows.insert(0, decks_row(more.at));
                }
                app.menu = Some(more);
            }
            ART_BACK | ART_ON | ART_REMOVE | ART_OWN => {
                let Some(card) = app.builder.inspected().cloned() else { return Outcome::default() };
                match name {
                    ART_BACK => own_art::step(app, &card, -1),
                    ART_ON => own_art::step(app, &card, 1),
                    ART_REMOVE => own_art::ask_remove(app, &card),
                    _ => ArtCrop::open(app, &card, None),
                }
            }
            name if inspector::stepped(&mut app.builder, name) => {
                return Outcome { edited: true, ..Outcome::done() };
            }
            _ => return Outcome::default(),
        }
        Outcome::done()
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        if let Some(writing) = &mut self.naming {
            match writing.takes(&input) {
                Wrote::Nothing if matches!(input, Input::Pressed(..) | Input::Finger(_)) => self.naming = None,
                // Every other key is a letter on its way, never the page's.
                Wrote::Nothing if matches!(input, Input::Key(..) | Input::Again(..) | Input::Typed(_)) => {
                    return Outcome::default();
                }
                Wrote::Nothing => {}
                Wrote::Moved => return Outcome::done(),
                Wrote::Changed => {
                    self.named(app);
                    return Outcome { edited: true, ..Outcome::done() };
                }
                Wrote::Done => {
                    self.naming = None;
                    return Outcome::done();
                }
            }
        }
        let Some(frame) = app.builder.frame() else { return Outcome::default() };
        app.desk.dispatch(&mut app.builder, &View { page: drawn.placed, frame: &frame }, input, time)
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let Some(frame) = app.builder.frame() else { return false };
        app.desk.settle(&mut app.builder, &View { page: drawn.placed, frame: &frame })
    }

    fn wakes(&self, app: &App) -> Option<i64> {
        app.desk.wakes()
    }

    fn field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        let naming = self.naming.as_ref().map(|writing| writing.field.text());
        naming.or_else(|| app.builder.search_focused.then_some(app.builder.query.as_str()))
    }

    fn scope(&self, app: &App, context: &mut DeskContext) {
        context.search_focused = app.builder.search_focused;
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        flags.focus = app.builder.search_focused || self.naming.is_some();
        flags.selection = app.builder.selection.is_some();
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        match what {
            Unwind::Focus => {
                self.naming = None;
                app.builder.let_go_of_search();
            }
            Unwind::Selection => app.builder.selection = None,
            _ => {}
        }
    }

    fn run(&mut self, app: &mut App, drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        match action {
            DeskAction::NewDeck => {
                super::decks::begin_another(app);
                return Outcome::done();
            }
            DeskAction::Import => {
                app.asked.push(Ask::ImportFile);
                app.go(PageId::Builder, None);
                return Outcome::done();
            }
            DeskAction::Export => {
                // From the keys it stands where Export does, or where More does while Export is in it (`exportAnchor`).
                let from = [EXPORT, MORE].into_iter().find(|name| drawn.placed.press_at(name).is_some());
                let at = drawn.below(from.unwrap_or(EXPORT));
                app.menu = Some(deck_files::export_menu(app, &Which::Builder, &Which::Builder, at));
                return Outcome::done();
            }
            DeskAction::Issues => {
                let open = app.top_dialog().is_some_and(|dialog| dialog.title(app) == legality::TITLE);
                if open {
                    app.close_dialog();
                } else {
                    Legality::open(app);
                }
                return Outcome::done();
            }
            DeskAction::NextArt | DeskAction::PreviousArt => {
                if let Some(card) = app.builder.inspected().cloned() {
                    own_art::step(app, &card, if action == DeskAction::NextArt { 1 } else { -1 });
                }
                return Outcome::done();
            }
            DeskAction::Screenshot => {
                shot::take(app);
                return Outcome::done();
            }
            DeskAction::WebPrevious | DeskAction::WebNext => {
                step_web(app, if action == DeskAction::WebNext { 1 } else { -1 });
                return Outcome::done();
            }
            // The search is the builder's wherever it is asked for.
            DeskAction::FocusSearch => app.go(PageId::Builder, None),
            _ => {}
        }
        let Some(frame) = app.builder.frame() else { return Outcome::default() };
        let view = View { page: drawn.placed, frame: &frame };
        let mut outcome = Outcome::done();
        app.desk.run(&mut app.builder, &view, action, &mut outcome);
        if action == DeskAction::GroupArrangement {
            let words = match app.builder.prefs.arrangement {
                Arrangement::AsIs => "as is",
                Arrangement::Fitted => "fitted",
                Arrangement::Separate => "separate",
            };
            app.note(format!("Groups {words}"));
        }
        outcome
    }
}

/// The kit the page itself is drawn with: a mouse's lines, at one size of words, as it was proved (`docs/rust/R3.md`). What
/// a finger's page is, and a tablet's larger words, come with the builder's own slice (R7.2).
fn plain(kit: &Kit) -> Kit {
    kit.clone().for_touch(false).with_text(1.0)
}

/// An action called `name`, and what a pointer hears of it.
fn action(kit: &Kit, words: &str, style: ActionStyle, press: Press) -> Node {
    kit.action(words, style).pressing(press)
}

/// The player's guide, for a deck that has been saved (`GuideAction`).
fn guide(kit: &Kit, app: &App) -> Node {
    let state = &app.builder;
    let tip = if state.deck_id.is_some() {
        format!("Open the player\u{2019}s guide for {}", state.name)
    } else {
        "Save the deck first to open its guide".to_string()
    };
    action(kit, "Guide", ActionStyle::default(), Press::new(GUIDE).tip(&tip, None))
}

/// How many of the decks last changed the bar's Decks offers. The rest are the page's, which can also find one by a word.
const LATELY: usize = 8;

/// The person's decks, one press from the one on the builder. Kotlin's builder has no way to them but the index
/// (`docs/improve/your-decks.md`).
fn decks(kit: &Kit) -> Node {
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    action(kit, "Decks", opens, Press::new(DECKS).tip("Your decks: open another, or begin a new one", None))
}

/// The same in a narrow bar's More, opening `at` the same place.
fn decks_row(at: (f32, f32)) -> Row {
    Row::new("decks", "Decks\u{2026}", move |app: &mut App| app.menu = Some(decks_menu(app, at))).hint("Open another")
}

/// The decks last changed, each opened as the Decks page opens it with the builder left where it is; then a new one, and
/// all of them on their page. A web's decks are its own switch's.
fn decks_menu(app: &mut App, at: (f32, f32)) -> Menu {
    let (all, now) = library::lately(app);
    let on = app.builder.deck_id.as_deref();
    let mut rows: Vec<Row> = all
        .iter()
        .take(LATELY)
        .map(|(id, name, at)| {
            let opens = id.clone();
            Row::new(format!("deck-{id}"), library::named(name), move |app: &mut App| open_deck(app, &opens))
                .hint(library::ago(*at, now, app.zone))
                .chosen(on == Some(id.as_str()))
        })
        .collect();
    let new = Row::new("new", "New deck", super::decks::begin_another).apart(!rows.is_empty());
    rows.push(match keys(DeskAction::NewDeck) {
        Some(key) => new.hint(key),
        None => new,
    });
    let every =
        if all.len() > LATELY { format!("All {} decks \u{2192}", all.len()) } else { "All decks \u{2192}".into() };
    let every = Row::new("all", every, |app: &mut App| app.go(PageId::Decks, None));
    rows.push(match keys(DeskAction::GoDecks) {
        Some(key) => every.hint(key),
        None => every,
    });
    Menu::new("decks", at, rows)
}

/// The deck so many along in the web of the deck on the builder (`stepWeb`); nothing for a deck in none, or alone in it.
pub(super) fn step_web(app: &mut App, step: i32) {
    let next = webs::on_builder(app).and_then(|(web, id)| web.neighbour(id, step)).map(String::from);
    if let Some(next) = next {
        library::open_kept(app, &next);
    }
}

/// A phone's switcher: a row each way through the web.
fn web_steps(app: &App) -> Vec<Row> {
    let Some((web, id)) = webs::on_builder(app).filter(|(web, _)| web.entries.len() > 1) else { return Vec::new() };
    let place = format!("{}/{}", web.position(id).unwrap_or(1), web.entries.len());
    let step = |key: &str, words: &str, by: i32| {
        Row::new(key, format!("{words} deck in {}", web.name), move |app: &mut App| step_web(app, by))
    };
    vec![step("web-previous", "Previous", -1).hint(place), step("web-next", "Next", 1)]
}

/// The decks of the web, to open one, and the way to its matchups and to its page (`WebSwitch`).
fn web_menu(app: &mut App, at: (f32, f32)) -> Option<Menu> {
    app.with(|webs: &mut Webs, app| webs.follow(app));
    let (web, on) = webs::on_builder(app)?;
    let webs = app.held::<Webs>()?;
    let mut rows: Vec<Row> = web
        .entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let name = webs.deck(&entry.deck_id).map_or("\u{2026}", |d| d.entry.name.as_str());
            let yours = if entry.mine { " \u{b7} yours" } else { "" };
            let id = entry.deck_id.clone();
            Row::new(id.clone(), format!("{name}{yours}"), move |app: &mut App| library::open_kept(app, &id))
                .hint((i + 1).to_string())
                .chosen(entry.deck_id == on)
        })
        .collect();
    let (on, web) = (on.to_string(), web.id.clone());
    rows.push(
        Row::new("side", "Side this deck", move |app: &mut App| {
            app.with(|webs: &mut Webs, app| webs.side(app, &on, None));
        })
        .hint("Matchups")
        .apart(true),
    );
    rows.push(Row::new("format", "Open the web in Format", move |app: &mut App| {
        app.with(|webs: &mut Webs, _| {
            webs.select(&web);
            webs.asked = Asked::default();
        });
        app.go(PageId::Format, None);
    }));
    Some(Menu::new("web", at, rows))
}

/// The web of the deck on the builder (`WebSwitch`): its name and where the deck stands in it, which opens its decks, and
/// the deck before and the one after. A deck in no web has none.
fn web_switch(kit: &Kit, app: &App, compact: bool) -> Vec<Node> {
    let Some((web, id)) = webs::on_builder(app) else { return Vec::new() };
    let name = if neue_core::kotlin::is_blank(&web.name) { "Web" } else { &web.name };
    let (at, size) = (web.position(id).unwrap_or(1), web.entries.len());
    let words = if compact { "Web".to_string() } else { format!("{name} \u{b7} {at}/{size}") };
    let key = |does| keys(does).unwrap_or_default();
    let tip = format!(
        "{}: every deck of the web. {} and {} step through them",
        web.name,
        key(DeskAction::WebPrevious),
        key(DeskAction::WebNext)
    );
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    let switch = action(kit, &words, opens, Press::new(WEB).tip(&tip, None));
    let mut out = vec![switch.outside(vec![Modifier::WidthIn(0, kit.px(112.0))])];
    if !compact {
        let alone = size < 2;
        let glyph = |glyph: &str, name: &str, label: &str, tip: &str, does: DeskAction| {
            let press = Press::labelled(name, label)
                .tip(tip, keys(does).as_deref())
                .unless(alone, Some("The only deck in the web"));
            kit.glyph(glyph, alone, false).pressing(press)
        };
        out.push(glyph("\u{2039}", WEB_BEFORE, "Previous deck", "Previous deck in the web", DeskAction::WebPrevious));
        out.push(glyph("\u{203a}", WEB_AFTER, "Next deck", "Next deck in the web", DeskAction::WebNext));
    }
    out
}

/// Undo and Redo (`UndoRedo`).
fn undo_redo(kit: &Kit, app: &App) -> [Node; 2] {
    let history = &app.builder.history;
    [
        (UNDO, "Undo", DeskAction::Undo, !history.can_undo(), "Nothing to undo"),
        (REDO, "Redo", DeskAction::Redo, !history.can_redo(), "Nothing to redo"),
    ]
    .map(|(name, words, does, off, reason)| {
        let press = Press::new(name).tip(words, keys(does).as_deref()).unless(off, Some(reason));
        action(kit, words, ActionStyle { disabled: off, ..ActionStyle::default() }, press)
    })
}

/// The deck's name where it stands, editable, `hugged` pixels wide where it is given a width.
fn name(kit: &Kit, app: &App, naming: Option<&Writing>, hugged: Option<i32>) -> Node {
    let state = &app.builder;
    let title = match naming.map(|writing| &writing.field) {
        Some(field) => kit.typed_as(field.text(), Role::Title, Some(field.caret()), field.marking()),
        None => kit.title(&state.name, false),
    };
    let named = Node::stack((Bias::START, Bias::START), vec![title.with(Modifier::Silent)]);
    let named = match hugged {
        Some(width) => named.with(Modifier::Width(width)),
        None => named.with(Modifier::FillMaxWidth),
    };
    named.with(Modifier::Editable(state.name.clone())).pressing(Press::field(NAME).caption("Name the deck"))
}

/// The builder's part of the bar (`BuilderBar`), `room` dp wide: everything at 900 and up, the least below 540.
fn bar(kit: &Kit, app: &App, naming: Option<&Writing>, room: f32) -> Node {
    let state = &app.builder;
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    let tools = room / kit.text_scale.max(1.0);
    let (full, least) = (tools >= FULL, tools < LEAST);
    // The deck's name: the page's title, editable where it stands, as wide as the name and room for the caret.
    let hugged = (kit.width_of(if state.name.is_empty() { " " } else { &state.name }, Role::Title) + px(4))
        .clamp(px(48), px(560));
    let mut named = vec![name(kit, app, naming, Some(hugged)).weighted(1.0, false)];
    if !least {
        named.push(legality::standing(kit, state, keys(DeskAction::Issues).as_deref()));
    }
    let mut items = web_switch(kit, app, least);
    items.push(Node::row(px(grid.gutter), Bias::CENTER, named).weighted(1.0, true));
    items.push(guide(kit, app));
    if !least {
        let mut history = Vec::from(undo_redo(kit, app));
        if full {
            let off = !menus::changed(app);
            let press = Press::new(HISTORY)
                .tip("History: every change, and a click goes back to it", None)
                .unless(off, Some("Nothing changed yet"));
            history.push(action(kit, "History", ActionStyle { disabled: off, ..ActionStyle::default() }, press));
        }
        items.push(Node::row(0, Bias::CENTER, history));
        items.push(kit.choice_menu(rules::played(app).label()).outside(vec![
            Modifier::WidthIn(px(48), INFINITY),
            Modifier::Describes("format".into()),
            Modifier::Press(Press::new(PLAYED).caption("Choose the format")),
        ]));
    }
    if full {
        let touch = state.form.touch();
        let tool = |words: &str, name: &str, tip: &str, does: DeskAction| {
            action(kit, words, ActionStyle::default(), Press::new(name).tip(tip, keys(does).as_deref()))
        };
        // On a touch screen Import is a menu (`importMenu`).
        let import = if touch {
            "Import a .ydk or .ydkx, or scan a deck's QR code"
        } else {
            "Open a deck file, or paste a code or a list"
        };
        let export = "Export: a .ydk or .ydkx file, a YDKe code or a text list to paste, or a QR code to scan";
        let mut tools = vec![
            tool("Import", IMPORT, import, DeskAction::Import),
            tool("Export", EXPORT, export, DeskAction::Export),
        ];
        // A tablet has no picture of the deck yet (`NEUE.md` §1b, 1.3.2).
        if !touch {
            let tip = "A picture of the deck, without the window around it";
            tools.push(tool("Picture", PICTURE, tip, DeskAction::Screenshot));
        }
        items.push(Node::row(0, Bias::CENTER, tools));
    }
    if !least {
        let mut saving = Vec::new();
        if full {
            let on = state.prefs.auto_save;
            let (tip, caption) = if on {
                ("Auto save: on. Every change is saved a moment after it is made. Click to turn off", "Turn off")
            } else {
                ("Auto save: off. Click to save every change by itself", "Turn on")
            };
            saving.push(kit.toggle(on, "Auto save", true).pressing(Press::new(AUTO).caption(caption).tip(tip, None)));
            // Unlike neighbours a finger could take one for the other stand apart.
            if state.form.touch() {
                saving.push(Node::space().with(Modifier::Width(px(12))));
            }
        }
        saving.push(save(kit, app));
        items.push(Node::row(0, Bias::CENTER, saving));
    }
    if !full {
        let more = ActionStyle { opens: true, ..ActionStyle::default() };
        items.push(action(kit, "More", more, Press::new(MORE)));
    }
    Node::row(px(grid.gutter), Bias::CENTER, items).with(Modifier::FillMaxWidth)
}

/// Save, or that it is saved (`SaveAction`).
fn save(kit: &Kit, app: &App) -> Node {
    let state = &app.builder;
    let off = !state.dirty && state.prefs.auto_save;
    let words = if off { "Saved" } else { "Save" };
    let tip = if state.dirty { "Save the deck" } else { "Saved" };
    let press = Press::new(SAVE).tip(tip, keys(DeskAction::Save).as_deref()).unless(off, Some("Saved"));
    action(kit, words, ActionStyle { primary: state.dirty, disabled: off, ..ActionStyle::default() }, press)
}

/// The builder's part of a phone's bar (`PhoneBar`), `room` dp wide: the deck's name over its standing, Guide, and Undo and
/// Redo where they fit; they are also at the start of More.
fn phone_bar(kit: &Kit, app: &App, naming: Option<&Writing>, room: f32) -> Node {
    let grid = tokens().grid;
    let state = &app.builder;
    let small = match naming {
        Some(writing) => kit.typed_as(writing.field.text(), Role::TextMedium, Some(writing.field.caret()), None),
        None => {
            kit.nu_text(&state.name, Role::TextMedium, kit.colors.ink, Some(1), skia_safe::textlayout::TextAlign::Left)
        }
    };
    let named = Node::stack((Bias::START, Bias::START), vec![small.with(Modifier::Silent)])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Editable(state.name.clone()))
        .pressing(Press::field(NAME).caption("Name the deck"));
    let under = if app.syncing { kit.label("Sync", true) } else { legality::standing(kit, state, None) };
    let mut items = vec![Node::column(0, Bias::START, vec![named, under]).weighted(1.0, true), guide(kit, app)];
    if room >= PHONE_UNDO {
        items.push(Node::row(0, Bias::CENTER, Vec::from(undo_redo(kit, app))));
    }
    Node::row(kit.px(grid.phone_gutter as f32), Bias::CENTER, items)
}
