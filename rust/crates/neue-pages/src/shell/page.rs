//! What a page is to the window (`NeueApp.kt`'s `when (page)`, `BarSlot.kt`): one value the shell knows, and nothing the
//! shell knows about it but what is here. The list of them is [`crate::pages::all`].

use std::borrow::Cow;

use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::input::key_chord::KeyChord;
use neue_kit::kit::Kit;
use neue_kit::layout::{Node, Placed};
use neue_kit::text::Caret;

use super::app::App;
use super::field::Field;
use super::menu::Row;
use super::palette::Command;
use crate::desk::{Ask, Input, Outcome};

/// The pages, in the index's order (`Page`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PageId {
    /// `01`, home.
    Builder,
    /// `02`.
    Decks,
    /// `03`.
    Siding,
    /// `04`.
    Format,
    /// `05`.
    Prep,
    /// `06`.
    Present,
    /// `07`.
    Duel,
    /// `08`.
    World,
    /// `09`.
    Shootout,
    /// `10`.
    Mapper,
    /// Without a numeral, at the index's foot.
    Settings,
}

impl PageId {
    /// Every page, in the index's order.
    pub const ALL: [PageId; 11] = [
        PageId::Builder,
        PageId::Decks,
        PageId::Siding,
        PageId::Format,
        PageId::Prep,
        PageId::Present,
        PageId::Duel,
        PageId::World,
        PageId::Shootout,
        PageId::Mapper,
        PageId::Settings,
    ];

    /// Its numeral in the index, two figures; none for Settings (`Page.numeral`).
    pub fn numeral(self) -> Option<&'static str> {
        Some(match self {
            PageId::Builder => "01",
            PageId::Decks => "02",
            PageId::Siding => "03",
            PageId::Format => "04",
            PageId::Prep => "05",
            PageId::Present => "06",
            PageId::Duel => "07",
            PageId::World => "08",
            PageId::Shootout => "09",
            PageId::Mapper => "10",
            PageId::Settings => return None,
        })
    }

    /// Its name (`Page.title`).
    pub fn title(self) -> &'static str {
        match self {
            PageId::Builder => "Builder",
            PageId::Decks => "Decks",
            PageId::Siding => "Siding",
            PageId::Format => "Format",
            PageId::Prep => "Prep",
            PageId::Present => "Present",
            PageId::Duel => "Duel",
            PageId::World => "World",
            PageId::Shootout => "Shootout",
            PageId::Mapper => "Mapper",
            PageId::Settings => "Settings",
        }
    }

    /// What a person does there, in a few words: beside its name in the index and in a phone's More, and nowhere else
    /// (`docs/usability/first-deck.md`: strangers wavered between Prep and Duel for a practice hand). Not Kotlin's.
    pub fn does(self) -> &'static str {
        match self {
            PageId::Builder => "Build and change a deck",
            PageId::Decks => "Every deck you keep",
            PageId::Siding => "What to swap between games",
            PageId::Format => "The decks you expect to face",
            PageId::Prep => "Get ready for a tournament",
            PageId::Present => "Show a deck as slides",
            PageId::Duel => "Play, or draw a practice hand",
            PageId::World => "Charts and small programs of your own",
            PageId::Shootout => "Which cards make good opening hands",
            PageId::Mapper => "The boards a deck can make",
            PageId::Settings => "",
        }
    }
}

/// Where a page is drawn: the window less the bar and what stands beside the page, in the window's pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    /// From the window's left edge: past the rail when it is pinned.
    pub left: i32,
    /// From the window's top edge: past the bar.
    pub top: i32,
    /// Width.
    pub width: i32,
    /// Height.
    pub height: i32,
}

/// The window as it was last laid out, for finding what a press is on.
pub struct Drawn<'a> {
    /// Everything in it, placed: a page's own names are found among them ([`Placed::hit`], [`Placed::targets`]).
    pub placed: &'a Placed,
    /// The window's size, in pixels.
    pub size: (i32, i32),
    /// Pixels a dp.
    pub density: f32,
}

/// How far under what opened it a menu stands (`Offset(0f, 4f)`), in pixels whatever the density.
const BELOW: f32 = 4.0;

