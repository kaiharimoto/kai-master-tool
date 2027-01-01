//! The app told to close while the deck on the builder is nowhere but in memory (B1747): its library refused it and a copy beside that could
//! not be written either, as on a disk with no room left. Then the person is asked before anything ends, and the app stays until they say.
//!
//! Every way out that a person is there for goes by [`Host::goes`]: the window's close, a restart they asked for, and an update. The system's
//! own word (a shutdown, a logout) does not: it waits for nobody, and is never held up by a question.

use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Modifier, Node};
use neue_kit::press::Press;
use neue_pages::menus::Ask;
use neue_pages::shell::{After, App, Dialog};
use neue_pages::{backups, library};

use crate::{Host, Leaves, last, owes_deck};

/// How the app was to close.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Way {
    /// By its window, or a Mac's Quit.
    Window,
    /// To start again, as the person asked for more memory.
    Again,
    /// By itself, as it was told to ([`Host::leaves`]).
    Leaves(Leaves),
    /// For the installer fetched under this name.
    Installs(String),
}

impl Host {
    /// Whether the window may close now. Where it may not, the person is asked, and [`Host::closes_anyway`] has what they say.
    pub fn closes(&mut self) -> bool {
        self.goes(Way::Window)
    }

    /// Whether the person said to close all the same, and it was the window that was to close; whatever else the app was to close for goes on
    /// by its own way. Asked at every turn of the window's loop.
    pub fn closes_anyway(&mut self) -> bool {
        if !std::mem::take(&mut self.app.closes_anyway) {
            return false;
        }
        let way = self.goes.take();
        self.anyway = !matches!(way, None | Some(Way::Window));
        match way {
            None => {}
            Some(Way::Window) => return true,
            Some(Way::Again) => self.app.start_again = true,
            Some(Way::Leaves(leaves)) => self.leaves = Some(leaves),
            Some(Way::Installs(name)) => self.app.asked.push(Ask::OpenInstaller(name)),
        }
        false
    }

    /// Whether the app may close by `way`: nothing of the deck is lost by it, or the person said so a moment ago. Else they are asked.
    pub(crate) fn goes(&mut self, way: Way) -> bool {
        let goes = self.lets_go() || self.deck_is_somewhere();
        if !goes {
            self.asks_first(way);
        }
        goes
    }

    /// Whether the person said to go on without the deck; once.
    pub(crate) fn lets_go(&mut self) -> bool {
        std::mem::take(&mut self.anyway)
    }

    /// The person asked before the app closes by `way`.
    pub(crate) fn asks_first(&mut self, way: Way) {
        self.goes = Some(way);
        if !self.app.dialog_is::<Unkept>() {
            let asks = Unkept::of(&self.app, self.refused.as_deref());
            self.app.open_dialog(asks);
        }
        self.invalidate();
    }

    /// Whether the deck on the builder outlives the app as things are: in the library, or copied beside it with a word for the next start.
    /// Both are tried where it is not. A drive that does not answer within a moment is left to the close, which knows how long to wait for it
    /// and ends by itself ([`last`]).
    fn deck_is_somewhere(&mut self) -> bool {
        self.follow();
        if !owes_deck(&self.app) || self.app.folder.is_none() || backups::settling(&self.app) {
            return true;
        }
        if self.app.builder.prefs.auto_save {
            self.save_away();
        } else {
            // Nobody asked for it to be saved. Whether the drive answers is known by a look at the library's file.
            self.looks();
        }
        if self.app.library.as_ref().is_some_and(|library| !library.settled_within(last::SOON)) {
            return true;
        }
        self.hears();
        !owes_deck(&self.app) || library::is_kept(&self.app) || self.copy_early()
    }
}

/// The question.
struct Unkept {
    words: String,
}

impl Unkept {
    /// Of the builder's deck, which `refused` kept out of the library, where that is known.
    fn of(app: &App, refused: Option<&str>) -> Self {
        let name = app.builder.name.clone();
        let deck = if neue_core::kotlin::is_blank(&name) {
            "This deck".to_string()
        } else {
            format!("\u{201c}{name}\u{201d}")
        };
        let by_itself = app.builder.prefs.auto_save;
        let why = refused.filter(|_| by_itself).map(|why| if why.contains("full") { "the disk is full" } else { why });
        let could_not = match why {
            Some(why) => format!("{deck} could not be saved: {why}."),
            None => format!("{deck} has changes that are not saved, and no copy of them could be kept either."),
        };
        let then =
            if by_itself { "Make some room, and it is saved by itself." } else { "Make some room, then save it." };
        Unkept { words: format!("{could_not} {then} If you close Neue now, what you changed last is lost.") }
    }
}

const KEEP: &str = "unkept:keep";
const CLOSE: &str = "unkept:close";

impl Dialog for Unkept {
    fn title(&self, _: &App) -> String {
        "Close without saving?".to_string()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(self.words.clone())
    }

    fn width(&self) -> f32 {
        460.0
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let first = ActionStyle { primary: true, ..ActionStyle::default() };
        [("Keep Neue open", KEEP, first), ("Close without it", CLOSE, ActionStyle::default())]
            .map(|(words, name, style)| kit.action(words, style).outside(vec![Modifier::Press(Press::new(name))]))
            .into()
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        app.closes_anyway = name == CLOSE;
        After::Closes
    }
}
