//! The frame every page stands in (`shell/Shell.kt`, `shell/PhoneShell.kt`, `NeueApp.kt`): the window's bar, the index, the
//! page under and beside them, and what stands over them all. A page is a [`Page`]; the pages are listed once, in
//! [`crate::pages::all`], and nothing here names one of them but home.
//!
//! What a hand does to the window is in `pointer`, what a key does in `keys`, and everything the window can be told by name
//! in `commands`. What is open over the page is [`App`]'s, so any page opens a menu, a dialog or a note from its own file.

mod aloud;
mod ambient;
mod app;
mod asked;
pub(crate) mod bar;
pub mod choosing;
mod commands;
mod dialog;
mod editing;
mod field;
mod focus;
mod gutter;
mod help;
mod keys;
pub(crate) mod menu;
mod meter;
mod notes;
mod page;
mod palette;
mod pointer;
mod rail;
mod resting;
mod waker;

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;

use neue_core::input::back_chain::Unwind;
use neue_core::input::desk_menu_bar::ActionEcho;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_words;
use neue_core::layout::edge_reveal::Revealed;
use std::rc::Rc;

use neue_kit::grounds::Ground;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, CaretIn, Constraints, INFINITY, Modifier, Node, Placed, Through, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

pub use ambient::{Ambient, IDLE_AFTER_MS};
pub(crate) use app::Own;
pub use app::{App, BookLock, Held, Loads, Tapped, Work};
pub(crate) use app::{UNKEPT, UNREACHED};
pub use dialog::{After, Confirm, Dialog, GRIP, Grip, Stands};
pub use editing::pasting;
pub use field::Field;
pub(crate) use keys::nothing_to_step;
pub use menu::{Deed, MENU, Menu, Row};
pub use meter::FrameMeter;
pub use notes::{LASTS_MS, Note, Notes};
pub use page::{Bar, Beside, Claim, Drawn, HOLD, Hold, Items, More, Page, PageId, Pointer, Room};
pub use palette::{Command, SETS, keys};
pub(crate) use pointer::{MOUSE_SLOP, SWIPE, WALL};
pub use waker::Waker;

use crate::ai::face;
use crate::ai::panel;
use crate::ai::seminar::bar as seminar;
use crate::builder::Form;
use crate::chessy::stage;
use crate::desk::{Input, Outcome};
use crate::fingers::FingerPhase;
use crate::operator;
use crate::pages;
use crate::tools::opened;
use crate::zen::{self, Zen};
use pointer::Hands;

/// How often a page is settled before it is drawn, at most: what one moves, the pointer and the caret may stand by next.
pub const SETTLES: usize = 3;

/// The window's own things to press: a veil, which closes what is over it; where you are, in the bar; Full screen; a newer
/// version; what is being fetched; the help; the index pinned or let go; the palette; and the other theme.
const VEIL: &str = "shell:veil";
/// What closes a dialog that has no action of its own, on a phone.
const DONE: &str = "shell:done";
const PLACE: &str = "shell:place";
const FULL: &str = "shell:full";
const UPDATE: &str = "shell:update";
const WORK: &str = "shell:work";
/// The least of a page a soft keyboard leaves, dp.
pub(crate) const CLEAR: f32 = 96.0;
const HELP: &str = "shell:help";
const PIN: &str = "shell:pin";
const SEARCH: &str = "shell:search";
/// How wide the index is out over the page, in dp, where each page also says what is done there. Pinned beside the page it is
/// the grid's own width and says the names alone: what it takes there is the deck's.
pub const INDEX_OUT: i32 = 400;
const THEME: &str = "shell:theme";
/// A phone's More, which is the window's there and a narrow builder's own on a tablet.
const MORE: &str = crate::menus::MORE;
/// What a page's place in the index starts with.
pub(crate) const TURN: &str = "shell:go:";

/// What a press on `page`'s place in the index is called.
fn turn(page: PageId) -> String {
    format!("{TURN}{}", page.title().to_lowercase())
}

/// What was so a moment ago, for the shell to see that it has changed.
#[derive(Default)]
struct Before {
    /// A field of Ai's had the keys when an input was last answered (`one_field`).
    ai_wrote: bool,
    /// Chessy had the whole window as it was last laid out (`comes_back`).
    under_her: bool,
}

/// The window's own state (`NeueState`): the page on show and every page there is, whether the index is out, and what the
/// hands are doing to the window's own chrome.
pub struct Shell {
    pages: Vec<Box<dyn Page>>,
    on: PageId,
    /// The bars the pointer brought out by reaching for an edge.
    revealed: Revealed,
    /// The index held out by its place in the bar (`railHeld`).
    held: bool,
    before: Before,
    /// Whether it is the palette, and what the field a list is walked from said as the arrows last walked it: what is typed since is
    /// not walked yet.
    walked: Option<(bool, String)>,
    /// What the search and the palette had found when a listener was last told: the first of it, and how many.
    found: Option<(String, usize)>,
    /// How tall the bar is, in pixels (`FoldedBars.topOr`).
    folded: Cell<i32>,
    /// The action last asked for by a key or the system's menu, which one press may ask for twice (`echo`).
    echo: ActionEcho,
    /// The action last asked for that the window has no part in and no page took: another page's own, or one nobody joined,
    /// which `tests/every_action.rs` tells apart.
    pub passed_by: Option<DeskAction>,
    /// The keys down on rows that last as long as they are held, and what each started (`holding`).
    holding: Vec<(String, DeskAction)>,
    hands: Hands,
    focus: focus::Focus,
    /// Where the caret last stood in each box that scrolls round its field, so only one that moved is followed.
    caret: Vec<CaretIn>,
    /// What stood in that field then, so that one written in brings its caret back into sight.
    wrote: Option<u64>,
    /// The last press in a field.
    pressing: Option<editing::Pressing>,
    /// The field last brought into sight.
    followed: Option<Followed>,
    /// How far down the boxes round it were as it was brought into sight, and whether the page was read away from it since.
    brought: Vec<i32>,
    away: bool,
    /// How far a phone lying down has its page raised over the soft keyboard, in pixels, while the field typed in is in no part
    /// of it that scrolls.
    raised: Option<i32>,
    /// How tall each box that scrolls was when it was last laid out.
    rooms: HashMap<String, i32>,
}

impl Default for Shell {
    fn default() -> Self {
        Shell::new()
    }
}

/// Ai's first setup, which has the whole window while Ai is asked for and has no connection.
fn first_setup(kit: &Kit, app: &App, window: (i32, i32)) -> Option<Node> {
    if crate::GUESTS_ALONE {
        return None;
    }
    crate::ai::hands::setting_up(app).then(|| crate::ai::setup::whole(kit, app, window))
}

