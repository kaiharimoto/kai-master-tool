//! The app told to close while the deck on the builder, or anything else of the person's, is nowhere but in memory (B1747): its library
//! refused it and a copy beside that could not be written either, as on a disk with no room left, not even in what was kept aside ([`spare`]). Then the person is asked before anything ends, and the app stays until they say.
//!
//! Every way out that a person is there for goes by [`Host::goes`]: the window's close, a restart they asked for, and an update. The system's
//! own word (a shutdown, a logout) does not: it waits for nobody, and is never held up by a question.

use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Modifier, Node};
use neue_kit::press::Press;
use neue_pages::ai::hands;
use neue_pages::menus::Ask;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::present::holder::Presentations;
use neue_pages::shell::{After, App, Dialog};
use neue_pages::{backups, library, prep, webs, world};
use neue_profile::DataRoot;

use crate::{Host, Leaves, guard, last, owes_deck, spare};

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
        self.told_so = true;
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
        if self.lets_go() {
            return true;
        }
        let (deck, rest) = (self.deck_is_somewhere(), self.rest_unkept());
        if deck && rest.is_empty() {
            return true;
        }
        self.asks(way, !deck, &rest);
        false
    }

    /// Whether the person said to go on without the deck; once.
    pub(crate) fn lets_go(&mut self) -> bool {
        std::mem::take(&mut self.anyway)
    }

    /// The person asked before the app closes by `way`.
    pub(crate) fn asks_first(&mut self, way: Way) {
        self.asks(way, true, &[]);
    }

    fn asks(&mut self, way: Way, deck: bool, rest: &[String]) {
        self.goes = Some(way);
        if !self.app.dialog_is::<Unkept>() {
            let said = deck && self.refused.as_ref().is_some_and(|why| why.contains("full"));
            let full = said || self.app.folder.as_ref().is_some_and(is_full);
            let asks = Unkept { words: words(&self.app, deck, rest, full, self.refused.as_deref()) };
            self.app.open_dialog(asks);
        }
        self.invalidate();
    }

    /// What else is in memory alone, by what the person calls it: tried to be written now, and once more in the room kept aside. Nothing is
    /// tried on a drive that does not answer, which the close knows how to wait for.
    fn rest_unkept(&mut self) -> Vec<String> {
        let Some(root) = self.app.folder.clone() else { return Vec::new() };
        if self.app.library.as_ref().is_none_or(|library| !library.settled_within(last::SOON))
            || backups::settling(&self.app)
        {
            return Vec::new();
        }
        let refused = self.keeps_rest();
        if refused.is_empty() || !spare::gives(&root) { refused } else { self.keeps_rest() }
    }

    fn keeps_rest(&mut self) -> Vec<String> {
        let mut refused = Vec::new();
        let mut kept = |what: &str, yes: bool| {
            if !yes {
                refused.push(what.to_string());
            }
        };
        if self.app.held::<Duels>().is_some_and(Duels::unsaved) {
            kept("the duel", self.app.with(|duels: &mut Duels, _| duels.close()));
        }
        if self.app.held::<Presentations>().is_some_and(Presentations::unsaved) {
            self.app.with(|slides: &mut Presentations, _| slides.flush_now());
            kept("the slides", !self.app.held::<Presentations>().is_some_and(Presentations::unsaved));
        }
        kept("the World", !world::owes(&self.app) || world::keep(&mut self.app));
        let to_ai = hands::owes_unsent(&self.app).then(|| format!("what you were writing to {}", self.app.assistant()));
        if let Some(words) = to_ai {
            kept(&words, hands::keep_unsent(&mut self.app));
        }
        if self.owed != (false, false) || webs::owed(&self.app) || prep::owed(&self.app) {
            self.keep_settings();
            kept("your webs", !webs::owed(&self.app));
            kept("your events", !prep::owed(&self.app));
            kept("your settings", self.owed == (false, false));
        }
        refused
    }

    /// A word for the next start of what the disk would not take as the app closed (`what`, by the last line's names for it), with nobody
    /// there to be asked: a shutdown. None where a copy of the deck has its own word there, or the person knows.
    pub(crate) fn leaves_word_of(&mut self, what: &[&str]) {
        let Some(root) = self.app.folder.clone().filter(|_| !what.is_empty() && !self.told_so) else { return };
        if guard::says_nothing(&root) {
            let words = format!(
                "Not everything could be kept the last time Neue closed: {}. Look at what you changed last.",
                listed(what)
            );
            guard::leave_word(&root, &words);
        }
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

/// Whether `root`'s disk has no room for a small file.
fn is_full(root: &DataRoot) -> bool {
    const TRIED: &str = "operator/room";
    let tried = root.write(TRIED, &[1; 4_096]);
    let _ = root.remove_file(TRIED);
    tried.is_err_and(|why| why.is_full())
}

/// `all` as one says them: "the duel, the slides and the World".
fn listed<T: AsRef<str>>(all: &[T]) -> String {
    match all {
        [] => String::new(),
        [one] => one.as_ref().to_string(),
        [most @ .., last] => {
            let most: Vec<&str> = most.iter().map(AsRef::as_ref).collect();
            format!("{} and {}", most.join(", "), last.as_ref())
        }
    }
}

/// What is asked where the builder's `deck` and the `rest` could be written nowhere; `refused` is why the library would not have the deck.
fn words(app: &App, deck: bool, rest: &[String], full: bool, refused: Option<&str>) -> String {
    let name = &app.builder.name;
    let named = if kotlin::is_blank(name) { "This deck".to_string() } else { format!("\u{201c}{name}\u{201d}") };
    let (by_itself, last) = (app.builder.prefs.auto_save, "If you close Neue now, what you changed last is lost.");
    if deck && !by_itself && rest.is_empty() {
        let first = if full { "Make some room, then save it." } else { "Save it first." };
        return format!(
            "{named} has changes that are not saved, and no copy of them could be kept either. {first} {last}"
        );
    }
    let all: Vec<String> = deck.then_some(named).into_iter().chain(rest.iter().cloned()).collect();
    let mut said = listed(&all);
    if let Some(first) = said.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let one = all.len() == 1;
    let why = if full { Some("the disk is full") } else { refused.filter(|_| deck) };
    let why = why.map(|why| format!(": {why}")).unwrap_or_default();
    let then = match (full, one) {
        (true, true) => "Make some room, and it is saved by itself.",
        (true, false) => "Make some room, and they are saved by themselves.",
        (false, true) => "It is tried again while Neue is open.",
        (false, false) => "They are tried again while Neue is open.",
    };
    format!("{said} could not be saved{why}. {then} {last}")
}

/// The question.
struct Unkept {
    words: String,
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
