//! The webs of decks for the whole app (`web/Webs.kt`): the library of webs, read once and written on every change, and
//! everything done to a web that also touches the saved decks: a deck imported into a web, copied in from the library or out
//! to it, and removed with it. A web's decks are ordinary saved decks, each of one web: the builder edits them as any other,
//! and the Decks page leaves them to their web.
//!
//! A deck's siding is in its own payload. An edit to the plan of the deck on the builder is written into the builder's copy
//! as well, or its next save would write the old plan back.

use std::cell::RefCell;

use neue_core::ai::lint::claim::{Claim, Move};
use neue_core::ai::lint::rule::{self, Rules};
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::remembered;
use neue_core::deck::deck_groups_codec;
use neue_core::json::{Element, Object};
use neue_core::kotlin;
use neue_core::model::card::Card;
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup, Turn};
use neue_core::siding::side_coverage::{self, SideCoverage};
use neue_core::stored::generated::{DeckWeb, WebLibrary};
use neue_core::web::deck_web;
use neue_core::web::web_codec::{self, WebFile, WebFileDeck};
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_qr::Miniz;
use neue_core::ydk::ydk_codec::{self, YdkDocument};
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;
use neue_store::shelf::{self, Answer};

use crate::builder::BuilderState;
use crate::library::{self, Stamp, new_id, now};
use crate::lint;
use crate::pages::siding::steps::Steps;
use crate::pages::siding::{COVERAGE, LOOSE};
use crate::prep;
use crate::shell::{App, Held, PageId};
use crate::tools::files;

/// What a web's page shows under its notes (`WebView`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    /// Its decks.
    #[default]
    Field,
    /// Your match win against each of them.
    Event,
    /// How yours side against them.
    Matchups,
}

impl View {
    /// In the order the page offers them.
    pub const ALL: [View; 3] = [View::Field, View::Event, View::Matchups];

    /// Its name.
    pub fn title(self) -> &'static str {
        match self {
            View::Field => "The field",
            View::Event => "The event",
            View::Matchups => "Matchups",
        }
    }
}

/// The deck asked to be sided, and against whom (`sidingDeckId`, `sidingAgainst`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Asked {
    /// The deck sided; none for the builder's.
    pub deck: Option<String>,
    /// The opponent's deck, when it was asked for from a matchup.
    pub against: Option<String>,
    /// Whether it was asked from the event it is taken to, whose field it is sided in then, whichever that is by now (B1807).
    pub at_event: bool,
    /// How often another deck had come to the builder as this was asked: one more since, and Siding sides that one.
    moved: u64,
}

/// Whom a deck is asked to be sided against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whom<'a> {
    /// A saved deck, by its id, or a matchup by what the Siding page selects it by.
    Deck(&'a str),
    /// Somebody of whom a name is all there is.
    Called(&'a str),
}

/// What the siding editor is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    /// The matchup: a web's deck by its id, one made by name by `m:` and its id, or the coverage; none for the first.
    pub selected: Option<String>,
    /// The turn being sided.
    pub turn: Turn,
    /// The deck it sides, and the web that deck is of.
    on: Option<(String, Option<String>)>,
    /// How often it began on a deck: what was chosen before is chosen in one that is gone.
    pub(crate) round: u64,
}

impl Default for Editor {
    fn default() -> Self {
        Editor { selected: None, turn: Turn::First, on: None, round: 0 }
    }
}

/// A deck's rules, by its id and when they were read; none where they do not read.
type RulesOf = (String, (u64, u64), Option<lint::Deck>);

/// The webs, and the saved decks as they were last read.
#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // Each is a fact of its own, read alone.
pub struct Webs {
    library: WebLibrary,
    /// Every saved deck, a web's or not, the last changed first.
    decks: Vec<StoredDeck>,
    /// The web open on the Format page.
    selected: Option<String>,
    /// What the web's page shows; kept, so Back from the editor returns to it.
    pub view: View,
    /// What Siding was asked for.
    pub asked: Asked,
    /// What the siding editor is on.
    pub editor: Editor,
    /// What was done there, to be taken back.
    pub(crate) steps: Steps,
    /// A copy to side out as the editor opens (Shootout's "Side it out"): the turn it was called in, and the card.
    pub siding_out: Option<(Turn, neue_core::model::card::CardId)>,
    /// What the decks were read from.
    from: Option<Stamp>,
    /// How many times the webs or the decks were made anew here: what is worked out from them is worked out again then.
    pub revision: u64,
    /// The webs kept could not be read: nothing is written over them.
    unread: bool,
    /// The siding plans Ai saved for a deck, as they were last asked for, at which [`Webs::revision`].
    ais: RefCell<Option<(String, u64, Rules)>>,
    /// The rules asked of what is on show, by their deck and when they were read.
    rules: RefCell<Option<RulesOf>>,
    /// Why the last write failed, which the person was told.
    failed: Option<String>,
    /// The last write, until it is heard of.
    writing: Option<shelf::Asked<Result<(), prefs::SaveError>>>,
    /// A web's typed name or notes are still to be written, and whether the window was told since they were.
    typed: bool,
    told: bool,
}