/// What stands over the page `on`: a phone's whole panel while Ai is open, and a card opened large over whatever page is on
/// show, whoever named it (the builder opens its own, but under that panel).
fn over_page(kit: &Kit, app: &App, on: PageId, size: (i32, i32)) -> Vec<Node> {
    if crate::GUESTS_ALONE {
        return Vec::new();
    }
    let (phone, builder) = (crate::ai::hands::open(app) && app.builder.form.phone(), on == PageId::Builder);
    let panel = phone.then(|| panel::draw(kit, app, size, panel::Place::Phone { builder }));
    let viewer = (phone || !builder).then(|| crate::viewer::draw(kit, app, size));
    panel.into_iter().chain(viewer.flatten()).collect()
}

impl Shell {
    /// Every page, open on the builder.
    pub fn new() -> Self {
        Shell::of(pages::all(), PageId::Builder)
    }

    /// A window of these pages, open on one of them.
    pub(crate) fn of(pages: Vec<Box<dyn Page>>, on: PageId) -> Self {
        Shell {
            pages,
            on,
            revealed: Revealed::NONE,
            held: false,
            before: Before::default(),
            walked: None,
            found: None,
            folded: Cell::new(0),
            echo: ActionEcho::new(),
            passed_by: None,
            holding: Vec::new(),
            hands: Hands::default(),
            focus: focus::Focus::default(),
            caret: Vec::new(),
            wrote: None,
            pressing: None,
            followed: None,
            brought: Vec::new(),
            away: false,
            raised: None,
            rooms: HashMap::new(),
        }
    }

    /// The same with `page` in the place of the one it says it is: a page of a test's own.
    #[must_use]
    pub fn with_page(mut self, page: Box<dyn Page>) -> Self {
        let at = self.at(page.id());
        self.pages[at] = page;
        self
    }

    /// The page on show.
    pub fn page(&self) -> PageId {
        self.on
    }

    /// The page called `id`; every one is in the list, which a test holds.
    fn at(&self, id: PageId) -> usize {
        self.pages.iter().position(|p| p.id() == id).unwrap_or(0)
    }

    fn shown(&self) -> &dyn Page {
        self.pages[self.at(self.on)].as_ref()
    }

    fn shown_mut(&mut self) -> &mut dyn Page {
        let at = self.at(self.on);
        self.pages[at].as_mut()
    }

    /// Turns to `page`, `about` what it is to open (`neue.go`): what is on top closes, the index folds, the page on show
    /// closes, and the other opens.
    pub fn go(&mut self, app: &mut App, page: PageId, about: Option<&str>) {
        // A field of the page's that was given the keys on the way there keeps them, whatever is put away here takes them up.
        let writes = |shell: &Shell, app: &App| shell.pages[shell.at(page)].field(app).is_some();
        let keeps = writes(self, app) && crate::ai::hands::field(app).is_none();
        app.dismiss_top();
        if keeps && writes(self, app) {
            crate::ai::hands::lets_go(app);
        }
        self.held = false;
        self.focus.leave();
        let (from, to) = (self.at(self.on), self.at(page));
        if from != to {
            self.pages[from].close(app);
            app.desk.leave(&mut app.builder);
            choosing::turned(app);
        }
        self.on = page;
        app.on = page;
        // What a finger does to a card is said of the builder's cards, and is not so of another page's (B1280).
        if page != PageId::Builder {
            app.notes.over(desk_words::TOUCH_INTRO);
        }
        if from != to || about.is_some() {
            self.pages[to].open(app, about);
        }
        if from != to && page == PageId::Builder {
            app.desk.point(self.hands.pointer);
        }
        // A reader says the page the keys come to, and they stay in Ai's box.
        if from != to && self.field(app).is_some() {
            app.says(page.title());
        }
    }

