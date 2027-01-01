//! The app told to close while the deck on the builder, or anything else of the person's, is nowhere but in memory (B1747): its library
//! refused it and a copy beside that could not be written either, as on a disk with no room left, not even in what was kept aside ([`spare`]). Then the person is asked before anything ends, and the app stays until they say.
//!
//! Every way out that a person is there for goes by [`Host::goes`]: the window's close, a restart they asked for, and an update. The system's
//! own word (a shutdown, a logout) does not: it waits for nobody, and is never held up by a question. Nor is an app that was told to leave
//! ([`Host::leaves`]): a script may wait for it by then, and ends it by force. Whoever tells it to asks [`Host::keeps_the_deck`] before.

use std::time::Instant;

use neue_core::kotlin;
use neue_core::ydk::deck_exports::ydke_encode;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Modifier, Node};
use neue_kit::press::Press;
use neue_pages::ai::hands;
use neue_pages::menus::Ask;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::present::holder::Presentations;
use neue_pages::shell::{After, App, Dialog};
use neue_pages::{backups, library, prep, updates, webs, world};
use neue_profile::DataRoot;
use neue_store::shelf::Shelf;

use crate::{Host, TRY_AGAIN, guard, last, lost, owes_deck, spare};

/// How the app was to close.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Way {
    /// By its window, or a Mac's Quit.
    Window,
    /// To start again, as the person asked for more memory.
    Again,
    /// For the installer fetched under this name.
    Installs(String),
}