impl Held for Webs {
    fn make(app: &App) -> Self {
        let mut webs = Webs::default();
        match app.library.as_deref().map(prefs::webs) {
            Some(Ok(read)) => webs.library = read.value,
            Some(Err(_)) => webs.unread = true,
            None => {}
        }
        webs.from = Some(Stamp::of(app));
        webs.revision += 1;
        if let Some(Ok(all)) = app.library.as_deref().map(decks::all) {
            webs.decks = all;
        }
        webs
    }
}

/// The web a deck was put in or taken out of could not be kept, or its deck could not.
type Kept<T> = Result<T, String>;

const NO_LIBRARY: &str = "there is no library to save it in";

impl Webs {
    /// The webs.
    pub fn library(&self) -> &WebLibrary {
        &self.library
    }

    /// The web open on the Format page: the one chosen, else the first.
    pub fn selected(&self) -> Option<&DeckWeb> {
        self.library.by_id(self.selected.as_deref()).or_else(|| self.library.webs.first())
    }

    /// Opens a web on the Format page.
    pub fn select(&mut self, id: &str) {
        self.selected = Some(id.to_string());
    }

    /// The saved decks read again when what they were read from has changed since. Whether it had.
    pub fn follow(&mut self, app: &mut App) -> bool {
        let stale = self.from.as_ref() != Some(&Stamp::of(app));
        if stale {
            self.reread(app);
        }
        stale
    }

    /// Whether `deck`'s plan at `place` stands as Ai saved it.
    pub(crate) fn is_ais(&self, app: &App, deck: &str, place: &str, plan: &Move) -> bool {
        let mut held = self.ais.borrow_mut();
        if held.as_ref().is_none_or(|(of, at, _)| of != deck || *at != self.revision) {
            let read = files::read(app, &rule::path(deck));
            *held = Some((deck.to_string(), self.revision, rule::read(read.as_deref()).unwrap_or_default()));
        }
        held.as_ref().is_some_and(|(_, _, rules)| rules.is_ais(place, plan))
    }

    /// Whether a rule of `deck` refuses `claim`: asked of the rules as they were read last, and read again once one was written.
    pub(crate) fn is_refused(&self, app: &App, deck: &str, claim: &Claim) -> bool {
        let (mut held, at) = (self.rules.borrow_mut(), (self.revision, lint::written()));
        if held.as_ref().is_none_or(|(of, was, _)| of != deck || *was != at) {
            *held = Some((deck.to_string(), at, lint::of(app, deck).ok()));
        }
        held.as_ref().and_then(|(.., rules)| rules.as_ref()).is_some_and(|rules| !rules.lets(app, claim))
    }

    /// The saved decks read again.
    pub fn reread(&mut self, app: &mut App) {
        let stamp = Stamp::of(app);
        let known = stamp.only_came(self.from.as_ref());
        self.from = Some(stamp);
        self.revision += 1;
        // Decks that cannot be read are shown as they were read before.
        if app.library.is_some()
            && let Some(all) = crate::library::every(app, known)
        {
            self.decks = all;
        }
    }

    /// Every saved deck, the last changed first.
    pub fn saved(&self) -> &[StoredDeck] {
        &self.decks
    }

    /// The saved deck called `id`.
    pub fn deck(&self, id: &str) -> Option<&StoredDeck> {
        self.decks.iter().find(|d| d.entry.id == id)
    }

    /// The saved deck called `id` as the library has it, once all is done that it was asked before: what an edit is made on, or a
    /// copy. Those shown may be the ones read before, where the disk is slow (B1251).
    ///
    /// # Errors
    ///
    /// The deck is gone, or the library cannot be read.
    pub fn as_kept(&mut self, app: &App, id: &str) -> Kept<StoredDeck> {
        let library = app.library.as_deref().ok_or(NO_LIBRARY)?;
        let stored = decks::by_id(library, id).map_err(|why| why.to_string())?.ok_or("the deck is gone")?;
        match self.decks.iter_mut().find(|d| d.entry.id == id) {
            Some(shown) if *shown == stored => {}
            Some(shown) => {
                *shown = stored.clone();
                self.revision += 1;
            }
            None => {
                self.decks.insert(0, stored.clone());
                self.revision += 1;
            }
        }
        Ok(stored)
    }

    /// A web's decks in its order; one that is gone from the library is left out.
    pub fn decks_of(&self, web: &DeckWeb) -> Vec<&StoredDeck> {
        web.entries.iter().filter_map(|e| self.deck(&e.deck_id)).collect()
    }

    /// The saved decks in no web, the last changed first: what may be copied into one.
    pub fn loose(&self) -> impl Iterator<Item = &StoredDeck> {
        self.decks.iter().filter(|d| !self.library.holds(&d.entry.id))
    }

    fn commit(&mut self, app: &mut App, next: WebLibrary) {
        if self.hold(app, next) {
            self.write(app);
        }
    }

    /// The webs are `next` from now on, not written yet; not where those kept could not be read.
    fn hold(&mut self, app: &mut App, next: WebLibrary) -> bool {
        if self.unread {
            app.failed("The webs could not be read, so nothing is written over them. Open the app again to go on");
            return false;
        }
        self.library = next;
        self.revision += 1;
        true
    }