    /// What the field that has the keys says: the palette's, the newest dialog's, or the page's. None while none has them:
    /// a phone puts its keyboard away then.
    pub fn field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        // It keeps its words and its caret while Chessy breaks in, and none of the keys.
        if stage::plays(app) {
            return None;
        }
        self.own_field(app)
    }

    /// The same, for the soft keyboard: it is put away while a card opened large covers the field, which keeps the keys, and
    /// comes back with it (B1275).
    pub fn field_in_sight<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        self.field(app).filter(|_| app.desk.viewing.is_none())
    }

    /// The same under whatever Chessy covers it with.
    fn own_field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        match (&app.palette, app.dialogs.last()) {
            (Some(palette), _) => Some(palette.field.text()),
            (None, Some(dialog)) => dialog.field(),
            (None, None) => crate::ai::hands::field(app).or_else(|| self.shown().field(app)),
        }
    }

    /// Whether the page's field that has the keys may be several lines, where Enter begins another.
    pub fn many_lines(&self) -> bool {
        self.shown().many_lines()
    }

    /// Whether the index is out over the page: never where it stands beside it, nor over a phone's tabs.
    fn index_out(&self, app: &App) -> bool {
        if app.guest {
            return false;
        }
        let folds = app.immersive() || !app.builder.form.phone();
        folds && !app.index_stands() && (self.revealed.left || self.held)
    }

    /// Whether the bar is out over the page, in immersive mode.
    fn bar_out(&self, app: &App) -> bool {
        app.immersive() && !app.guest && self.revealed.top
    }

    /// Immersive mode left, when it is on (`Main.kt`'s watch on the window's own placement).
    pub fn leave_immersive(&mut self, app: &mut App) {
        if app.immersive() {
            self.immerse(app);
        }
    }

    /// Immersive mode, begun or left: both begin with every bar folded.
    fn immerse(&mut self, app: &mut App) {
        app.builder.immersive = !app.builder.immersive;
        self.revealed = Revealed::NONE;
    }

    /// Whether what a hand moves now has the window's frames, and Material's ground holds still for it (`GroundRest`): a card
    /// carried, a list run by a finger, a phone's dock or the deck's size on its way, zen's cards arranged.
    pub fn moves_something(&self, app: &App) -> bool {
        app.builder.carry.is_some() || app.zen.held() || self.hands.runs() || app.desk.moving(&app.builder)
    }

    /// The page on show.
    pub fn on(&self) -> PageId {
        self.on
    }

    /// The whole window, `width` × `height` pixels at the kit's density.
    pub fn draw(&self, kit: &Kit, app: &App, width: i32, height: i32) -> Node {
        // A frame: the pictures' requests made in the frames before are in Coil's memory cache now.
        app.faces.shine(app.shine());
        app.faces.frame();
        let kit = &Self::worn(kit, app);
        let page = self.shown();
        let (mut layers, below) = if page.fills(app) {
            (vec![Node::space().with(Modifier::FillMaxSize)], 0)
        } else {
            self.framed(kit, app, (width, height))
        };
        layers.extend(page.over(kit, app, (width, height)));
        if !page.fills(app) {
            layers.extend(over_page(kit, app, page.id(), (width, height)));
        }
        layers.extend(zen::over(kit, app));
        // They stand clear of the soft keyboard, which the page under them does not.
        let clear = height - self::over(kit, app, height);
        let listens = crate::ai::hearing::unsaid(app, page.fills(app));
        let (by_her, listens) = if stage::covers(app) { (listens, None) } else { (None, listens) };
        let under = below.max(app.ime) as f32 / kit.density;
        // Nor does a phone's dialog lie under a line that stands for as long as it does: the line's own place is its foot.
        let clear = match listens.filter(|_| app.builder.form.phone() && app.dialog_open()) {
            Some(words) => clear.min(height - notes::foot(kit, app, under, words, width)).max(kit.px(CLEAR).min(clear)),
            None => clear,
        };
        for (at, dialog) in standing(app, |stands| stands == Stands::Whole) {
            layers.push(dialog::draw(kit, app, dialog, at, (width, clear)));
        }
        layers.extend(first_setup(kit, app, (width, clear)));
        let over_page =
            |stands: Stands| matches!(stands, Stands::Middle | Stands::Own | Stands::At(..) | Stands::By(..));
        // Those over the whole window and every other come last.
        for (at, dialog) in standing(app, over_page).chain(standing(app, |stands| stands == Stands::Over)) {
            layers.push(dialog::draw(kit, app, dialog, at, (width, clear)));
        }
        layers.extend(app.palette.as_ref().map(|palette| palette.draw(kit, app, (width, clear))));
        layers.extend(app.menu.as_ref().map(|menu| menu.draw(kit, app, (width, height))));
        layers.extend(notes::draw(kit, app, under, listens));
        layers.extend(meter::draw(kit, app));
        layers.extend(seminar::draw(kit, app));
        let hers = stage::draw(kit, app, (width, height), self.hands.pointer());
        if stage::covers_all(app) {
            // Her room is paper from edge to edge. What is under it stands where it did, and is not drawn to be drawn over.
            let under = Node::stack((Bias::START, Bias::START), std::mem::take(&mut layers));
            layers.push(
                under
                    .with(Modifier::FillMaxSize)
                    .outside(vec![Modifier::Through(Through::unknown(Rc::new(|_, _, _| ())))]),
            );
        }
        layers.extend(hers);
        let window = match layers.len() {
            1 => layers.remove(0),
            _ => Node::stack((Bias::START, Bias::START), layers).with(Modifier::FillMaxSize),
        };
        let window = stage::over(kit, app, window, (width, height));
        match by_her {
            Some(words) => Node::stack((Bias::START, Bias::START), vec![window, notes::over_her(kit, words)])
                .with(Modifier::FillMaxSize),
            None => window,
        }
    }

    /// `kit` as the app's settings and its form have it.
    fn worn(kit: &Kit, app: &App) -> Kit {
        kit.clone().for_touch(app.builder.form.touch()).with_keyboard(app.keyboard).with_text(app.text_scale())
    }

    /// The page in the window's frame: its bar, the index, and what stands over the page alone; and how high a phone's tabs
    /// stand at the foot.
    fn framed(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> (Vec<Node>, i32) {
        let form = app.builder.form;
        let grid = tokens().grid;
        let page = self.shown();
        // A phone's bar is as tall as its two lines of words.
        let bar_away = form.phone() && page.takes_the_bar(app);
        let phone = (form.phone() && !crate::GUESTS_ALONE)
            .then(|| if bar_away { Node::space() } else { bar::phone_bar(kit, app, page, width) });
        let tall = match &phone {
            Some(bar) => measure(bar, Constraints::up_to(width, INFINITY)).bounds.height,
            None => kit.px(grid.bar as f32),
        };
        app.builder.zen.window.set((width as f32, height as f32));
        // In immersive mode the window is the page: its bars slide over it, for one that pushed would fit the deck anew,
        // and every card would jump.
        // A friend's page in a browser is a page and nothing else, too.
        let immersive = app.immersive() || app.guest;
        self.folded.set(tall);
        let top = if immersive { 0 } else { tall };
        let below = if form == (Form::Phone { tall: true }) && !immersive && self.field(app).is_none() {
            kit.px(rail::TABS_DP as f32)
        } else {
            0
        };
        // What stands beside the page: a phone's tabs lying down, a finger's strip, or the index pinned.
        let beside = match form {
            Form::Phone { tall: false } | Form::Tablet if !immersive => kit.px(grid.strip as f32),
            Form::Desk if app.index_stands() => kit.px(grid.rail as f32),
            _ => 0,
        };
        // A page being typed in stands clear of the soft keyboard; one that has no field of its own to show, as the builder,
        // keeps its height, or every card of the deck would jump.
        let ime =
            if page.typing(app).is_some() && self.raised.is_none() { self::over(kit, app, height - top) } else { 0 };
        let tabs = below;
        let below = below.max(ime);
        // Ai's panel takes its width off every page but the builder, whose side column it stands in.
        let ai = crate::ai::hands::open(app);
        let beside_ai = width - beside;
        let docks = ai && !form.phone() && page.id() != PageId::Builder;
        let panel = if docks { ai_width(kit, app, beside_ai) } else { 0 };
        app.all_ai.set(docks && panel >= beside_ai);
        // Where it takes all there is, the page is as wide as without it, under it.
        let left = if panel < beside_ai { beside_ai - panel } else { beside_ai };
        let room = Room { left: beside, top, width: left, height: height - top - below };
        let index = |tall: i32| match form {
            _ if crate::GUESTS_ALONE => Node::space(),
            Form::Phone { .. } if !immersive => rail::side_tabs(kit, app, self.on, tall),
            // Out over the page, a phone's index is a finger's strip.
            Form::Phone { .. } | Form::Tablet => rail::strip(kit, app, &self.pages, self.on, tall),
            Form::Desk => rail::rail(kit, app, &self.pages, self.on),
        };
        let body = page.body(kit, app, room);
        let stands = bar::Index { held: self.held, stands: app.index_stands() };
        let bar = match phone {
            Some(bar) => bar,
            None if crate::GUESTS_ALONE => Node::space(),
            None => bar::title_bar(kit, app, page, room, width, stands),
        };
        let middle = if beside + panel > 0 {
            // The index stays as it is, and the keyboard stands over it (Kotlin's `imePadding` is the page's own).
            let tall = height - top - tabs;
            let index = (beside > 0).then(|| index(tall).outside(vec![Modifier::Height(tall)]));
            let ai =
                (panel > 0).then(|| panel::draw(kit, app, (panel, room.height), panel::Place::Beside { under: below }));
            side_by_side((width, room), index, body, (panel, ai))
        } else {
            body
        };
        let mut column = vec![middle.weighted(1.0, true)];
        let mut over = None;
        if immersive {
            over = self.bar_out(app).then_some(bar);
        } else {
            column.insert(0, bar);
        }
        if ime > 0 {
            column.push(Node::space().with(Modifier::Height(ime)));
        } else if below > 0 && !crate::GUESTS_ALONE {
            column.push(rail::tabs(kit, self.on, width));
        }
        let column = Node::column(0, Bias::START, column).with(Modifier::FillMaxSize);
        let mut layers = vec![match self.raised {
            Some(by) if by > 0 => {
                let column = column.outside(vec![Modifier::Width(width), Modifier::Height(height)]);
                Node::place(vec![(0, -by)], vec![column]).with(Modifier::FillMaxSize)
            }
            _ => column,
        }];
        // These are the page's own: the bar and the index stand clear of their veil.
        let own = standing(app, |stands| stands == Stands::Right).chain(standing(app, |stands| stands == Stands::Page));
        for (at, dialog) in own {
            let size = (room.width, room.height);
            // They stand clear of the soft keyboard too, as those over the window do: with so little left one in the middle of
            // its page scrolls whole, and a line is enough of it.
            let clear = size.1 - (app.ime - below).clamp(0, (size.1 - kit.px(grid.bar as f32)).max(0));
            let own = dialog::draw(kit, app, dialog, at, (size.0, clear))
                .outside(vec![Modifier::Width(size.0), Modifier::Height(size.1)]);
            layers.push(over_all((room.left, room.top), own));
        }
        layers.extend(over.map(|bar| held_over(kit, bar, width)));
        if self.index_out(app) {
            let tall = height - top;
            layers.push(over_all((0, top), index(tall).outside(vec![Modifier::Height(tall)])));
        }
        (layers, below)
    }

    /// The pointer over the window: the page's, while nothing stands over it.
    pub fn wears(&self, app: &App) -> Pointer {
        if app.covered() { Pointer::Triangle } else { self.shown().pointer(app) }
    }

    /// The window the page on show has beside this one, while it wants one.
    pub fn beside(&self, app: &App) -> Option<Beside> {
        self.shown().beside(app)
    }

    /// That window laid out, `width` by `height` pixels at the kit's density.
    pub fn lay_out_beside(&self, kit: &Kit, app: &App, (width, height): (i32, i32)) -> Placed {
        let node = self.shown().beside_drawn(&Self::worn(kit, app), app, (width, height));
        measure(&node, Constraints::fixed(width, height))
    }

    /// One input on that window at `time`, or (`None`) it was closed by the person; `drawn` is this one as it was laid out.
    pub fn beside_input(
        &mut self,
        app: &mut App,
        drawn: &Drawn<'_>,
        (input, size): (Option<Input<'_>>, (i32, i32)),
        time: i64,
    ) -> Outcome {
        app.time = time;
        let mut outcome = Outcome { redraw: input.is_none(), ..Outcome::default() };
        match input {
            Some(input) => outcome.with(self.shown_mut().beside_input(app, input, size)),
            None => self.shown_mut().beside_closed(app),
        }
        self.follow(app, drawn, time, &mut outcome);
        outcome
    }

    /// The window laid out.
    pub fn lay_out(&self, kit: &Kit, app: &App, width: i32, height: i32) -> Placed {
        measure(&self.draw(kit, app, width, height), Constraints::fixed(width, height))
    }

    /// One input at `time` (milliseconds on any steady clock), against the window as it was last laid out.
    pub fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        face::hand(app, drawn, &input, time);
        self.focus.follows(drawn.placed);
        // Ai's box may have taken the keys since the last input, by a thread's word.
        let took = self.one_field(app);
        app.by_key = matches!(input, Input::Key(..) | Input::Again(..) | Input::LetGo(_) | Input::Holding(_));
        let mut outcome = self.answer(app, drawn, input, time);
        app.by_key = false;
        outcome.redraw |= took | self.one_field(app);
        self.stands_still(app);
        self.tells_found(app);
        outcome.redraw |= crate::start::follow(app);
        outcome.with(face::follow(app, drawn, self.hands.pointer(), time));
        outcome
    }

    /// One field has the keys: where Ai's box has just taken them, however it was opened, the page's lets go of them, as it does
    /// for a press in the box (B788). Whether it had them.
    fn one_field(&mut self, app: &mut App) -> bool {
        let writes = crate::ai::hands::field(app).is_some();
        let took = writes && !self.before.ai_wrote && self.shown().field(app).is_some();
        if took {
            self.shown_mut().unwind(app, Unwind::Focus);
        }
        self.before.ai_wrote = writes;
        took
    }

    fn answer(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        app.forget_menus();
        app.time = time;
        self.hands.now = time;
        if stage::takes_the_keyboard(app) {
            self.let_go_of_field(app);
        }
        if let Some(outcome) = self.on_stage(app, drawn, input, time) {
            return outcome;
        }
        // A key that acts on what was found acts on what the search says now. A press does not: it is on a card that is
        // drawn, found by the search before, and one still looked for changes nothing under it.
        let searched = self.on == PageId::Builder && acts(input) && app.builder.catch_up();
        // What the window itself changes of the deck (the palette's rows, Undo from a menu) is an edit like any other.
        let quiet = matches!(
            input,
            Input::Moved(..) | Input::Left | Input::Lost | Input::Tick | Input::Wheel(_) | Input::Holding(_)
        );
        let deck = |app: &App| (app.builder.deck.clone(), app.builder.groups.clone(), app.builder.groups_on);
        let before = (!quiet).then(|| deck(app));
        let noted = app.builder.toast.clone();
        let mut outcome = match self.rests(app, drawn, input, time) {
            Some(outcome) => outcome,
            None => self.hears(app, drawn, input, time),
        };
        self.follow(app, drawn, time, &mut outcome);
        outcome.redraw |= crate::pages::duel::at_table::mind(app, self.on == PageId::Duel);
        crate::seminars::follow(app);
        outcome.redraw |= crate::lounge::center::follow(app) | crate::lounge::guest::follow(app);
        // What stands over the page is between the pointer and its cards.
        let lit = match input {
            Input::Finger(finger) if finger.phase == FingerPhase::Moved => Some((finger.x, finger.y)),
            Input::Finger(_) => None,
            _ => self.hands.pointer,
        };
        let lights = app.faces.lights();
        lights.held_at(lit);
        lights.point(lit.filter(|_| !app.covered() || app.top_dialog().is_some_and(Dialog::shows_cards)));
        outcome.redraw |= notes::tick(app, time) | app.aloud.tick(time) | searched;
        // What a dialog turns by itself holds still under the pointer.
        let pointer = self.pointer().filter(|_| !app.builder.form.touch());
        let on = pointer.and_then(|(x, y)| drawn.placed.pressed(x, y));
        let rested = on.is_some_and(|(press, _)| press.name != VEIL);
        outcome.redraw |= app.with_dialog(|dialog, app| (After::Stays, dialog.lives(app, rested, time))) == Some(true);
        outcome.redraw |= operator::tick(app, time);
        if let Some(before) = before.filter(|before| *before != deck(app)) {
            // Said by the note there is of it, or else to whoever listens alone.
            let (cards, groups) = (before.0 != app.builder.deck, before.1 != app.builder.groups);
            if app.listened && app.builder.toast == noted && (cards || groups) {
                app.says(&app.builder.changed_from(&before.0, groups));
            }
            outcome.edited = true;
            outcome.redraw = true;
        }
        outcome
    }

    /// One of the desk's actions done now, whoever asks (`NeueHolders.run`): all it leads to is done with it, and a change of
    /// the deck is an edit like any other.
    pub fn act(&mut self, app: &mut App, drawn: &Drawn<'_>, action: DeskAction, time: i64) -> Outcome {
        self.does(app, drawn, &|app: &mut App| app.run(action), time)
    }

    /// The palette's row that says `words`, in any case (improvement 28); else the words of those that are nearest.
    pub fn command(&self, app: &App, words: &str) -> Result<palette::Command, Vec<String>> {
        let asked = neue_core::kotlin::trim(words).to_lowercase();
        let rows = self.commands(app);
        if let Some(row) = rows.iter().find(|row| row.label.to_lowercase() == asked) {
            return Ok(row.clone());
        }
        let near = |row: &&palette::Command| asked.split(' ').any(|word| word.chars().count() > 2 && row.answers(word));
        Err(rows.iter().filter(near).map(|row| row.label.clone()).collect())
    }

    /// Every row of the palette with nothing typed.
    pub fn commands(&self, app: &App) -> Vec<palette::Command> {
        commands::commands(app, &self.pages, self.on, "")
    }

    /// `deed` done with no key pressed, as one of the desk's actions is ([`Shell::act`]).
    pub fn does(&mut self, app: &mut App, drawn: &Drawn<'_>, deed: &dyn Fn(&mut App), time: i64) -> Outcome {
        let deck = |app: &App| (app.builder.deck.clone(), app.builder.groups.clone(), app.builder.groups_on);
        let before = deck(app);
        deed(app);
        let mut outcome = Outcome::default();
        self.follow(app, drawn, time, &mut outcome);
        outcome.redraw |= self.one_field(app);
        outcome.redraw |= crate::lounge::center::follow(app) | crate::lounge::guest::follow(app);
        if before != deck(app) {
            outcome.edited = true;
            outcome.redraw = true;
        }
        outcome
    }

    /// What the window and the page on show make of an input.
    fn hears(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        match input {
            Input::Moved(x, y) => self.moved(app, drawn, (x, y), time),
            Input::Pressed(x, y, button, shift) => self.pressed(app, drawn, ((x, y), button, shift), time),
            Input::Released(x, y, button) => self.released(app, drawn, ((x, y), button), time),
            Input::Left => self.left(app, drawn, time),
            Input::Lost => self.lost(app, drawn, time),
            Input::Wheel(wheel) => self.wheel(app, drawn, wheel, time),
            Input::Finger(finger) => self.finger(app, drawn, finger, time),
            // What was chosen on a page is the newest thing chosen: a press in a field lets it go.
            Input::Key("c", true, false, false) if app.menu.is_none() && choosing::copy(app) => Outcome::done(),
            Input::Key(key, ctrl, _, alt) | Input::Again(key, ctrl, _, alt) => {
                let newer = writes(key, ctrl) && self.field(app).is_some() && choosing::written(app);
                let mut outcome = self.key(app, drawn, input, time);
                outcome.redraw |= newer;
                self.arrowed(app, key, outcome.handled && !(ctrl || alt));
                if ["up", "down"].contains(&key) && outcome.handled {
                    self.walked = self.field(app).map(|said| (app.palette.is_some(), said.to_string()));
                }
                outcome
            }
            Input::LetGo(key) => self.let_go(app, key),
            Input::Chosen(action) => self.chosen(app, drawn, action, time),
            Input::Typed(_) | Input::Query(_) => {
                let field = self.field(app).is_some();
                let mut outcome = match input {
                    Input::Query(words) => self.said(app, drawn, words, time),
                    Input::Typed(words) => self.typed(app, drawn, words, time),
                    _ => return Outcome::default(),
                };
                outcome.redraw |= field && outcome.handled && choosing::written(app);
                outcome
            }
            Input::Asked(does, ask) => self.asked_of(app, drawn, (does, ask), time),
            Input::Holding(held) => {
                app.holding = held;
                self.shown_mut().input(app, drawn, input, time)
            }
            Input::Tick => {
                app.faces.lights().step(time);
                let mut outcome = self.held_still(app, drawn, time);
                outcome.redraw |= self.zen_ticks(app, drawn, time);
                outcome.redraw |=
                    app.with_dialog(|dialog, app| (dialog::After::Stays, dialog.tick(app, time))).unwrap_or_default();
                // Before anything that ends with them looks for itself: what was at work is said.
                outcome.redraw |= crate::ai::hands::follows_the_switches(app);
                // The other player moves whatever page is on show.
                outcome.redraw |= crate::pages::duel::net::hear(app);
                outcome.redraw |= crate::lounge::center::hear(app);
                // A line made again turns to the duel's page, whichever is on show.
                outcome.redraw |= crate::mapper::follow(app);
                outcome.redraw |= crate::pages::duel::matches::hear(app);
                // What a tool does to the deck is an edit, saved as the person's own is.
                let deck = |app: &App| (app.builder.deck.clone(), app.builder.groups.clone(), app.builder.groups_on);
                let before = crate::tools::asked(app).then(|| deck(app));
                outcome.redraw |= crate::ai::joined::hear(app);
                outcome.edited |= before.is_some_and(|before| before != deck(app));
                outcome.redraw |= stage::tick(app, drawn, time);
                // Pictures come whatever page is on show, and what waited for them is made then.
                outcome.redraw |= crate::art_library::hear(app, time);
                outcome.redraw |= crate::reader::exports::hear(app);
                outcome.redraw |= crate::study::hear(app);
                outcome.redraw |= crate::lab::hear(app);
                outcome.redraw |= crate::ai::recheck::hear(app);
                outcome.redraw |= crate::seminars::hear(app);
                // A run ends whatever page is on show.
                outcome.redraw |= crate::world::hear(app);
                // And so does an answer arrive.
                outcome.redraw |= crate::ai::hands::hear(app);
                outcome.redraw |= crate::ai::hands::plays(app, drawn, time);
                outcome.with(self.shown_mut().input(app, drawn, input, time));
                outcome
            }
        }
    }

    /// Does what was asked for while something else was being done: the actions, in order, then the page turned to.
    fn follow(&mut self, app: &mut App, drawn: &Drawn<'_>, time: i64, outcome: &mut Outcome) {
        let left = opened::before_what_ai_left(app);
        // An action may ask for another; one that asks for itself stops here.
        for _ in 0..8 {
            let doing = app.take_doing();
            if doing.is_empty() {
                break;
            }
            for action in doing {
                outcome.with(self.run_at(app, drawn, action, time));
            }
        }
        // A field's own menu does what its keys do.
        if let Some(key) = app.editing.take() {
            outcome.with(self.hears(app, drawn, Input::Key(key, true, false, false), time));
        }
        // What a page turned to puts away may ask for a page of its own.
        for _ in 0..2 {
            let Some((page, about)) = app.take_going() else { break };
            self.go(app, page, about.as_deref());
            outcome.redraw = true;
        }
        if let Some(before) = left {
            opened::did_what_ai_left(app, &before);
        }
        app.follow_builder();
        app.builder.follow_selection();
        outcome.redraw |= app.follow_rules();
    }

    /// Before the window is laid out at `size`: what follows what the app holds and needs nothing of where things stand, so that the page
    /// is not laid out once without it and then again ([`Page::prepare`]).
    pub fn prepare(&mut self, app: &mut App, size: (i32, i32)) {
        app.builder.fetching = app.syncing;
        app.builder.no_cards.clone_from(&app.pool.why);
        crate::own_art::dress(app);
        app.prepare_dialogs(size);
        self.shown_mut().prepare(app);
    }

    /// The page come back to from under Chessy, who had the whole window, told where the pointer has gone since: what it said of the card
    /// it left stood there until the pointer moved again. Whether that changes anything.
    fn comes_back(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let covers = stage::covers(app);
        if !std::mem::replace(&mut self.before.under_her, covers) || covers {
            return false;
        }
        let time = app.time;
        let outcome = match self.hands.pointer {
            Some(at) if !app.builder.form.touch() => self.moved(app, drawn, at, time),
            _ => self.left(app, drawn, time),
        };
        outcome.redraw || outcome.repaint
    }

    /// After the window is laid out again: what is under a pointer that did not move. Whether that changes what is drawn.
    pub fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        self.within_reach(app, drawn);
        let led = self.focus.goes(drawn.placed);
        // However the card opened large was closed, the next one opens at its top (B1274).
        if app.desk.viewing.is_none() {
            app.scrolls.remove(crate::viewer::SCROLL);
        }
        // The words by the pointer are drawn over the page as it is painted, and move nothing of it.
        self.rest(app, drawn);
        let dressed = crate::own_art::dress(app);
        // The whole field first, then the line its caret is on where it is taller than what the page shows.
        let moved = self.follow_field(app, drawn) | self.raise_page(app, drawn) | self.follow_caret(app, drawn);
        let over = app.settle_dialogs(drawn);
        let panel = crate::ai::hands::settle(app) | face::settle(app, drawn);
        let at = self.pointer().filter(|_| !app.covered() && !app.builder.form.touch());
        let rests = at.is_some_and(|at| self.shown_mut().rests(app, drawn, at));
        let back = self.comes_back(app, drawn);
        let settled = self.shown_mut().settle(app, drawn) || back;
        let stood = app.keys_on.take().filter(|_| !app.covered());
        let stood = stood.is_some_and(|(name, text)| self.stand(app, drawn, &name, text).redraw);
        settled || stood || rests || led || dressed || moved || over || panel
    }

    /// A box whose words grew shorter stands at their end from now on (`ScrollState.maxValue`): it is drawn there already, and
    /// slid on down as they grew again. One given more room keeps its place for when the room goes, as in immersive mode.
    fn within_reach(&mut self, app: &mut App, drawn: &Drawn<'_>) {
        for (name, at) in &mut app.scrolls {
            let (Some((_, most)), Some(seen)) = (drawn.placed.scroll(name), drawn.placed.whole(name)) else { continue };
            let room = (seen[3] - seen[1]).round() as i32;
            if self.rooms.insert(name.clone(), room) == Some(room) {
                *at = at.min(most.max(0) as f32);
            }
        }
    }

    /// A field scrolled to its caret when that moved out of sight, or was written at there, as `BasicTextField` scrolls: never while
    /// it stands still, so the wheel may look elsewhere. Whether it scrolled.
    fn follow_caret(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let boxes = drawn.placed.caret_in();
        let stands = self.stands(app);
        let wrote = std::mem::replace(&mut self.wrote, stands) != stands;
        // In a box round another the caret stands elsewhere as the one inside is scrolled, and has moved nowhere for that.
        let mut inside = 0;
        let was: Vec<CaretIn> = boxes
            .iter()
            .map(|one| {
                let was = CaretIn { top: one.top + inside, foot: one.foot + inside, ..one.clone() };
                inside += drawn.placed.scroll(&one.name).map_or(0, |(at, _)| at);
                was
            })
            .collect();
        if was == self.caret && !wrote {
            return false;
        }
        // Each box outside brings into sight what the ones inside it have moved.
        let (mut moved, mut followed) = (0, false);
        for CaretIn { name, top, foot, room } in boxes {
            let at = app.scrolled(&name);
            let to = CaretIn { name: String::new(), top: top - moved, foot: foot - moved, room }.follows(at);
            // No further than the box goes: a pixel more, lost in the rounding, would be asked for without end.
            let most = drawn.placed.scroll(&name).map_or(to, |(_, most)| most.max(at));
            let to = to.min(most);
            if to != at {
                app.scrolls.insert(name, to as f32);
                (moved, followed) = (moved + to - at, true);
            }
        }
        // What moved is looked at once more where it stands: a box held to its end moves less than it was asked to.
        self.caret = if followed { Vec::new() } else { was };
        followed
    }

    /// A finger's field scrolled into what the soft keyboard leaves of the page, when it takes the keys, when the keyboard
    /// comes and when the box it scrolls in is given another size; never after, so the page may be read away from it, and is
    /// not drawn back by a keyboard that is up and only changes its height (B1343). Whether that moved anything.
    fn follow_field(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let page = self.shown();
        let typing = page
            .typing(app)
            .map(Cow::from)
            .or_else(|| page.typing_over(app))
            .filter(|_| app.builder.form.touch() && !app.covered())
            .map(Cow::into_owned);
        // Every box round it that scrolls down, whole: one inside another is cut as the other is scrolled, and has not changed.
        let round = typing.as_ref().and_then(|name| drawn.placed.standing("scroll:", name)).unwrap_or_default();
        let mut lists: Vec<_> = round.into_iter().filter(|(list, ..)| !pointer::flat(list)).collect();
        // What of a box lies behind the keyboard is not in sight.
        let clear = (drawn.placed.bounds.height - app.ime) as f32;
        for (_, seen, _) in &mut lists {
            seen[3] = seen[3].min(clear).max(seen[1]);
        }
        let size = |r: &[f32; 4]| ((r[2] - r[0]).round() as i32, (r[3] - r[1]).round() as i32);
        let sizes = lists.iter().map(|(_, r, _)| size(r)).collect();
        let now = typing.map(|name| Followed { name, ime: app.ime, sizes });
        // Read away from: drawn on since it was brought there, and out of sight while nothing round it changed.
        let stood = |app: &App| lists.iter().map(|(list, ..)| app.scrolled(list)).collect::<Vec<_>>();
        let inside = |(_, seen, at): &(String, [f32; 4], [f32; 4])| {
            at[3].min(seen[3]) - at[1].max(seen[1]) >= (at[3] - at[1]) / 2.0
        };
        if now == self.followed {
            self.away = stood(app) != self.brought && !lists.iter().all(inside);
            return false;
        }
        let up = |of: &Option<Followed>| of.as_ref().filter(|at| at.ime > 0).map(|at| at.name.clone());
        let same = up(&now).is_some() && up(&now) == up(&self.followed);
        self.followed = now;
        // A keyboard that is up and only changes its height does not draw the page back.
        if same && self.away {
            return false;
        }
        // From the inside out: what a box moves the field by, the ones round it need not.
        let (mut up, mut moved) = (0.0, false);
        for (list, seen, field) in lists.iter().rev() {
            let Some((_, most)) = drawn.placed.scroll(list) else { continue };
            let (top, foot, was) = (field[1] - up, field[3] - up, app.scrolled(list));
            let by = match () {
                () if top < seen[1] => top - seen[1],
                () if foot > seen[3] => (foot - seen[3]).min(top - seen[1]),
                () => continue,
            };
            app.scrolls.insert(list.clone(), (was as f32 + by).clamp(0.0, most.max(0) as f32));
            let by = app.scrolled(list) - was;
            (up, moved) = (up + by as f32, moved || by != 0);
        }
        (self.brought, self.away) = (stood(app), false);
        moved
    }

    /// A phone lying down has some 160 dp over its keyboard, and a field its page does not scroll was squeezed to nothing there, or
    /// lay under the keyboard: the page keeps its height, and is raised until the field is clear (Android does it for Kotlin's
    /// window). It stands still under a finger or a button that is down, or the tap that puts the keyboard away was a drag of what it
    /// is on. Whether it moved.
    fn raise_page(&mut self, app: &App, drawn: &Drawn<'_>) -> bool {
        if self.raised.is_some() && (!self.hands.on.is_empty() || self.hands.button.is_some()) {
            return false;
        }
        let form = app.builder.form;
        // On another, only what its page makes no room for: the rest is as high as the keyboard leaves it (B1298).
        let raises = form == (Form::Phone { tall: false }) || form.touch() && self.shown().typing(app).is_none();
        let name = self.shown().raised_for(app).filter(|_| raises && app.ime > 0 && !app.covered());
        let scrolls = |name: &&str| {
            let round = drawn.placed.standing("scroll:", name).unwrap_or_default();
            round.iter().any(|(list, ..)| !pointer::flat(list))
        };
        let field = name.filter(|name| !scrolls(name)).and_then(|name| drawn.placed.whole(name));
        let clear = drawn.placed.bounds.height - app.ime;
        let to = field.and_then(|[_, top, _, foot]| match self.raised {
            Some(by) => Some((foot.ceil() as i32 + by - clear).clamp(0, app.ime)),
            // Its page is as high as what the keyboard leaves: once it has its own height, the field stands where it does.
            None => (foot - top < CLEAR / 2.0 * drawn.density || foot > clear as f32).then_some(0),
        });
        std::mem::replace(&mut self.raised, to) != to
    }

    /// When a tick is next wanted, at `time` on the clock the inputs are on: a note that is to go, what the page on show was
    /// asked for, or, while somebody is there, what moves on it by itself. None while nothing does.
    pub fn wakes(&self, app: &App, time: i64) -> Option<i64> {
        let page = self.shown();
        let zen = Zen::wakes(app, self.on, time);
        let ambient = page.ambient(app).filter(|at| app.ambient.awake(time.max(*at)));
        let dialog = app.top_dialog().and_then(|dialog| dialog.ambient(app));
        let dialog = dialog.filter(|at| app.ambient.awake(time.max(*at)));
        let menu = self.holds_until();
        // The light on its way across a card is a step further every frame.
        let light = app.faces.lights().moving().then_some(i64::MIN);
        [
            app.notes.next(app.builder.toast.as_ref(), app.listened),
            app.aloud.next(),
            page.wakes(app),
            crate::ai::hands::wakes(app),
            ambient,
            dialog,
            menu,
            light,
            stage::wakes(app, time),
            zen,
            operator::next(app),
            face::wakes(app, time),
            app.top_dialog().and_then(Dialog::wakes),
            crate::offline::wakes(app),
        ]
        .into_iter()
        .flatten()
        .min()
    }
}

