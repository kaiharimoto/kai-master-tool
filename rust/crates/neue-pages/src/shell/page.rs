//! What a page is to the window (`NeueApp.kt`'s `when (page)`, `BarSlot.kt`): one value the shell knows, and nothing the
//! shell knows about it but what is here. The list of them is [`crate::pages::all`].

use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_kit::kit::Kit;
use neue_kit::layout::{Node, Placed};

use super::app::App;
use crate::desk::{Input, Outcome};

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

/// A page. All of it is optional but what it is and how it is drawn; a page says only what it needs.
///
/// Drawing reads the app and changes nothing. What a press, a key or a wheel changes is changed in [`Page::input`],
/// [`Page::run`] and [`Page::chose`], and what is drawn follows from it.
pub trait Page {
    /// Which page it is.
    fn id(&self) -> PageId;

    /// The page laid out in `room`. It is drawn before its bar.
    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node;

    /// What it puts in the window's bar, on a desk or a tablet.
    fn bar<'a>(&'a self, _kit: &'a Kit, _app: &'a App, _room: Room) -> Bar<'a> {
        Bar::Claim(Claim::default())
    }

    /// Its own items in a phone's bar, in place of its numeral and its name.
    fn phone_bar(&self, _kit: &Kit, _app: &App) -> Option<Vec<Node>> {
        None
    }

    /// What it draws over the whole window, `window` pixels: a card in the air.
    fn over(&self, _kit: &Kit, _app: &App, _window: (i32, i32)) -> Vec<Node> {
        Vec::new()
    }

    /// A pointer, a finger, the wheel, typing or a tick the window's own chrome did not take, `time` in milliseconds on any
    /// steady clock.
    fn input(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _input: Input<'_>, _time: i64) -> Outcome {
        Outcome::default()
    }

    /// After the page is laid out again: what is under a pointer that did not move. Whether that changes what is drawn.
    fn settle(&mut self, _app: &mut App, _drawn: &Drawn<'_>) -> bool {
        false
    }

    /// Whether it needs ticks now: a press held still.
    fn waits(&self, _app: &App) -> bool {
        false
    }

    /// The scope its keys are read in (`deskContext`).
    fn scope(&self, _app: &App, _context: &mut DeskContext) {}

    /// One of the desk's actions the window does not answer itself (`run(action)`).
    fn run(&mut self, _app: &mut App, _drawn: &Drawn<'_>, _action: DeskAction) -> Outcome {
        Outcome::default()
    }

    /// It is turned to, `about` what it was asked to open, if anything: what it needs is read here.
    fn open(&mut self, _app: &mut App, _about: Option<&str>) {}

    /// It is turned from: what it was doing is put down here.
    fn close(&mut self, _app: &mut App) {}
}