    /// The webs as they stand written, after all that the library was asked before.
    fn write(&mut self, app: &mut App) {
        self.typed = false;
        let webs = self.library.clone();
        let asked = app.library.as_mut().map(|library| library.ask("the webs", move |l| prefs::save_webs(l, &webs)));
        self.writing = asked;
        self.hear(app);
    }

    /// What came of the last write, once it is known.
    fn hear(&mut self, app: &mut App) {
        let came = match self.writing.as_ref().map(shelf::Asked::now) {
            None | Some(Answer::Waits) => return,
            Some(Answer::Came(came)) => came,
            Some(Answer::Never) => Err(prefs::SaveError::broke_down()),
        };
        self.writing = None;
        if let Err(why) = came {
            // As Prep's: said once, and still owed where only the disk refused it.
            if self.failed.replace(why.to_string()).is_none() {
                app.failed(format!("The webs were not saved: {why}.{}", crate::library::again(&why)));
            }
            (self.typed, self.told) = (matches!(why, prefs::SaveError::Sqlite(_)), false);
        } else {
            self.failed = None;
        }
    }

    /// One web changed, its time with it.
    fn edit(&mut self, app: &mut App, id: &str, change: impl FnOnce(DeckWeb) -> DeckWeb) {
        let Some(web) = self.library.by_id(Some(id)).cloned() else { return };
        let mut web = change(web);
        web.updated_at_epoch_ms = now();
        let next = self.library.clone().with_web(web);
        self.commit(app, next);
    }

    /// `adopt`: a web as another device last saved it, in place of this device's or beside the rest.
    pub fn adopt(&mut self, app: &mut App, web: DeckWeb) {
        let next = self.library.clone().with_web(web);
        self.commit(app, next);
    }

    /// `forget`: a web another device deleted, gone here too. Its decks stay in the library.
    pub fn forget(&mut self, app: &mut App, id: &str) {
        if self.library.by_id(Some(id)).is_some() {
            let next = self.library.clone().remove(id);
            self.commit(app, next);
        }
    }

    /// The same for what is typed, written a moment after the last key ([`keep_typed`]): each write waits for the disk four
    /// times.
    fn edit_typed(&mut self, app: &mut App, id: &str, change: impl FnOnce(DeckWeb) -> DeckWeb) {
        let Some(web) = self.library.by_id(Some(id)).cloned() else { return };
        let mut web = change(web);
        web.updated_at_epoch_ms = now();
        let next = self.library.clone().with_web(web);
        if self.hold(app, next) {
            (self.typed, self.told) = (true, false);
        }
    }

    /// `create`: a new web, opened.
    pub fn create(&mut self, app: &mut App, name: &str) -> String {
        let id = new_id();
        self.made(app, DeckWeb { id: id.clone(), name: name.to_string(), ..empty_web() });
        id
    }

    fn made(&mut self, app: &mut App, mut web: DeckWeb) {
        web.updated_at_epoch_ms = now();
        self.select(&web.id);
        let next = self.library.clone().with_web(web);
        self.commit(app, next);
    }

    /// `rename`.
    pub fn rename(&mut self, app: &mut App, web: &str, name: &str) {
        self.edit_typed(app, web, |w| DeckWeb { name: name.to_string(), ..w });
    }

    /// `setNotes`.
    pub fn set_notes(&mut self, app: &mut App, web: &str, notes: &str) {
        self.edit_typed(app, web, |w| DeckWeb { notes: notes.to_string(), ..w });
    }

    /// `star`: a deck of the web marked as one of the person's own.
    pub fn star(&mut self, app: &mut App, web: &str, deck: &str, mine: bool) {
        self.edit(app, web, |w| w.starred(deck, mine));
    }

    /// `share`: a deck's share of the field, the person's own number.
    pub fn share(&mut self, app: &mut App, web: &str, deck: &str, share: Option<i32>) {
        self.share_from(app, web, deck, share, Some(deck_web::SOURCE_HAND));
    }

    /// The same with where the number came from, when that was said.
    pub fn share_from(&mut self, app: &mut App, web: &str, deck: &str, share: Option<i32>, from: Option<&str>) {
        self.edit(app, web, |w| w.shared(deck, share, from));
    }

    /// `move`.
    pub fn move_to(&mut self, app: &mut App, web: &str, deck: &str, index: i32) {
        self.edit(app, web, |w| w.moved(deck, index));
    }

    /// `add`: a file's deck saved as a new one, with what its `notes` say of it, and put at the end of the web. Its id. Kotlin drops
    /// the notes here, and with them where a deck came from.
    ///
    /// # Errors
    ///
    /// The library cannot be written, said in words.
    pub fn add(&mut self, app: &mut App, web: &str, name: &str, document: &YdkDocument, notes: &str) -> Kept<String> {
        let name = if kotlin::is_blank(name) { "Imported deck" } else { name };
        let id = keep(app, name, &document.deck, document.extended.as_ref(), notes)?;
        self.edit(app, web, |w| w.with(deck_web::entry_of(&id, false, None)));
        self.reread(app);
        Ok(id)
    }

