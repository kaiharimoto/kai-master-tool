//! The builder (`BuilderPage.kt`, `BuilderBar.kt`) as the window's first page: what [`crate::builder`] draws and
//! [`crate::desk`] does, through the seam, and its part of the bar.

use std::borrow::Cow;

use crate::effects::asks;
use neue_core::deck::group_drafts::GroupDraft;
use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::layout::pane_budget::{Holds, Panes};
use neue_core::model::deck::DeckSection;
use neue_core::model::unknown_card;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::reader::{Is, What};
use neue_kit::tokens::tokens;

use crate::ai;
use crate::builder::{
    self, Arrangement, BuilderState, CARD_SCROLL, FILTER, FILTERS_SCROLL, GROUPS_SCROLL, HEAD_SCROLL, HEADER_SCROLL,
    SEARCH, Scrolled, Selection, TARGET, section_word,
};
use crate::deck_files::{self, Which};
use crate::desk::{Input, Outcome, View};
use crate::inspector::{self, INSPECT};
use crate::legality::{self, Legality, STANDING};
use crate::menus::{self, Ask, IMPORT, MORE};
use crate::pages::duel;
use crate::parts::{self, Writing, Wrote};
use crate::questions::{self, QUESTION};
use crate::sets::{self, SETS};
use crate::shell::{App, Bar, Drawn, Field, Menu, More, Page, PageId, Room, Row, keys};
use crate::webs::{self, Webs};
use crate::{drafting, library, lists, own_art, panel, panes, reader, rules, shot, slides, studio, viewer};

/// The builder. Its state is the app's own ([`App::builder`], [`App::desk`]), which every page may read.
#[derive(Default)]
pub(super) struct Builder {
    /// The deck's name, while it is being typed.
    writing: Option<Writing>,
    /// Whether a group was being drawn up when the page was last looked at.
    drawing: bool,
    /// The search's words, how often it was asked for, whether it has the keys, and whether the filters were open, when the
    /// page was last looked at.
    lines: Option<(String, u32, bool, bool)>,
}

/// What the bar's other actions are called.
/// The deck's name, a field where it stands (`DeckNameField`).
const NAME: &str = "action:deck-name";
const GUIDE: &str = "action:guide";
const UNDO: &str = "action:undo";
const REDO: &str = "action:redo";
pub(crate) const HISTORY: &str = "action:history";
const PLAYED: &str = "action:play";
const TEST_HAND: &str = "action:test-hand";
pub(crate) const EXPORT: &str = "action:export";
const PICTURE: &str = "action:picture";
const AUTO: &str = "action:auto-save";
const SAVE: &str = "action:save";
const WEB: &str = "action:web";
const WEB_BEFORE: &str = "action:web-previous";
const WEB_AFTER: &str = "action:web-next";

/// The builder's part of the bar has every action from this many dp up, and the fewest below this many.
const FULL: f32 = 900.0;
const LEAST: f32 = 540.0;
/// What *Update* takes of the bar as it comes, in dp, beside a name that has given way down to its least: a word for playing the deck leaves
/// room for both.
const COMES_LATER: i32 = 44;
const NAME_LEAST_BESIDE: i32 = 96;
/// What the web's switcher takes of the bar (`BuilderBar`).
const SWITCH: f32 = 208.0;
/// A phone's bar has Undo and Redo of its own from this many dp up.
const PHONE_UNDO: f32 = 316.0;
/// The least of a phone's bar that the deck's name keeps, in dp at the letters' own size: three of them and the dots.
const NAME_LEAST: f32 = 34.0;

impl Page for Builder {
    fn id(&self) -> PageId {
        PageId::Builder
    }

    /// Turned to for Legality (`afterStart`), that is open over it.
    fn open(&mut self, app: &mut App, about: Option<&str>) {
        match about {
            Some(legality::TITLE) => Legality::open(app),
            Some(STUDIO) => studio::open_with(app, None, true),
            _ => {}
        }
    }