/// The bar out over the page in immersive mode, on the window's paper.
fn held_over(kit: &Kit, bar: Node, width: i32) -> Node {
    let paper = Modifier::Ground(Ground::Paper(kit.colors.paper));
    over_all((0, 0), bar.outside(vec![Modifier::Width(width), Modifier::Press(Press::hold()), paper]))
}

/// A page in its `room` between the index and Ai's panel, the last `wide` pixels of the window's `within`, where either stands
/// beside it.
fn side_by_side((within, room): (i32, Room), index: Option<Node>, body: Node, (wide, ai): (i32, Option<Node>)) -> Node {
    let (mut places, mut row) = (Vec::new(), Vec::new());
    if let Some(index) = index {
        places.push((0, 0));
        row.push(index);
    }
    places.push((room.left, 0));
    row.push(body.outside(vec![Modifier::Width(room.width), Modifier::Height(room.height)]));
    if let Some(ai) = ai {
        places.push((within - wide, 0));
        row.push(ai.outside(vec![Modifier::Width(wide), Modifier::Height(room.height)]));
    }
    Node::place(places, row).with(Modifier::FillMaxWidth)
}

/// The least a page beside Ai's panel is given, and the least the panel is, in dp.
const BESIDE_AI: f32 = 320.0;

/// How wide Ai's panel is beside a page, of the `room` pixels they share: as it was dragged, whatever size the window is drawn
/// at, while that leaves the page a phone's width. Where there is no room for both it has it all, as on a phone.
fn ai_width(kit: &Kit, app: &App, room: i32) -> i32 {
    let settings = app.settings();
    let left = room - kit.px(BESIDE_AI);
    if left < kit.px(BESIDE_AI) { room } else { kit.px(settings.ai.panel_width / settings.scale).min(left) }
}