    /// `addFromLibrary`: a copy of a saved deck at the end of the web; the library keeps its own.
    ///
    /// # Errors
    ///
    /// The deck is gone, or the library cannot be written.
    pub fn add_from_library(&mut self, app: &mut App, web: &str, deck: &str) -> Kept<String> {
        let stored = crate::library::as_it_stands(app, self.as_kept(app, deck)?);
        let document = YdkDocument { deck: stored.entry.deck, extended: stored.extended, ..YdkDocument::default() };
        let id = self.add(app, web, &stored.entry.name, &document, &stored.entry.notes)?;
        crate::library::begins(app, &id);
        // Ai's notes on it follow: in a web they are read from the web's own (`onJoined`).
        if app.settings().ai.enabled
            && let Some(of) = self.library.webs.iter().find(|w| w.id == web)
            && let Err(why) = crate::tools::fold_into_web(app, deck, &stored.entry.name, of)
        {
            app.note(why);
        }
        library::carry(app, deck, &id);
        Ok(id)
    }

    /// `copyToLibrary`: a web's deck copied out, as a deck of its own.
    ///
    /// # Errors
    ///
    /// The deck is gone, or the library cannot be written.
    pub fn copy_to_library(&mut self, app: &mut App, deck: &str) -> Kept<String> {
        let stored = crate::library::as_it_stands(app, self.as_kept(app, deck)?);
        let entry = &stored.entry;
        let id = keep(app, &entry.name, &entry.deck, stored.extended.as_ref(), &entry.notes)?;
        library::carry(app, deck, &id);
        self.reread(app);
        Ok(id)
    }