    fn close(&mut self, app: &mut App) {
        self.leave(app);
        app.builder.tuck_away();
        // Come back to, it is as it was first opened.
        (self.drawing, app.builder.ai_layer) = (false, (false, false));
        app.desk.put_down(&mut app.builder);
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let written = self.writing.as_ref().map(|w| (w.name.clone(), w.field.text().to_string(), w.field.caret()));
        app.builder.typing.replace(written);
        app.builder.scrolled.set(Scrolled {
            head: app.scrolled(HEAD_SCROLL),
            filters: app.scrolled(FILTERS_SCROLL),
            header: app.scrolled(HEADER_SCROLL),
            card: app.scrolled(CARD_SCROLL),
            groups: app.scrolled(GROUPS_SCROLL),
            row: app.scrolled(builder::ACROSS),
        });
        // The soft keyboard over the page's foot: what is typed in the pool and in the groups stands clear of it, and the deck
        // keeps its room, or its cards would jump (`imePadding` of the pool, its dock and the groups).
        let ends = app.builder.zen.window.get().1 as i32 - room.top - room.height;
        let typed = app.builder.form.touch() && self.field(app).is_some();
        app.builder.covered.set(if typed { (app.ime - ends).clamp(0, room.height) } else { 0 });
        app.builder.over_bar.set(if searched_lying(app) { room.top } else { 0 });
        let docked = |size| ai::panel::draw(kit, app, size, ai::panel::Place::Column);
        builder::body(kit, &app.builder, &app.faces, (room.width, room.height), &docked)
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        Bar::Own {
            // The deck's name stands on the deck's own edge (NEUE-UI §7).
            edge: Some(room.left + app.builder.frame().map_or(0, |frame| frame.deck_left + frame.inset)),
            items: Box::new(move |room| bar(kit, app, self.writing.as_ref(), room)),
            switches: true,
        }
    }

    fn phone_bar(&self, kit: &Kit, app: &App, room: f32) -> Option<Node> {
        Some(phone_bar(kit, app, self.writing.as_ref(), room / kit.text_scale.max(1.0)))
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
        let sets =
            Row::new("sets", "Sets of groups\u{2026}", move |app: &mut App| app.menu = Some(sets::menu(app, at)))
                .hint(state.groups.sets.current().name.clone());
        let then = vec![groups, sets, menus::history(app, at), menus::played(app, at), menus::legality(app)];
        let first = menus::test_hand(app).into_iter().chain([undo, redo]).collect();
        More { first, apart: false, then, last: web_steps(app) }
    }