/// How much of the last `tall` pixels of the window the soft keyboard takes: all it stands over, but for a field's room left at
/// the top. A tablet's lying down takes more than half.
pub(crate) fn over(kit: &Kit, app: &App, tall: i32) -> i32 {
    app.ime.clamp(0, (tall - kit.px(CLEAR)).max(0))
}

/// A field that was brought into sight, how much of the window the soft keyboard had then, and the sizes of the boxes the field
/// scrolls in.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Followed {
    name: String,
    ime: i32,
    sizes: Vec<(i32, i32)>,
}

/// What is called `name` scrolled into sight in the box `list`, by as little as shows it whole (`bringIntoView`). Whether
/// that moved it.
pub(crate) fn bring(app: &mut App, drawn: &Drawn<'_>, list: &str, name: &str) -> bool {
    let placed = drawn.placed;
    let Some((_, most)) = placed.scroll(list) else { return false };
    let (Some(seen), Some(row)) = (placed.whole(list), placed.whole(name)) else { return false };
    let was = app.scrolled(list);
    let by = match () {
        () if row[1] < seen[1] => row[1] - seen[1],
        () if row[3] > seen[3] => (row[3] - seen[3]).min(row[1] - seen[1]),
        () => return false,
    };
    let to = (was as f32 + by).clamp(0.0, most as f32);
    app.scrolls.insert(list.to_string(), to);
    app.scrolled(list) != was
}