    /// `remove`: a deck out of its web and out of the library, since a web's deck is nowhere else.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn remove(&mut self, app: &mut App, web: &str, deck: &str) -> Kept<()> {
        self.edit(app, web, |w| w.without(deck));
        let gone = forget(app, deck);
        if gone.is_ok() {
            library::gone(app, deck);
        }
        self.reread(app);
        gone
    }

    /// `delete`: a web, and every deck in it.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn delete(&mut self, app: &mut App, id: &str) -> Kept<()> {
        let Some(web) = self.library.by_id(Some(id)).cloned() else { return Ok(()) };
        let next = self.library.clone().remove(id);
        self.commit(app, next);
        self.selected = self.selected.take().filter(|s| s != id);
        // All of them out of the library first: the builder must not move from one of them to the next.
        let (left, mut gone) = (web.entries.iter().map(|e| (&e.deck_id, forget(app, &e.deck_id))), Ok(()));
        let left: Vec<_> = left.collect();
        // Its notes go with it (`onDeleted`).
        let notes = ai_memory::path(MemoryKind::Web, Some(id));
        crate::tools::delete(app, &remembered::path(&notes));
        crate::tools::delete(app, &notes);
        for (deck, done) in left {
            match done {
                Ok(()) => library::gone(app, deck),
                Err(why) => gone = gone.and(Err(why)),
            }
        }
        self.reread(app);
        gone
    }

    /// `side`: the Siding page opened on `deck`, against `against` when given.
    pub fn side(&mut self, app: &mut App, deck: &str, against: Option<&str>) {
        self.side_in(app, deck, against.map(Whom::Deck), false);
    }

    /// The same for the event a deck is taken to: in the event's field, which may be another than the web the deck is of (B1772).
    pub fn side_at_event(&mut self, app: &mut App, deck: &str, against: Option<Whom<'_>>) {
        self.side_in(app, deck, against, true);
    }

    fn side_in(&mut self, app: &mut App, deck: &str, against: Option<Whom<'_>>, at_event: bool) {
        if let Some(web) = self.library.web_of(Some(deck)).map(|w| w.id.clone()) {
            self.selected = Some(web);
        }
        self.asked = Asked { deck: Some(deck.to_string()), against: None, at_event, moved: app.builder.moved };
        let (against, said) = against.map(|whom| self.meets(app, deck, whom)).unwrap_or_default();
        self.asked.against = against;
        self.stands(app, true);
        app.go(PageId::Siding, None);
        if let Some(words) = said {
            app.note(words);
        }
    }

    /// Where the Siding page is to stand for `whom`, and what is said where that is no deck of the field: a plan is never opened against
    /// another than was asked for (B1772).
    fn meets(&self, app: &App, deck: &str, whom: Whom<'_>) -> (Option<String>, Option<String>) {
        let field = self.sided_in(app, deck);
        let plans = self.deck(deck).map(|me| siding_of(app, me)).unwrap_or_default();
        let nobody = |words: String| (Some(COVERAGE.to_string()), Some(words));
        match whom {
            // A place of the page's own: the coverage, or a matchup made by name.
            Whom::Deck(at) if at == COVERAGE || at.starts_with(LOOSE) => (Some(at.to_string()), None),
            Whom::Deck(id) => {
                let Some(them) = self.deck(id) else {
                    return nobody("That deck is not in the library any more.".into());
                };
                let outside = field.is_none_or(|web| web.entry(id).is_none());
                // One made by name that plays this very deck has its plans already.
                if let Some(plan) = plans.against(Some(id), Some(&them.entry.name)).filter(|_| outside) {
                    return (Some(format!("{LOOSE}{}", plan.id)), None);
                }
                let outside = field.filter(|_| outside);
                let named = |web: &DeckWeb| {
                    let counts = if self.asked.at_event { ": add it to the field and its share counts" } else { "" };
                    format!("{} is not in {}. It is sided here on its own{counts}.", them.entry.named(), web.named())
                };
                (Some(id.to_string()), outside.map(named))
            }
            Whom::Called(name) => {
                if let Some(plan) = plans.against(None, Some(name)) {
                    return (Some(format!("{LOOSE}{}", plan.id)), None);
                }
                // A deck of the library is that deck, in the field or not; and the person's own is the mirror.
                let exactly = |d: &&StoredDeck| d.entry.name == name;
                let alike = || self.decks.iter().find(|d| prep::called(&d.entry.name, name));
                match self.decks.iter().find(exactly).or_else(alike) {
                    Some(own) if own.entry.id == deck => nobody(format!(
                        "{} is your own deck. To side the mirror, add it as a new opponent.",
                        own.entry.named()
                    )),
                    Some(them) => self.meets(app, deck, Whom::Deck(&them.entry.id)),
                    None => {
                        nobody(format!("No deck here is called {name}. Add it as a new opponent, or choose who it is."))
                    }
                }
            }
        }
    }

    /// The siding editor opened anew: on whoever was asked for, going first.
    pub fn begin(&mut self, app: &App) {
        self.editor.on = None;
        self.stand(app);
    }

    /// The siding editor on the deck it sides now. Another deck came to the builder, and it sides that one. On another deck
    /// than before it is on whoever was asked for, on the turn it was on where the two are of one web. Whether it moved.
    pub fn stand(&mut self, app: &App) -> bool {
        self.stands(app, false)
    }

    /// The same; `asked` where it is for somebody asked for just now.
    fn stands(&mut self, app: &App, asked: bool) -> bool {
        if self.asked.moved != app.builder.moved {
            self.asked.moved = app.builder.moved;
            self.asked.deck = self.asked.deck.take().filter(|deck| Some(deck) == app.builder.deck_id.as_ref());
        }
        if self.asked.deck.is_none() {
            self.asked.at_event = false;
        }
        let deck = self.asked.deck.clone().or_else(|| app.builder.deck_id.clone());
        let event = |deck: &String| self.event_field(app, deck).filter(|_| self.asked.at_event);
        let web = |deck: &String| event(deck).or_else(|| self.library.web_of(Some(deck))).map(|w| w.id.clone());
        let on = deck.map(|deck| (deck.clone(), web(&deck)));
        if on == self.editor.on {
            return false;
        }
        // In another field than it was: whoever was asked for was of the one before.
        let moved =
            self.editor.on.as_ref().is_some_and(|was| on.as_ref().is_some_and(|on| on.0 == was.0 && on.1 != was.1));
        if moved && !asked {
            self.asked.against = None;
        }
        let one_web = |was: &(String, Option<String>)| was.1.is_some() && on.as_ref().is_some_and(|on| on.1 == was.1);
        let turn = if self.editor.on.as_ref().is_some_and(one_web) { self.editor.turn } else { Turn::First };
        self.editor = Editor { selected: self.asked.against.clone(), turn, on, round: self.editor.round + 1 };
        true
    }

    /// `saveSiding`: a deck's plans written into its saved copy, its cards and every other key as they were saved, and into
    /// the builder's payload while the deck is on it.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn save_siding(&mut self, app: &mut App, deck: &str, siding: &DeckSiding) -> Kept<()> {
        if app.builder.deck_id.as_deref() == Some(deck) {
            let written = deck_siding::write(app.builder.extended.as_ref(), siding);
            let value = written.and_then(|of| of.get(deck_siding::KEY).cloned());
            put_extended(&mut app.builder, deck_siding::KEY, value);
        }
        app.builder.change_behind(deck, |extended| deck_siding::write(extended, siding));
        let library = app.library.as_deref().ok_or(NO_LIBRARY)?;
        let stored = decks::by_id(library, deck).map_err(|why| why.to_string())?.ok_or("the deck is gone")?;
        let entry = &stored.entry;
        let extended = deck_siding::write(stored.extended.as_ref(), siding);
        decks::save(library, deck, &entry.name, &entry.deck, extended.as_ref(), &entry.notes, now())
            .map_err(|why| why.to_string())?;
        self.reread(app);
        // It is kept, whatever comes of showing it.
        let _ = self.as_kept(app, deck);
        Ok(())
    }

    /// The field a deck is sided against: the web it is in, else that of the event it is taken to.
    pub fn field_of(&self, app: &App, deck: &str) -> Option<&DeckWeb> {
        self.library.web_of(Some(deck)).or_else(|| self.taken_to(app, deck))
    }

    /// The field the Siding page sides `deck` in: the event's where it was opened from the event, else the deck's.
    pub fn sided_in(&self, app: &App, deck: &str) -> Option<&DeckWeb> {
        let from_event = self.asked.at_event && self.asked.deck.as_deref() == Some(deck);
        if from_event { self.event_field(app, deck) } else { self.field_of(app, deck) }
    }

    /// The field of the event `deck` is taken to, which is what Prep counts by, whatever web the deck is of; else the deck's own.
    pub fn event_field(&self, app: &App, deck: &str) -> Option<&DeckWeb> {
        self.taken_to(app, deck).or_else(|| self.library.web_of(Some(deck)))
    }

    fn taken_to(&self, app: &App, deck: &str) -> Option<&DeckWeb> {
        let event = app.held::<crate::prep::Prep>()?.active()?;
        let taken = event.deck_id.as_deref() == Some(deck);
        self.library.by_id(event.web_id.as_deref()).filter(|_| taken)
    }

    /// `coverage`: a deck's Side Deck across its field: its web's other decks at their shares, then the opponents made by
    /// name, with no share, each with its saved plans.
    pub fn coverage(&self, app: &App, me: &StoredDeck) -> SideCoverage {
        self.covers(app, me, self.field_of(app, &me.entry.id))
    }

    /// The same across the field of the event the deck is taken to.
    pub fn event_coverage(&self, app: &App, me: &StoredDeck) -> SideCoverage {
        self.covers(app, me, self.event_field(app, &me.entry.id))
    }

    /// The same across the field `web`.
    pub fn covers(&self, app: &App, me: &StoredDeck, web: Option<&DeckWeb>) -> SideCoverage {
        let (siding, second) = self.used_in(app, me, web);
        let mut found: Vec<&str> = Vec::new();
        let mut field = Vec::new();
        for (web, deck) in web.iter().flat_map(|w| self.decks_of(w).into_iter().map(move |d| (*w, d))) {
            if deck.entry.id == me.entry.id {
                continue;
            }
            let matchup = siding.against(Some(&deck.entry.id), Some(&deck.entry.name));
            found.extend(matchup.map(|m| m.id.as_str()));
            field.push(side_coverage::Opponent {
                name: deck.entry.name.clone(),
                share: web.entry(&deck.entry.id).and_then(|e| e.share).unwrap_or(0),
                matchup: matchup.cloned(),
            });
        }
        let loose = siding.matchups.iter().filter(|m| !found.contains(&m.id.as_str()));
        field.extend(loose.map(|m| side_coverage::Opponent {
            name: m.name.clone(),
            share: 0,
            matchup: Some(m.clone()),
        }));
        let of = side_coverage::of(deck_of(app, me), &field, |id| app.builder.cards.by_id(id).map(Card::is_extra_deck));
        let mut said: Vec<String> = Vec::new();
        for (who, _) in second.into_iter().filter(|(_, m)| m.started()) {
            if !said.contains(&who) {
                said.push(who);
            }
        }
        SideCoverage { second: said, ..of }
    }

    /// A deck's plans that are sided by, and those kept beside one of them against the same opponent, with whom each is against. One
    /// against a deck of the field goes by that deck's name as it is now, whatever it was called when the plan was written. An opponent made by
    /// name keeps the one the person gave it, whichever deck it is linked to, as it does on Siding.
    pub fn in_use(&self, app: &App, me: &StoredDeck) -> (DeckSiding, Vec<(String, Matchup)>) {
        self.used_in(app, me, self.field_of(app, &me.entry.id))
    }

    /// The plans in use across the field `web`, and those kept beside them.
    pub(crate) fn used_in(
        &self,
        app: &App,
        me: &StoredDeck,
        web: Option<&DeckWeb>,
    ) -> (DeckSiding, Vec<(String, Matchup)>) {
        let siding = siding_of(app, me);
        let decks = web.map(|web| self.decks_of(web)).unwrap_or_default();
        let theirs = decks.iter().map(|d| &d.entry).filter(|d| d.id != me.entry.id);
        let theirs: Vec<(&str, &str)> = theirs.map(|d| (d.id.as_str(), d.name.as_str())).collect();
        let second: Vec<_> = siding.beside(&theirs).into_iter().map(|(who, m)| (who, m.clone())).collect();
        let used = |m: &Matchup| !second.iter().any(|(_, s)| s.id == m.id);
        let now = |m: Matchup| {
            let theirs =
                theirs.iter().find(|(id, _)| m.deck_id.as_deref() == Some(id)).map(|(_, name)| (*name).to_string());
            Matchup { name: theirs.unwrap_or(m.name), ..m }
        };
        (DeckSiding { matchups: siding.matchups.into_iter().filter(used).map(now).collect() }, second)
    }

    /// `fileText`: a web as a `.ydkw`, every deck as its `.ydkx`, groups and all.
    ///
    /// # Errors
    ///
    /// A deck's payload holds a number that is not finite.
    pub fn file_text(&mut self, app: &App, web: &DeckWeb) -> Kept<String> {
        // As they are kept: a deck saved a moment ago is in the file as it was saved.
        for entry in &web.entries {
            let _ = self.as_kept(app, &entry.deck_id);
        }
        let decks = self.decks_of(web).into_iter().map(|stored| {
            let entry = web.entry(&stored.entry.id);
            WebFileDeck {
                id: stored.entry.id.clone(),
                name: stored.entry.name.clone(),
                document: YdkDocument {
                    deck: stored.entry.deck.clone(),
                    extended: stored.extended.clone(),
                    ..YdkDocument::default()
                },
                mine: entry.is_some_and(|e| e.mine),
                share: entry.and_then(|e| e.share),
            }
        });
        let file = WebFile { name: web.name.clone(), notes: web.notes.clone(), decks: decks.collect() };
        web_codec::write(&file).map_err(|why| format!("{why}"))
    }

    /// `open`: a `.ydkw`'s web made anew, each of its decks a new deck, so the same file opened twice is two webs, and a
    /// plan against another deck of the file follows it to its new id. The web's name and how many decks it has, or none
    /// when the words hold no web.
    ///
    /// # Errors
    ///
    /// The library cannot be written.
    pub fn open(&mut self, app: &mut App, text: &str) -> Kept<Option<(String, usize)>> {
        let Some(file) = web_codec::read(text) else { return Ok(None) };
        if let Some(why) = file.too_many() {
            return Err(why);
        }
        let made: Vec<String> = file.decks.iter().map(|_| new_id()).collect();
        let ids: Vec<(&str, &str)> = file.decks.iter().zip(&made).map(|(d, to)| (d.id.as_str(), to.as_str())).collect();
        let library = app.library.as_deref().ok_or(NO_LIBRARY)?;
        let mut entries = Vec::new();
        for (deck, (_, id)) in file.decks.iter().zip(&ids) {
            let extended = deck_siding::remap(deck.document.extended.as_ref(), &ids);
            decks::save(library, id, &deck.name, &deck.document.deck, extended.as_ref(), "", now())
                .map_err(|why| why.to_string())?;
            entries.push(deck_web::entry_of(id, deck.mine, deck.share));
        }
        let (name, size) = (file.name.clone(), entries.len());
        self.made(app, DeckWeb { id: new_id(), name: file.name, notes: file.notes, entries, ..empty_web() });
        self.reread(app);
        Ok(Some((name, size)))
    }
}