/// What the person was told could not be saved, until all of it is.
#[derive(Debug, Default)]
pub(crate) struct Owing {
    /// When it is looked at again; none where nothing was refused.
    pub(crate) at: Option<Instant>,
    /// Something other than the deck was among it.
    rest: bool,
    /// Why the settings were, in the library's words.
    pub(crate) why: Option<String>,
    /// What was being written to Ai is: nothing else says so.
    to_ai: bool,
    /// And what is half written in a dialog.
    drafts: bool,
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
            Some(Way::Installs(name)) => updates::hands_on(&mut self.app, name),
        }
        false
    }

    /// Whether the app may close by `way`: nothing of the deck is lost by it, or the person said so a moment ago. Else they are asked.
    pub(crate) fn goes(&mut self, way: Way) -> bool {
        if self.lets_go() {
            return true;
        }
        let (deck, rest) = (self.keeps_the_deck(), self.rest_unkept());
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
        self.owing.at = Some(Instant::now() + TRY_AGAIN);
        if !self.app.dialog_is::<Unkept>() {
            let refused = self.refused.as_deref().filter(|_| deck);
            let library = [refused, self.owing.why.as_deref(), webs::why_not(&self.app), prep::why_not(&self.app)];
            let why = self.app.folder.as_ref().map_or(Why::Said(None), |root| Why::of(root, refused, &library));
            let code = deck.then(|| ydke_encode(&self.app.builder.deck));
            let asks = Unkept { words: words(&self.app, deck, rest, &why), code };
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

    /// Once the person was told that something of theirs could not be saved, they are told when all of it is: nobody has to guess. What has
    /// no trying again of its own is tried as often as the deck is. When to look again.
    pub(crate) fn kept_after_all(&mut self) -> Option<Instant> {
        if self.owing.at.is_none() && self.was_refused() {
            self.owing.at = Some(Instant::now() + TRY_AGAIN);
        }
        let at = self.owing.at?;
        // A drive that does not answer is waited for by the library's own thread, and by nobody here.
        if !self.app.library.as_ref().is_some_and(Shelf::idle) {
            return Some(Instant::now() + TRY_AGAIN);
        }
        let duel = |app: &App| app.held::<Duels>().is_some_and(Duels::unsaved);
        let slides = |app: &App| app.held::<Presentations>().is_some_and(Presentations::unsaved);
        if Instant::now() >= at {
            self.owing.at = Some(Instant::now() + TRY_AGAIN);
            if duel(&self.app) {
                self.app.with(|duels: &mut Duels, _| duels.close());
            }
            if slides(&self.app) {
                self.app.with(|slides: &mut Presentations, _| slides.flush_now());
            }
            world::tries_again(&mut self.app);
            self.owing.to_ai = self.owing.to_ai && !hands::keep_unsent_quietly(&mut self.app);
            self.owing.drafts = self.owing.drafts && self.app.keeps_drafts().is_err();
        }
        let settings = self.owed != (false, false) || webs::owed(&self.app) || prep::owed(&self.app);
        let rest = settings
            || duel(&self.app)
            || slides(&self.app)
            || world::waits(&self.app)
            || self.owing.to_ai
            || self.owing.drafts;
        self.owing.rest |= rest;
        let deck = owes_deck(&self.app);
        if rest || deck && self.app.builder.prefs.auto_save {
            return self.owing.at;
        }
        // A deck that only the person saves is not waited for. Nothing is said of it but that it is not among what is saved.
        let words = match (deck, self.owing.rest) {
            (false, _) => Some("Everything is saved now."),
            (true, true) => Some("Everything but the deck is saved now."),
            (true, false) => None,
        };
        self.owing = Owing::default();
        if let Some(words) = words {
            self.app.note(words.to_string());
            self.invalidate();
        }
        if !deck {
            self.uncopy();
            self.takes_word_back();
        }
        if let Some(root) = &self.app.folder {
            spare::is_kept(root);
        }
        None
    }

    /// The room kept aside is there again, where it was given away or a start found none (B1902): as the app comes into sight, and as
    /// something was saved. Not while something waits to be saved, which needs the room first. Looked for on the library's own thread.
    pub(crate) fn sets_room_aside(&mut self) {
        if !self.sets_aside || self.owing.at.is_some() {
            return;
        }
        if let (Some(root), Some(library)) = (self.app.folder.clone(), &mut self.app.library) {
            library.ask_last(move |_| spare::is_kept_again(&root));
        }
    }

    /// Whether the disk refused something that has a file of its own, or that is kept with the settings; which was said where it was.
    fn was_refused(&self) -> bool {
        let app = &self.app;
        app.held::<Duels>().is_some_and(Duels::is_owed)
            || app.held::<Presentations>().is_some_and(|slides| slides.save_problem.is_some() && slides.unsaved())
            || world::refused(app)
            || webs::owes(app)
            || prep::owes(app)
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
            let taken = hands::keep_unsent(&mut self.app);
            self.owing.to_ai = !taken;
            kept(&words, taken);
        }
        self.owing.drafts = self.app.keeps_drafts().is_err();
        kept("what you were writing", !self.owing.drafts);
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
        // One of this run's own is made what is so now.
        if guard::says_nothing(&root) || guard::is_left(&root, self.word.as_deref()) {
            let words = lost_words(what);
            if guard::leave_word(&root, &words) {
                self.word = Some(words);
                // It says what is so now, and nothing else does beside it.
                if !lost::heard(&root).is_empty() {
                    lost::is_ready(&root);
                }
                return;
            }
        }
        lost::says(&root, what);
    }

    /// What was left for the next start is so no more: all of it is kept after all. It must not say that something is lost which is there.
    pub(crate) fn takes_word_back(&mut self) {
        let Some(root) = &self.app.folder else { return };
        if self.word.take().is_some_and(|word| guard::is_left(root, Some(&word))) {
            guard::lets_go(root);
        }
        if !lost::heard(root).is_empty() {
            lost::is_ready(root);
        }
    }

    /// The app is put down on a phone, which may end it there with no word and never comes back to ask. What the library or the disk refused is
    /// written wherever it will go: a copy of the deck first, in the room kept aside if it must be, and the next start is told of it or of
    /// what was lost (B1869). Whoever comes back finds the app as it was, and what was written for nothing goes once all is kept.
    pub(crate) fn outlives_being_put_down(&mut self) {
        // One that was changed and changed back is in the library as it stands.
        let owes = owes_deck(&self.app) && !library::is_kept(&self.app);
        if !owes {
            self.uncopy();
        }
        let deck = !owes || self.copy_early();
        let mut lost: Vec<String> = if deck { Vec::new() } else { vec![last::DECK.to_string()] };
        lost.extend(self.rest_unkept());
        let lost: Vec<&str> = lost.iter().map(String::as_str).collect();
        self.leaves_word_of(&lost);
        if lost.is_empty() {
            self.takes_word_back();
        }
    }

    /// Whether the deck on the builder outlives the app as things are: in the library, or copied beside it with a word for the next start.
    /// Both are tried where it is not. A drive that does not answer within a moment is left to the close, which knows how long to wait for it
    /// and ends by itself ([`last`]).
    pub fn keeps_the_deck(&mut self) -> bool {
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

/// Why nothing could be written.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Why {
    /// The disk, or a quota, has no room left.
    Full,
    /// The folder the data is in is not there: a drive pulled out, a share that went.
    Away,
    /// Whatever else the system or the library said, in its own words; none where nothing is known.
    Said(Option<String>),
}

impl Why {
    /// By the kind of what a small file meets in `root` now, whatever language the system speaks, or by what the `library` said of anything;
    /// else `refused`, which it said of the deck.
    fn of(root: &DataRoot, refused: Option<&str>, library: &[Option<&str>]) -> Self {
        const TRIED: &str = "operator/room";
        if !neue_store::stands(root) {
            return Why::Away;
        }
        let tried = root.write(TRIED, &[1; 4_096]);
        let _ = root.remove_file(TRIED);
        // It may have no room where a small file has.
        let library = library.iter().flatten().any(|why| why.contains(neue_profile::FULL));
        if library || tried.as_ref().is_err_and(neue_profile::Refusal::is_full) {
            Why::Full
        } else {
            Why::Said(refused.map(str::to_string))
        }
    }
}

/// What the next start says of `what`, which was lost.
pub(crate) fn lost_words<T: AsRef<str>>(what: &[T]) -> String {
    format!("The last time Neue closed, this could not be kept: {}. Look at what you changed last.", listed(what))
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

/// What is asked where the builder's `deck` and the `rest` could be written nowhere.
fn words(app: &App, deck: bool, rest: &[String], why: &Why) -> String {
    let state = &app.builder;
    let named =
        if kotlin::is_blank(&state.name) { "This deck".to_string() } else { format!("\u{201c}{}\u{201d}", state.name) };
    let (by_itself, alone) = (state.prefs.auto_save, deck && rest.is_empty());
    let last = if alone && state.deck_id.is_none() { "this deck is lost" } else { "what you changed last is lost" };
    let last = format!("If you close Neue now, {last}.");
    if alone && !by_itself {
        let first = match why {
            Why::Full => "Make some room, then save it.",
            Why::Away => "Neue cannot reach the folder its data is in. Connect it again, then save it.",
            Why::Said(_) => "Save it first.",
        };
        return format!(
            "{named} has changes that are not saved, and no copy of them could be kept either. {first} {last}"
        );
    }
    let all: Vec<String> = deck.then_some(named).into_iter().chain(rest.iter().cloned()).collect();
    let mut said = listed(&all);
    if let Some(first) = said.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    let one = all.len() == 1 && !all.iter().any(|one| one.starts_with("your ") || one == "the slides");
    let saved = if one { "it is saved by itself" } else { "they are saved by themselves" };
    let why = match why {
        Why::Full => format!(": the disk is full. Make some room, and {saved}."),
        Why::Away => format!(": Neue cannot reach the folder its data is in. Connect it again, and {saved}."),
        Why::Said(Some(said)) if deck => format!(" ({said}). Neue goes on trying while it is open."),
        Why::Said(_) => ". Neue goes on trying while it is open.".to_string(),
    };
    format!("{said} could not be saved{why} {last}")
}

/// The question.
struct Unkept {
    words: String,
    /// The deck's code, where the deck is what could not be kept: it needs no disk.
    code: Option<String>,
}

const COPY: &str = "unkept:copy";
/// A copy goes with the app that made it on Linux.
const COPIED: &str = if cfg!(target_os = "linux") {
    "Copied. Paste it somewhere safe before you close Neue."
} else {
    "Copied. Paste it somewhere safe."
};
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
        let plain = ActionStyle::default();
        let copy = self.code.as_ref().map(|_| ("Copy the deck", COPY, plain));
        let all = [Some(("Keep Neue open", KEEP, first)), copy, Some(("Close without it", CLOSE, plain))];
        all.into_iter()
            .flatten()
            .map(|(words, name, style)| kit.action(words, style).outside(vec![Modifier::Press(Press::new(name))]))
            .collect()
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if let (COPY, Some(code)) = (name, &self.code) {
            app.asked.push(Ask::Copy { text: code.clone(), said: COPIED.to_string() });
            return After::Stays;
        }
        app.closes_anyway = name == CLOSE;
        After::Closes
    }
}