/// Whether a key may act on the cards found, rather than write the search: a chord, and the keys that move and choose.
fn acts(input: Input<'_>) -> bool {
    const KEYS: [&str; 12] =
        ["enter", "escape", "tab", "delete", "up", "down", "left", "right", "pageup", "pagedown", "home", "end"];
    match input {
        Input::Key(key, ctrl, _, alt) | Input::Again(key, ctrl, _, alt) => ctrl || alt || KEYS.contains(&key),
        Input::Chosen(_) => true,
        _ => false,
    }
}

/// Whether a key writes in the field that has the keys, moves its caret or chooses in it.
fn writes(key: &str, ctrl: bool) -> bool {
    const PLAIN: [&str; 8] = ["left", "right", "home", "end", "up", "down", "backspace", "delete"];
    PLAIN.contains(&key) || ctrl && ["a", "v", "x", "y", "z"].contains(&key)
}

/// The dialogs that stand so, each by its place among them all, the newest last; not one another stands in the place of.
fn standing(app: &App, so: impl Fn(Stands) -> bool) -> impl Iterator<Item = (usize, &dyn Dialog)> {
    let gone = |at: usize| app.dialogs.get(at + 1).is_some_and(|next| next.replaces());
    let all = app.dialogs.iter().map(AsRef::as_ref).enumerate();
    all.filter(move |(at, dialog)| so(dialog.stands()) && !gone(*at))
}