impl Drawn<'_> {
    /// Where a menu opened from the thing to press called `name` stands: under it, at its start.
    pub fn below(&self, name: &str) -> (f32, f32) {
        let at = self.placed.press_at(name).unwrap_or_default();
        (at[0], at[3] + BELOW)
    }

    /// Where a value's own choices stand (`Choice.menu`): a line under it, their words under its words.
    pub fn under_choice(&self, name: &str) -> (f32, f32) {
        let at = self.placed.press_at(name).unwrap_or_default();
        (at[0] - 16.0 * self.density, at[3])
    }
}

/// The bar's content as a page draws it itself, given how much room there is for it, in dp.
pub type Items<'a> = Box<dyn FnOnce(f32) -> Node + 'a>;

/// What a page puts in the window's one bar.
pub enum Bar<'a> {
    /// Its subject and its actions, which the bar draws (`BarSlot.Claim`, `PageHeader`): what a page says unless its bar is
    /// all its own.
    Claim(Claim),
    /// Its own items in the bar (the builder, a duel, the World).
    Own {
        /// Where the page's subject starts, in the window's pixels, when the items start with one (`barEdge`).
        edge: Option<i32>,
        /// The items.
        items: Items<'a>,
        /// Whether the bar keeps Full screen at its end; a page whose own row carries it leaves it out.
        switches: bool,
    },
}

/// A page's subject in the bar and what stands with it (`BarSlot.Claim`). With nothing said the bar is where you are, alone.
#[derive(Default)]
pub struct Claim {
    /// In Title, from the deck's pane edge.
    pub subject: Option<String>,
    /// After it, in Label quiet.
    pub detail: Option<String>,
    /// After that: tabs.
    pub after: Vec<Node>,
    /// On the right.
    pub actions: Vec<Node>,
}

/// The pointer over a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pointer {
    /// The app's own triangle.
    #[default]
    Triangle,
    /// The system's arrow (`CursorMode.NATIVE`), under a mark of the page's own.
    System,
    /// None.
    Hidden,
}

/// A window of a page's own beside the app's: the slides, while this one is the presenter's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Beside {
    /// What it is called.
    pub title: &'static str,
    /// Whether it covers another screen, with no frame, and the keys stay here; else it is an ordinary one.
    pub covers: bool,
    /// The pointer over it.
    pub pointer: Pointer,
}

/// A page's own rows in a phone's More (`phoneMenu`).
#[derive(Default)]
pub struct More {
    /// Before everything else.
    pub first: Vec<Row>,
    /// Whether what follows them stands apart.
    pub apart: bool,
    /// After the other pages and before the deck's.
    pub then: Vec<Row>,
    /// After New deck and before its files.
    pub last: Vec<Row>,
}

/// What of a press is held: its name starts so, and what it does begins as it goes down and ends as it comes up.
pub const HOLD: &str = "hold:";

/// What is held down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold<'a> {
    /// The key of a row that is held.
    Key(DeskAction),
    /// The press of this name, which starts with [`HOLD`].
    Press(&'a str),
}

/// A page. All of it is optional but what it is and how it is drawn; a page says only what it needs.
///
/// Drawing reads the app and changes nothing. What a press, a key or a wheel changes is changed in [`Page::input`],
/// [`Page::run`] and [`Page::chose`], and what is drawn follows from it.
///
/// What is pressed is a name: a node says it with [`neue_kit::press::Press`], and [`Page::chose`] is told when the press
/// comes up on it, whatever pressed it. The window keeps the names that start `shell:` and `menu:`, scrolls every box
/// called `scroll:…`, and says the captions and the tips; a finger that strays from what it came down on in a box called
/// `swipe:…` is handed to [`Page::input`] from where it came down; what says it is
/// [`handed`](neue_kit::press::Press::handed) is that from the press itself; what stands over a `scroll:…` box without
/// being in it is a box called `scroll:wall:…`; a page's own names start with whatever it likes.
pub trait Page {
    /// Which page it is.
    fn id(&self) -> PageId;

    /// The page laid out in `room`. It is drawn before its bar.
    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node;