    fn over(&self, kit: &Kit, app: &App, window: (i32, i32)) -> Vec<Node> {
        let carried = builder::carried(kit, &app.builder, &app.faces);
        // Under a phone's Ai it is the window's to draw, over that.
        let viewer = (!(app.builder.form.phone() && ai::hands::open(app))).then(|| viewer::draw(kit, app, window));
        carried.into_iter().chain(viewer.flatten()).collect()
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        if let Some(part) = name.strip_prefix(FILTER) {
            let state = &mut app.builder;
            state.search_focused = false;
            if let Some(next) = state.filling.chose(&state.filter, &state.today, part) {
                state.set_filter(next);
            }
            return Outcome::done();
        }
        app.builder.filling.let_go();
        self.leave(app);
        if viewer::chose(app, drawn, name) || pool(app, name) {
            return Outcome::done();
        }
        let inspected = app.builder.read().map(Cow::into_owned);
        if inspected.is_some_and(|card| inspector::chose(app, drawn, (INSPECT, name), &card)) {
            return Outcome::done();
        }
        if let Some(id) = name.strip_prefix(QUESTION) {
            questions::write(app, Some(id));
            return Outcome::done();
        }
        match name {
            questions::NEW => questions::write(app, None),
            STANDING => app.run(DeskAction::Issues),
            SETS => app.menu = Some(sets::menu(app, drawn.below(SETS))),
            NAME => {
                // The bar stands clear of the drawer, which has the keys while it is open.
                if app.dialog_is::<Legality>() {
                    app.close_dialog();
                }
                app.builder.let_go_of_search();
                self.writing = Some(Writing::new(NAME, &app.builder.name, false));
            }
            SEARCH => {
                app.builder.composing = None;
                app.builder.focus_search();
            }
            panel::MORE => {
                let at = drawn.placed.press_at(panel::MORE).unwrap_or_default();
                app.menu = Some(slides::menu(app, (at[0], at[3])));
            }
            GUIDE => reader::page::open(app, None),
            UNDO => app.run(DeskAction::Undo),
            REDO => app.run(DeskAction::Redo),
            HISTORY => app.menu = Some(menus::history_menu(app, drawn.below(HISTORY))),
            TEST_HAND => duel::test_hand(app),
            PLAYED => app.menu = Some(menus::play_menu(app, drawn.under_choice(PLAYED), false)),
            IMPORT if app.builder.form.touch() => app.menu = Some(menus::import_menu(drawn.below(IMPORT))),
            IMPORT => app.menu = Some(menus::desk_import_menu(drawn.below(IMPORT))),
            EXPORT => app.run(DeskAction::Export),
            PICTURE => app.run(DeskAction::Screenshot),
            AUTO => app.update_settings(|s| s.auto_save_on = !s.auto_save_on),
            SAVE => app.run(DeskAction::Save),
            WEB => app.menu = web_menu(app, drawn.below(WEB)),
            WEB_BEFORE => step_web(app, -1),
            WEB_AFTER => step_web(app, 1),
            MORE => {
                let least = drawn.placed.press_at(UNDO).is_none();
                app.menu = Some(menus::builder_more(app, drawn.below(MORE), least));
            }
            _ if asks::chose(app, name) => {}
            name if name == drafting::DRAFT_NAME || name.starts_with(drafting::NAME) => {
                app.builder.let_go_of_search();
                self.writing = kept(&app.builder, name).map(|says| Writing::new(name, &says, false));
            }
            name if drafting::chose(&mut app.builder, name) || panes::chose(app, drawn, name) => {}
            _ => return Outcome::default(),
        }
        Outcome::done()
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        // The pool's filters have a field of their own, which a press anywhere else lets go of too.
        let state = &mut app.builder;
        if matches!(input, Input::Pressed(..)) {
            state.filling.let_go();
        }
        if state.filling.field().is_some() && (!state.search_focused || !matches!(input, Input::Finger(_))) {
            let (took, next) = state.filling.takes(&state.filter, &input);
            if let Some(next) = next {
                state.set_filter(next);
            }
            if took {
                return Outcome::done();
            }
        }
        if self.draws_by_keys(app, &input) {
            return Outcome::done();
        }
        // A press on anything else lets go of the deck's name, and is what it is there.
        let left = matches!(input, Input::Pressed(..)) && self.leave(app);
        if let Some(writing) = &mut self.writing {
            let was = writing.name.clone();
            match writing.takes(&input) {
                // A key it has no use for is no shortcut of the cards' either: the window types its letter next.
                Wrote::Nothing if matches!(input, Input::Key(..) | Input::Again(..) | Input::Typed(_)) => {
                    return Outcome::default();
                }
                Wrote::Nothing => {}
                Wrote::Moved => return Outcome::done(),
                Wrote::Done => {
                    self.leave(app);
                    if app.builder.draft.is_some() && was == drafting::DRAFT_NAME {
                        app.builder.save_draft();
                    }
                    return Outcome::done();
                }
                Wrote::Changed if was == drafting::DRAFT_NAME => {
                    if let Some(draft) = &mut app.builder.draft {
                        writing.field.text().clone_into(&mut draft.name);
                    }
                    return Outcome::done();
                }
                // A group is named once its field is left: one step of undo, and not one a letter.
                Wrote::Changed if was != NAME => return Outcome::done(),
                Wrote::Changed => {
                    // No step to undo, but something to save (`DeckBuilderState.rename`, B157).
                    writing.field.text().clone_into(&mut app.builder.name);
                    app.builder.dirty = true;
                    return Outcome { edited: true, ..Outcome::done() };
                }
            }
        }
        // A group's colours come out under the pointer.
        let at = match input {
            Input::Moved(x, y) => Some((x, y)),
            Input::Left => None,
            _ => app.desk.pointer(),
        };
        let over =
            at.filter(|_| !app.builder.form.touch()).and_then(|(x, y)| drawn.placed.hit(drafting::COLOURS, x, y));
        let over = over.as_deref().and_then(|own| own.strip_prefix(drafting::COLOURS));
        let coloured = app.builder.swatches.follow(over, time);
        let Some(frame) = app.builder.frame() else { return Outcome::default() };
        let mut outcome = app.desk.dispatch(&mut app.builder, &View { page: drawn.placed, frame: &frame }, input, time);
        outcome.redraw |= left || coloured;
        outcome
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let brought = self.brings_into_sight(app, drawn);
        // A group begun on the deck or by a key has its fields even with Ai open.
        let drawing = app.builder.draft.is_some();
        let begun = std::mem::replace(&mut self.drawing, drawing) != drawing && drawing;
        let mut turned = begun && ai::hands::show_groups(app);
        // A new one is named first: its letters were the page's own keys (B1611). A finger's keyboard comes when it is asked for.
        if begun && !app.builder.form.touch() && app.builder.draft.as_ref().is_some_and(GroupDraft::is_new) {
            app.builder.let_go_of_search();
            self.writing =
                kept(&app.builder, drafting::DRAFT_NAME).map(|says| Writing::new(drafting::DRAFT_NAME, &says, false));
            turned = true;
        }
        if let Some(writing) = &mut self.writing {
            // Another deck was opened meanwhile, or the search took the keys.
            match kept(&app.builder, &writing.name) {
                Some(says) if !writing.name.starts_with(drafting::NAME) => writing.kept(says),
                Some(_) => {}
                None => self.writing = None,
            }
            if app.builder.search_focused {
                self.leave(app);
            }
        }
        let Some(frame) = app.builder.frame() else { return turned || brought };
        app.desk.settle(&mut app.builder, &View { page: drawn.placed, frame: &frame }) || turned || brought
    }