/// `node` with its corner at `at`, over the whole window.
fn over_all(at: (i32, i32), node: Node) -> Node {
    Node::place(vec![at], vec![node]).with(Modifier::FillMaxSize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::{BuilderState, Form};
    use crate::faces::Faces;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;
    use neue_kit::fonts::Fonts;
    use neue_kit::tokens::Look;

    fn app() -> App {
        let builder = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        App::new(builder, Faces::new())
    }

    fn kit(density: f32) -> Kit {
        Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), density)
    }

    /// What the window says of itself, in order.
    fn said(shell: &Shell, app: &App, (width, height): (i32, i32), density: f32) -> Vec<String> {
        shell.lay_out(&kit(density), app, width, height).readings().into_iter().map(|r| r.value).collect()
    }

    #[test]
    fn every_page_there_is_opens_under_its_own_name() {
        let (mut shell, mut app) = (Shell::new(), app());
        for page in PageId::ALL {
            shell.go(&mut app, page, None);
            assert_eq!(shell.page(), page);
            let words = said(&shell, &app, (1280, 800), 1.0);
            assert!(words.contains(&page.title().to_string()), "{page:?}: {words:?}");
            assert_eq!(page.numeral().is_none(), page == PageId::Settings);
        }
        app.builder.form = Form::Phone { tall: true };
        shell.go(&mut app, PageId::Decks, None);
        let words = said(&shell, &app, (1080, 2340), 3.0);
        assert!(words.iter().any(|w| w == "02") && words.iter().any(|w| w == "Decks"), "{words:?}");
    }

    /// A page that writes down what it was asked, and turns to Prep when it is ticked.
    struct Diary;

    #[derive(Default)]
    struct Lines(Vec<String>);

    impl Held for Lines {
        fn make(_: &App) -> Self {
            Lines::default()
        }
    }

    impl Page for Diary {
        fn id(&self) -> PageId {
            PageId::Decks
        }
        fn body(&self, kit: &Kit, _: &App, room: Room) -> Node {
            kit.words(&format!("{room:?}"), false, false)
        }
        fn open(&mut self, app: &mut App, about: Option<&str>) {
            app.with(|lines: &mut Lines, _| lines.0.push(format!("open {about:?}")));
        }
        fn close(&mut self, app: &mut App) {
            app.with(|lines: &mut Lines, _| lines.0.push("close".into()));
        }
        fn input(&mut self, app: &mut App, _: &Drawn<'_>, _: Input<'_>, _: i64) -> Outcome {
            app.go(PageId::Prep, Some("an event".into()));
            Outcome::default()
        }
        fn bar<'a>(&'a self, _: &'a Kit, _: &'a App, _: Room) -> Bar<'a> {
            Bar::Claim(Claim { subject: Some("Subject".into()), detail: Some("Detail".into()), ..Claim::default() })
        }
    }

    #[test]
    fn a_page_opens_when_it_is_turned_to_and_closes_when_it_is_left() {
        let (mut shell, mut app) = (Shell::new().with_page(Box::new(Diary)), app());
        app.go(PageId::Decks, Some("a deck".into()));
        let placed = shell.lay_out(&kit(1.0), &app, 1920, 1080);
        let drawn = Drawn { placed: &placed, size: (1920, 1080), density: 1.0 };
        assert!(shell.input(&mut app, &drawn, Input::Left, 0).redraw, "the page asked for is drawn");
        // Its room is the window less the bar, and its subject stands three modules in.
        let placed = shell.lay_out(&kit(1.0), &app, 1920, 1080);
        let read = |words: &str| placed.readings().into_iter().find(|r| r.value == words).map(|r| r.bounds);
        assert!(read("Room { left: 0, top: 48, width: 1920, height: 1032 }").is_some());
        assert_eq!(read("Subject").map(|b| b.x), Some(400));
        assert!(read("Detail").is_some());
        shell.go(&mut app, PageId::Decks, None);
        let drawn = Drawn { placed: &placed, size: (1920, 1080), density: 1.0 };
        shell.input(&mut app, &drawn, Input::Tick, 0);
        assert_eq!(shell.page(), PageId::Prep);
        let lines = &app.held::<Lines>().expect("the diary").0;
        assert_eq!(lines, &["open Some(\"a deck\")", "close"], "turning to the page on show opens nothing again");
    }
}