/// Whether a web's name or notes were typed since this was last asked and are still to be written: the window writes them a
/// moment after the last key ([`keep_typed`]), as it does what is typed on Prep.
pub fn typed(app: &mut App) -> bool {
    let fresh = app.held::<Webs>().is_some_and(|webs| webs.typed && !webs.told);
    if fresh {
        app.with(|webs: &mut Webs, _| webs.told = true);
    }
    fresh
}

/// Whether something the disk refused is still to be written.
pub fn owes(app: &App) -> bool {
    app.held::<Webs>().is_some_and(|of| of.typed && of.failed.is_some())
}

/// Why the last write failed, while none went well since.
pub fn why_not(app: &App) -> Option<&str> {
    app.held::<Webs>()?.failed.as_deref()
}

/// Whether anything typed is not in the library yet, for whatever reason.
pub fn owed(app: &App) -> bool {
    app.held::<Webs>().is_some_and(|of| of.typed || of.writing.is_some())
}

/// Whether a write is under way.
pub fn writes(app: &App) -> bool {
    app.held::<Webs>().is_some_and(|of| of.writing.is_some())
}

/// What came of a write that was under way, and whether any is still.
pub fn hear(app: &mut App) -> bool {
    if app.held::<Webs>().is_none_or(|webs| webs.writing.is_none()) {
        return false;
    }
    app.with(|webs: &mut Webs, app| {
        webs.hear(app);
        webs.writing.is_some()
    })
}