    fn wakes(&self, app: &App) -> Option<i64> {
        if app.desk.moving(&app.builder) {
            return Some(i64::MIN);
        }
        app.desk.wakes().into_iter().chain(app.builder.swatches.wakes()).min()
    }

    fn edits(&mut self, app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        let state = &mut app.builder;
        if let Some(writing) = &mut self.writing {
            change(&mut writing.field);
        } else if state.filling.field().is_some() {
            state.filling.edits(change);
        } else if state.search_focused {
            change(state.search());
        } else {
            return false;
        }
        true
    }

    fn field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        let name = self.writing.as_ref().map(|writing| writing.field.text());
        let state = &app.builder;
        name.or(state.filling.field()).or_else(|| state.search_focused.then_some(state.query.as_str()))
    }

    fn typing_over<'a>(&'a self, app: &'a App) -> Option<Cow<'a, str>> {
        let state = &app.builder;
        let own = self.writing.as_ref().map(|writing| writing.name.as_str());
        let filter = || state.filling.written().map(|name| Cow::from(format!("{FILTER}{name}")));
        own.map(Cow::from).or_else(filter).or(state.search_focused.then_some(Cow::from(SEARCH)))
    }

    fn menu(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        if let Some(id) = name.strip_prefix(drafting::ROW).or_else(|| name.strip_prefix(drafting::SQUARE)) {
            app.menu = drafting::menu(app, id, at);
            return Outcome::done();
        }
        let Some(id) = name.strip_prefix(lists::LIST) else { return Outcome::default() };
        app.menu = lists::menu(app, id, drawn.below(name));
        Outcome::done()
    }

    fn stands(&self, app: &App) -> Option<String> {
        let state = &app.builder;
        Some(match state.selection.filter(|_| !state.search_focused)? {
            Selection::InDeck(_, section, at) => format!("{TARGET}{}:{at}", section_word(section)),
            Selection::InPool(_, at) => format!("{TARGET}pool:{at}"),
        })
    }

    fn among(&self, app: &App) -> Option<String> {
        let state = &app.builder;
        // Before a word is typed or a step taken nothing has been chosen.
        let sought = !state.query.is_empty() || state.pool_cursor > 0;
        (state.search_focused && sought).then(|| format!("{TARGET}pool:{}", state.pool_cursor))
    }

    fn scope(&self, app: &App, context: &mut DeskContext) {
        context.search_focused = app.builder.search_focused;
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        // A pane out over the deck goes before anything else of the page.
        flags.top |= app.builder.layered();
        flags.focus = app.builder.search_focused || self.writing.is_some() || app.builder.filling.field().is_some();
        flags.draft = app.builder.draft.is_some();
        flags.isolation = app.builder.alone.is_some();
        flags.palettes = app.builder.palettes_open;
        flags.selection = app.builder.selection.is_some();
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        match what {
            Unwind::Top => {
                app.builder.tuck_away();
            }
            Unwind::Draft => app.builder.draft = None,
            Unwind::Isolation => app.builder.alone = None,
            Unwind::Focus => {
                self.leave(app);
                app.builder.filling.let_go();
                app.builder.let_go_of_search();
            }
            Unwind::Palettes => app.builder.palettes_open = false,
            Unwind::Selection => app.builder.selection = None,
            _ => {}
        }
    }

    fn run(&mut self, app: &mut App, drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        match action {
            DeskAction::NewDeck => {
                crate::unsaved::new_deck(app);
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
                if let Some(card) = app.builder.inspected().map(Cow::into_owned) {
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
            DeskAction::ToggleFilters => {
                // Where the pool was away they come open with it, however they were left.
                let away = app.page() != PageId::Builder || app.builder.pool_away();
                if app.page() != PageId::Builder {
                    app.go(PageId::Builder, None);
                }
                app.builder.prefs.filters_open = away || !app.builder.prefs.filters_open;
                app.builder.pool_lift = 0.0;
                app.builder.bring_pool();
                return Outcome::done();
            }
            DeskAction::ToggleInspector if card_for_ai(app) => return Outcome::done(),
            DeskAction::AdvancedSearch => {
                app.go(PageId::Builder, Some(STUDIO.into()));
                return Outcome::done();
            }
            // Asked for from another page, they lead here and do nothing yet: a card nobody sees is neither added nor walked to.
            DeskAction::PoolAdd | DeskAction::PoolAddToSide | DeskAction::PoolNext | DeskAction::PoolPrevious
                if app.page() != PageId::Builder =>
            {
                to_the_search(app);
                return Outcome::done();
            }
            DeskAction::ListCard
                if app.builder.inspected().is_none() && (app.page() != PageId::Builder || app.builder.pool_away()) =>
            {
                to_the_search(app);
                return Outcome::done();
            }
            DeskAction::ListCard => {
                let state = &app.builder;
                let card = state.inspected().map(Cow::into_owned);
                let card = card.or_else(|| state.results().0.get(state.pool_cursor).map(|card| (*card).clone()));
                if let Some(card) = card.filter(|card| !unknown_card::holds(card)) {
                    let list = lists::active(app.settings()).map(|list| list.id.clone());
                    lists::toggle(app, &card, list.as_deref());
                }
                return Outcome::done();
            }
            DeskAction::ShowList => {
                lists::turn(app);
                return Outcome::done();
            }
            // The search is the builder's wherever it is asked for. Asked for there, nothing else is put away (`focusSearch`).
            DeskAction::FocusSearch => {
                to_the_search(app);
                return Outcome::done();
            }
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

impl Builder {
    /// A group drawn up by the keys: Shift Space puts the card picked in it or takes it out, as a click on it does, and Down leaves its
    /// name for the deck. Whether that is what was pressed.
    fn draws_by_keys(&mut self, app: &mut App, input: &Input<'_>) -> bool {
        if app.builder.draft.is_none() {
            return false;
        }
        let naming = self.writing.as_ref().map(|writing| writing.name == drafting::DRAFT_NAME);
        match (input, naming) {
            (Input::Key("space", false, true, false), None) if !app.builder.search_focused => {
                let Some(id) = app.builder.selected_in_deck() else { return false };
                app.builder.vote(id);
                let state = &app.builder;
                let Some(draft) = &state.draft else { return false };
                let name = state.cards.by_id(id).map_or_else(|| id.0.to_string(), |card| card.name.clone());
                let stands = if draft.selection.contains(&id) { "in the group" } else { "taken out of the group" };
                app.says(&format!("{name}, {stands}. {}.", drafting::counted(draft.selection.len())));
            }
            (Input::Key("down", false, false, false), Some(true)) => {
                self.leave(app);
                if app.builder.selected_in_deck().is_none() {
                    crate::desk::choose(&mut app.builder, DeckSection::Main, 0);
                }
            }
            _ => return false,
        }
        true
    }

    /// The field being written lets go of the keys; a group's name is kept then. Whether one was.
    fn leave(&mut self, app: &mut App) -> bool {
        let Some(writing) = self.writing.take() else { return false };
        if let Some(id) = writing.name.strip_prefix(drafting::NAME) {
            app.builder.name_group(id, writing.field.text());
        }
        true
    }
}

/// What the field called `name` says, where what it is of is still there.
fn kept(state: &BuilderState, name: &str) -> Option<String> {
    match name {
        NAME => Some(state.name.clone()),
        drafting::DRAFT_NAME => state.draft.as_ref().map(|draft| draft.name.clone()),
        name => {
            let id = name.strip_prefix(drafting::NAME)?;
            let group = state.groups.groups.by_id(id).filter(|_| state.draft.is_none())?;
            Some(group.name.clone())
        }
    }
}

impl Builder {
    /// Where a phone lying down has the pool's lines scrolled: what is typed in the search is seen, wherever they stood, and
    /// so are the filters as they open. Whether they moved.
    fn brings_into_sight(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let state = &app.builder;
        let now = (state.query.clone(), state.search_asked, state.search_focused, state.prefs.filters_open);
        let head = state.pool_header.get() * drawn.density;
        let was = self.lines.replace(now.clone()).unwrap_or_else(|| now.clone());
        if state.form != (builder::Form::Phone { tall: false }) || was == now {
            return false;
        }
        let by = if now.3 && !was.3 {
            head
        } else if now.2 && (&now.0, now.1, now.2) != (&was.0, was.1, was.2) {
            0.0
        } else {
            return false;
        };
        app.scrolls.insert(HEAD_SCROLL.into(), by) != Some(by)
    }
}

/// What turning to the builder for its search pop-out is asked about.
const STUDIO: &str = "Search";

/// Something of the pool's own pressed. Whether it was.
fn pool(app: &mut App, name: &str) -> bool {
    let prefs = &mut app.builder.prefs;
    match name {
        builder::FILTERS => {
            prefs.filters_open = !prefs.filters_open;
            // They come into sight as they open.
            app.builder.pool_lift = 0.0;
        }
        builder::ADVANCED => studio::open(app, None),
        lists::ALL => lists::show(app, None),
        lists::LIKE => lists::unlike(app),
        lists::NEW => lists::begin(app),
        lists::ADD => studio::open(app, app.settings().pool_list.clone()),
        name => {
            let Some(id) = name.strip_prefix(lists::LIST) else { return false };
            let on = app.settings().pool_list.as_deref() == Some(id);
            lists::show(app, (!on).then(|| id.to_string()));
        }
    }
    true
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
            webs.asked.deck = None;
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
fn name(kit: &Kit, app: &App, writing: Option<&Writing>, hugged: Option<i32>) -> Node {
    let state = &app.builder;
    let (said, caret) = parts::written(writing, NAME, &state.name);
    let words = match caret {
        Some(_) => kit.typed_as(said, Role::Title, caret, None),
        None => kit.title(said, false),
    };
    let named = Node::stack((Bias::START, Bias::START), vec![words.with(Modifier::Silent)]);
    let named = match hugged {
        Some(width) => named.with(Modifier::Width(width)),
        None => named.with(Modifier::FillMaxWidth),
    };
    named.with(Modifier::Editable(said.to_string())).pressing(renames())
}

/// The press of the deck's name: the caret put in it.
fn renames() -> Press {
    Press { label: Some("Deck name".to_string()), ..Press::field(NAME).caption("Rename") }
}

/// The builder's part of the bar (`BuilderBar`), `room` dp wide: everything at 900 and up, the least below 540, counted
/// without the web's switcher.
fn bar(kit: &Kit, app: &App, writing: Option<&Writing>, room: f32) -> Node {
    let state = &app.builder;
    let grid = tokens().grid;
    let px = |dp: i32| kit.px(dp as f32);
    // A deck in a web has the web's name and its steps in the bar too: what they take is not the tools'.
    let switch = if webs::on_builder(app).is_some() { SWITCH } else { 0.0 };
    let tools = room / kit.text_scale.max(1.0) - switch;
    let (full, least) = (tools >= FULL, tools < LEAST);
    // The deck's name: the page's title, editable where it stands, as wide as the name and room for the caret.
    let hugged = (kit.width_of(if state.name.is_empty() { " " } else { &state.name }, Role::Title) + px(4))
        .clamp(px(48), px(560));
    let mut named = vec![name(kit, app, writing, Some(hugged)).weighted(1.0, false)];
    if !least {
        named.push(legality::standing(kit, state, keys(DeskAction::Issues).as_deref()));
    }
    let mut items = web_switch(kit, app, least);
    let at = items.len();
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
            kit.action("Export", ActionStyle::default())
                .is(Is::a(What::Opens))
                .pressing(Press::new(EXPORT).tip(export, keys(DeskAction::Export).as_deref())),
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
    // Under a bar that has More it is the first row there.
    if full && menus::plays(app) {
        let tip = "Shuffle this deck and draw a hand, to try it out";
        let word = action(kit, "Test hand", ActionStyle::default(), Press::new(TEST_HAND).tip(tip, None));
        let most = Constraints::up_to(INFINITY, INFINITY);
        let wide = |node: &Node| measure(node, most).bounds.width + px(grid.gutter);
        // Close to the word on its legality, as Undo and Redo stand; and the name is whole beside it, or it is not there.
        let taken: i32 = items.iter().chain(&named[1..]).chain([&word]).map(wide).sum();
        // As wide as the bar is once the deck is saved, or the word would come and go with every edit.
        let saved =
            if state.dirty { kit.width_of("Saved", Role::Text) - kit.width_of("Save", Role::TextMedium) } else { 0 };
        let later = hugged.min(px(NAME_LEAST_BESIDE)) + px(COMES_LATER);
        if taken + saved.max(0) - px(grid.gutter) + hugged.max(later) <= kit.px(room) {
            let standing = named.pop();
            named.push(Node::row(0, Bias::CENTER, standing.into_iter().chain([word]).collect()));
        }
    }
    items.insert(at, Node::row(px(grid.gutter), Bias::CENTER, named).weighted(1.0, true));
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
///
/// What is found takes the deck's name's place on a phone lying down, while the soft keyboard is up.
fn phone_bar(kit: &Kit, app: &App, writing: Option<&Writing>, room: f32) -> Node {
    let grid = tokens().grid;
    let state = &app.builder;
    let (said, caret) = parts::written(writing, NAME, &state.name);
    let small = match caret {
        Some(_) => kit.typed_as(said, Role::TextMedium, caret, None),
        None => kit.nu_text(said, Role::TextMedium, kit.colors.ink, Some(1), skia_safe::textlayout::TextAlign::Left),
    };
    let named = Node::stack((Bias::START, Bias::START), vec![small.with(Modifier::Silent)])
        .with(Modifier::FillMaxWidth)
        .with(Modifier::Editable(said.to_string()))
        .pressing(renames());
    let under = if app.syncing { kit.label("Sync", true) } else { legality::standing(kit, state, None) };
    let named = Node::column(0, Bias::START, vec![named, under]);
    let named = if searched_lying(app) {
        // Its room alone stays: a finger or a screen reader has no name there to rename.
        let room = Constraints::up_to(kit.px(room.max(0.0)), INFINITY);
        Node::space().with(Modifier::Height(measure(&named, room).bounds.height))
    } else {
        named
    };
    let mut items = vec![named.weighted(1.0, true)];
    // Before the deck's name has no room, the guide gives way: Decks has it too.
    let left = room * kit.density * kit.text_scale.max(1.0);
    let taken = kit.width_of("Guide", Role::Text)
        + kit.px((grid.unit * 4 + grid.phone_gutter) as f32 + NAME_LEAST * kit.text_scale.max(1.0));
    if left >= taken as f32 {
        items.push(guide(kit, app));
    }
    if room >= PHONE_UNDO {
        items.push(Node::row(0, Bias::CENTER, Vec::from(undo_redo(kit, app))));
    }
    Node::row(kit.px(grid.phone_gutter as f32), Bias::CENTER, items)
}

/// Whether the pool is searched on a phone lying down, with the soft keyboard over the most of it.
fn searched_lying(app: &App) -> bool {
    app.ime > 0 && parts::lying(app) && app.builder.search_focused
}

/// The builder with its pool in sight and the keys in its search (`focusSearch`).
fn to_the_search(app: &mut App) {
    app.builder.filling.let_go();
    if app.page() != PageId::Builder {
        app.go(PageId::Builder, None);
    }
    app.builder.focus_search();
}

/// The side column's key where Ai has its place beside the deck: Ai is put away and the card's column comes
/// (`TOGGLE_INSPECTOR`). Whether it was so.
fn card_for_ai(app: &mut App) -> bool {
    let beside = |budget: &Panes| budget.holds == Holds::Ai && !budget.column_layer;
    let there = app.page() == PageId::Builder
        && ai::hands::open(app)
        && app.builder.frame().is_some_and(|frame| beside(&frame.budget));
    if there {
        ai::hands::set_open(app, false);
        app.builder.prefs.inspector_visible = true;
    }
    there
}