    /// What it puts in the window's bar, on a desk or a tablet.
    fn bar<'a>(&'a self, _kit: &'a Kit, _app: &'a App, _room: Room) -> Bar<'a> {
        Bar::Claim(Claim::default())
    }

    /// Its own part of a phone's bar, `room` dp wide, in place of its numeral and its name.
    fn phone_bar(&self, _kit: &Kit, _app: &App, _room: f32) -> Option<Node> {
        None
    }

    /// Its own rows in a phone's More; a menu one of them opens stands `at` the same place.
    fn more(&self, _app: &App, _at: (f32, f32)) -> More {
        More::default()
    }

    /// Its own rows in the palette, `here` while it is the page on show. Elsewhere the window says the page's name where
    /// a row says its keys.
    fn commands(&self, _app: &App, _here: bool) -> Vec<Command> {
        Vec::new()
    }

    /// How many it holds, in the index beside its name.
    fn count(&self, _app: &App) -> Option<String> {
        None
    }

    /// What it draws over the whole window, `window` pixels: a card in the air.
    fn over(&self, _kit: &Kit, _app: &App, _window: (i32, i32)) -> Vec<Node> {
        Vec::new()
    }

    /// Whether it has the whole window, and what it draws [`over`](Page::over) it is all there is but the dialogs, the menus and the
    /// notes: a presentation being shown.
    fn fills(&self, _app: &App) -> bool {
        false
    }

    /// The pointer over what it draws.
    fn pointer(&self, _app: &App) -> Pointer {
        Pointer::Triangle
    }

    /// The window it has beside the app's, while it wants one.
    fn beside(&self, _app: &App) -> Option<Beside> {
        None
    }

    /// That window, so many pixels wide and high.
    fn beside_drawn(&self, _kit: &Kit, _app: &App, _size: (i32, i32)) -> Node {
        Node::space()
    }

    /// A pointer or a finger on that window, so many pixels large; a key there is this window's.
    fn beside_input(&mut self, _app: &mut App, _input: Input<'_>, _size: (i32, i32)) -> Outcome {
        Outcome::default()
    }

    /// That window was closed by the person.
    fn beside_closed(&mut self, _app: &mut App) {}

    /// Something of its own was pressed, by its name.
    fn chose(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _name: &str) -> Outcome {
        Outcome::default()
    }

    /// The menu of something of its own was asked for, `at` a point of the window: a right-click, or a finger held on what
    /// said it has one ([`Press::with_menu`](neue_kit::press::Press::with_menu)), or on anything standing on it.
    fn menu(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _name: &str, _at: (f32, f32)) -> Outcome {
        Outcome::default()
    }

    /// A key this page has the use of before the table of keys is read, where the keys are its own: what it is held for.
    fn holds(&self, _app: &App, _chord: &KeyChord<'_>) -> Option<DeskAction> {
        None
    }

    /// What lasts as long as it is held, taken hold of or let go of. None where it is not this page's.
    fn hold(&mut self, _app: &mut App, _what: Hold<'_>, _down: bool) -> Option<Outcome> {
        None
    }

    /// The middle button came up on something of its own it went down on.
    fn middle(&mut self, _app: &mut App, _name: &str) -> Outcome {
        Outcome::default()
    }

    /// A press or a first finger came down at `at` while nothing stands over the page, before anything takes it, `on` the
    /// name of what is there: a window that comes forward whatever in it is pressed. The press goes on to do what it does.
    fn touched(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _on: Option<&str>, _at: (f32, f32)) -> Outcome {
        Outcome::default()
    }

    /// A pointer, a finger, the wheel, typing or a tick the window's own chrome did not take, `time` in milliseconds on any
    /// steady clock.
    fn input(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _input: Input<'_>, _time: i64) -> Outcome {
        Outcome::default()
    }

    /// Before the page is laid out: what it takes over from what the app holds, where that asks nothing of where things stand.
    /// [`Page::settle`] asks it again.
    fn prepare(&mut self, _app: &mut App) {}

    /// After the page is laid out again: what is under the pointer at `_at`, which did not move, though what was there may have.
    /// Whether that changes what is drawn.
    fn rests(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _at: (f32, f32)) -> bool {
        false
    }

    /// The page after it is laid out again, whatever is under the pointer. Whether that changes what is drawn.
    fn settle(&mut self, _app: &mut App, _drawn: &Drawn<'_>) -> bool {
        false
    }

    /// When it next wants [`Input::Tick`], on the clock [`Page::input`] is given: a press held long enough to be a hold, a
    /// die in the air, a take playing. Any time gone by is at once ([`i64::MIN`] for a page that has not been told the time
    /// yet), so what it does with a tick moves this on or ends it. None while nothing of it moves, and the window sleeps.
    fn wakes(&self, _app: &App) -> Option<i64> {
        None
    }

    /// The same for what moves by itself, which nobody asked for: a face that blinks, a square that breathes. The window
    /// gives these ticks only while somebody is there ([`Ambient`](super::Ambient)); at rest the last frame stands, and the
    /// first input after it is followed by the tick that is owed.
    fn ambient(&self, _app: &App) -> Option<i64> {
        None
    }

    /// Hands its field that has the keys to `change`, which moves the caret in it or chooses some of its words, and never changes
    /// them: what does is typed, or a key. Whether one has them.
    fn edits(&mut self, _app: &mut App, _change: &mut dyn FnMut(&mut Field)) -> bool {
        false
    }

    /// What its field that has the keys says; none while none has them, and its unmodified keys are then its own.
    fn field<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        None
    }

    /// What its own keys stand on while the window's are on nothing, by the name of its press or what its hands know it by: the
    /// arrows on the duel's table.
    fn stands(&self, _app: &App) -> Option<String> {
        None
    }

    /// What is written in by its own hands and is no [`Field`], for a reader: the name its hands know it by, its words, and the caret in
    /// them. The words on a slide.
    fn written(&self, _app: &App) -> Option<(String, String, Caret)> {
        None
    }

    /// What Enter in its field would take, by the same name: the result the arrows are at while the field keeps the keys.
    fn among(&self, _app: &App) -> Option<String> {
        None
    }

    /// What a screen reader asked of something its hands know as `name`, answered by what it is and not by where it is drawn;
    /// none to have it pressed where it stands.
    fn asked(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _name: &str, _ask: Ask) -> Option<Outcome> {
        None
    }

    /// What its field that has the keys is called, where the page is to stand clear of the soft keyboard and show it. None by
    /// default, and the page keeps its height.
    fn typing<'a>(&'a self, _app: &'a App) -> Option<&'a str> {
        None
    }

    /// The field that has the keys and stands above what the page scrolls, on a phone lying down raised over the soft
    /// keyboard with its page: the one typed in, for most.
    fn raised_for<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        self.typing(app)
    }

    /// Whether a phone's bar gives its room to the page for now.
    fn takes_the_bar(&self, _app: &App) -> bool {
        false
    }

    /// The field of its own that is typed in, in a part of the page that makes room for the soft keyboard by itself: it is
    /// brought into sight as [`Page::typing`]'s is, and the page keeps its size. By the name of its press.
    fn typing_over<'a>(&'a self, _app: &'a App) -> Option<Cow<'a, str>> {
        None
    }

    /// Whether its field that has the keys may be several lines.
    fn many_lines(&self) -> bool {
        false
    }

    /// The scope its keys are read in (`deskContext`).
    fn scope(&self, _app: &App, _context: &mut DeskContext) {}

    /// What of it Esc and Back may put away ([`BackFlags`]).
    fn unwinds(&self, _app: &App, _flags: &mut BackFlags) {}

    /// Puts away `what`, which it said was there to put away.
    fn unwind(&mut self, _app: &mut App, _what: Unwind) {}

    /// Back would turn to the builder: the page puts away something inside it instead, an editor back to its library. Whether
    /// it did. Esc never asks.
    fn leaves(&mut self, _app: &mut App) -> bool {
        false
    }

    /// One of the desk's actions the window does not answer itself (`run(action)`), and whether it was its
    /// ([`Outcome::handled`]). The page on show is asked first, then the others in the index's order; one that answers from
    /// elsewhere and wants to be seen turns to itself with [`App::go`].
    fn run(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _action: DeskAction) -> Outcome {
        Outcome::default()
    }

    /// It is turned to, `about` what it was asked to open, if anything: what it needs is read here.
    fn open(&mut self, _app: &mut App, _about: Option<&str>) {}

    /// It is turned from: what it was doing is put down here.
    fn close(&mut self, _app: &mut App) {}
}