#[cfg(test)]
mod tests {
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;
    use neue_pages::builder::BuilderState;
    use neue_pages::faces::Faces;

    use super::*;

    #[test]
    fn the_question_says_why_what_to_do_and_what_is_lost() {
        let builder =
            BuilderState::new(Vec::new(), Deck::default(), "Lantern Parade", StoredGroups::default(), "2027-01-01");
        let mut app = App::new(builder, Faces::new());
        let rest = ["the duel".to_string(), "your events".to_string()];
        app.builder.prefs.auto_save = true;
        app.builder.deck_id = Some("made-up".into());
        let said = |app: &App, deck, rest: &[String], why| words(app, deck, rest, &why);
        assert_eq!(
            said(&app, true, &[], Why::Full),
            "\u{201c}Lantern Parade\u{201d} could not be saved: the disk is full. Make some room, and it is saved by itself. If you close \
             Neue now, what you changed last is lost."
        );
        assert!(said(&app, true, &rest, Why::Away).starts_with(
            "\u{201c}Lantern Parade\u{201d}, the duel and your events could not be saved: Neue cannot reach the folder its data is in. \
             Connect it again, and they are saved by themselves."
        ));
        assert!(
            said(&app, false, &rest[..1], Why::Said(None))
                .starts_with("The duel could not be saved. Neue goes on trying")
        );
        assert!(
            said(&app, false, &rest[1..], Why::Full).contains("Make some room, and they are saved by themselves."),
            "one thing may be many"
        );
        assert!(
            said(&app, true, &[], Why::Said(Some("made up".into())))
                .contains("could not be saved (made up). Neue goes on")
        );
        // Nobody saves it but the person, and nothing of it is in the library.
        (app.builder.prefs.auto_save, app.builder.deck_id) = (false, None);
        let own = said(&app, true, &[], Why::Said(None));
        assert!(
            own.contains("has changes that are not saved")
                && own.ends_with("If you close Neue now, this deck is lost."),
            "{own}"
        );
    }
}