/// What was typed written now: a moment after the last key, and as the window closes.
pub fn keep_typed(app: &mut App) {
    if app.held::<Webs>().is_some_and(|webs| webs.typed) {
        app.with(|webs: &mut Webs, app| webs.write(app));
    }
}

/// A new matchup's id (`"m-${Random.nextLong().toULong().toString(36)}"`).
pub fn new_matchup() -> String {
    let id = new_id().replace('-', "");
    let mut n = u64::from_str_radix(&id[..16], 16).unwrap_or(0);
    let mut out = Vec::new();
    while n > 0 || out.is_empty() {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
    }
    format!("m-{}", out.iter().rev().collect::<String>())
}

/// A web with nothing in it.
fn empty_web() -> DeckWeb {
    DeckWeb {
        id: String::new(),
        name: String::new(),
        notes: String::new(),
        entries: Vec::new(),
        updated_at_epoch_ms: 0,
    }
}

/// A deck saved as a new one. Its id.
fn keep(app: &App, name: &str, deck: &Deck, extended: Option<&Object>, notes: &str) -> Kept<String> {
    let library = app.library.as_deref().ok_or(NO_LIBRARY)?;
    let id = new_id();
    decks::save(library, &id, name, deck, extended, notes, now()).map_err(|why| why.to_string())?;
    Ok(id)
}

fn forget(app: &App, deck: &str) -> Kept<()> {
    let library = app.library.as_deref().ok_or(NO_LIBRARY)?;
    decks::delete(library, deck).map_err(|why| why.to_string())
}

/// `putExtended`: one key of the builder's payload set, or taken out with none: not an edit to the deck, so nothing to undo
/// and nothing unsaved.
fn put_extended(state: &mut BuilderState, key: &str, value: Option<Element>) {
    let mut next = Object::default();
    for (k, v) in state.extended.iter().flat_map(Object::entries).filter(|(k, _)| *k != key) {
        next.put(k, v.clone());
    }
    if let Some(value) = value {
        next.put(key, value);
    }
    state.extended = (!next.is_empty()).then_some(next);
}

/// A deck's cards as they stand (`deckOf`): the builder's while the deck is on it, else the saved ones.
pub fn deck_of<'a>(app: &'a App, stored: &'a StoredDeck) -> &'a Deck {
    if app.builder.deck_id.as_deref() == Some(&*stored.entry.id) { &app.builder.deck } else { &stored.entry.deck }
}

/// A deck's payload as it stands (`extendedOf`), by the same rule: the builder's groups may be newer than the saved ones.
pub fn extended_of(app: &App, stored: &StoredDeck) -> Option<Object> {
    let state = &app.builder;
    if state.deck_id.as_deref() == Some(&*stored.entry.id) {
        deck_groups_codec::write(state.extended.as_ref(), &state.stored_groups())
    } else {
        stored.extended.clone()
    }
}

/// A deck's plans as they stand (`sidingOf`).
pub fn siding_of(app: &App, stored: &StoredDeck) -> DeckSiding {
    let state = &app.builder;
    let builders = state.deck_id.as_deref() == Some(&*stored.entry.id);
    deck_siding::read(if builders { state.extended.as_ref() } else { stored.extended.as_ref() })
}

/// The plans a deck is sided by ([`Webs::in_use`]): what is drilled, checked and practised is one plan for each opponent.
pub fn in_use(app: &App, stored: &StoredDeck) -> DeckSiding {
    app.held::<Webs>().map_or_else(|| siding_of(app, stored), |webs| webs.in_use(app, stored).0)
}

/// The same for the event the deck is taken to, against its field.
pub fn in_use_at_event(app: &App, stored: &StoredDeck) -> DeckSiding {
    let used = |webs: &Webs| webs.used_in(app, stored, webs.event_field(app, &stored.entry.id)).0;
    app.held::<Webs>().map_or_else(|| siding_of(app, stored), used)
}

/// The webs read, for the pages that show them without asking (`load`): once the library is there.
pub fn start(app: &mut App) {
    app.with(|_: &mut Webs, _| ());
    prep::start(app);
}

/// The web of the deck on the builder, and the deck's id.
pub fn on_builder(app: &App) -> Option<(&DeckWeb, &str)> {
    let id = app.builder.deck_id.as_deref()?;
    let web = app.held::<Webs>()?.library.web_of(Some(id))?;
    Some((web, id))
}

/// The saved decks read again, by every page that shows them.
pub fn reread(app: &mut App) {
    app.with(|webs: &mut Webs, app| webs.reread(app));
    library::reread(app);
}

/// A file the person chose, called `name`, for the web `into`, or for none (`openFile`): a `.ydkw` is a new web, a deck's
/// file a deck of the web it was asked for.
pub fn file(app: &mut App, into: Option<&str>, name: &str, text: &str) {
    if web_codec::is_web(text) {
        open_text(app, text);
        return;
    }
    let Some(into) = into else {
        app.note("That is a deck, not a web: open a web first, then Import deck");
        return;
    };
    // `substringBeforeLast('.')`.
    let base = name.rfind('.').map_or(name, |at| &name[..at]).to_string();
    add_deck(app, into, &base, &ydk_codec::parse(text).document);
}

/// A deck's code read for the web `into` (`scanInto`), under the name it carried.
pub fn code(app: &mut App, into: &str, text: &str) {
    match deck_exports::read_codes(text, &Miniz) {
        None => app.note("That code holds no deck"),
        Some(found) => {
            let name = found.name.as_deref().unwrap_or(crate::imports::SCANNED);
            add_deck(app, into, name, &found.parsed.document);
        }
    }
}

/// A deck read put in the web `into`, and said; one that holds far more than a deck can is not, and that is said.
pub fn add_deck(app: &mut App, into: &str, name: &str, document: &YdkDocument) {
    if let Some(why) = document.deck.too_many() {
        app.note(why);
        return;
    }
    let (web, added) = app.with(|webs: &mut Webs, app| {
        let web = webs.library.by_id(Some(into)).map(|w| w.name.clone()).unwrap_or_default();
        (web, webs.add(app, into, name, document, ""))
    });
    let added = added.map(|_| format!("Added \u{201c}{name}\u{201d} to {web}"));
    app.note_ended(added.map_err(|why| format!("The deck was not added: {why}")));
    library::reread(app);
}

/// A `.ydkw`'s words opened, and the Format page turned to with it.
pub fn open_text(app: &mut App, text: &str) {
    if let Some(why) = web_codec::read(text).and_then(|file| file.too_many()) {
        app.note(why);
        return;
    }
    let opened = app.with(|webs: &mut Webs, app| webs.open(app, text));
    match opened {
        Ok(Some((name, size))) => {
            app.go(PageId::Format, None);
            app.note(format!("Opened \u{201c}{name}\u{201d}: {size} decks"));
        }
        Ok(None) => app.note("That file holds no web"),
        Err(why) => app.failed(format!("The web was not opened: {why}")),
    }
    library::reread(app);
}
