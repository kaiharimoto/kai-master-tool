//! The person's saved decks as every page reads them (`DeckRepository` as `DecksPage.kt`, `DeckVersionStore.kt` and
//! `VersionsWiring.kt` use it): read, saved, opened, duplicated and deleted, with the versions kept beside them.
//!
//! What a page shows of them is [`Library`], read again when what it was read from may have changed. The words the page
//! finds decks by, and the tag it keeps to, are kept here too, so they stand while another page is looked at.

use neue_core::deck::untitled::{in_a_file, or_untitled};
use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_core::deck::deck_groups_codec;
use neue_core::deck::deck_versions::{self, DeckVersion, Saved};
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::library::deck_library::starting_deck;
use neue_core::library::deck_tags;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_core::sync::sha256;
use neue_core::ydk::{file_names, ydk_codec};
use neue_profile::{DataRoot, halves};
use neue_store::decks::{self, StoredDeck};
use neue_store::shelf::{Answer, Asked, Shelf, waited};
use neue_store::{Database, Seen};

use crate::backups;
use crate::builder::BuilderState;
use crate::reader::shelf::{self, Books};
use crate::shell::{App, Field, Held, Note};
use crate::webs::Webs;
use crate::work::{Came, Work};

/// `DeckBuilderState`'s first name, a deck saved with no name of its own.
pub use neue_core::deck::untitled::UNTITLED;

/// How many rows' heights are kept, a library many times over.
const HEIGHTS: usize = 8192;

/// A deck in the list, and the cards in it the search found it by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its place in [`Library::decks`].
    pub at: usize,
    /// The names of the cards, when it was not only its name or a tag that matched.
    pub cards: Vec<String>,
}

/// The saved decks as the Decks page shows them.
pub struct Library {
    /// Every deck, the last changed first; none until they are read.
    decks: Option<Vec<StoredDeck>>,
    /// Each deck's tags, in the same order.
    tags: Vec<Vec<String>>,
    /// The pool those were read off the cards of.
    tagged: Option<Arc<CardIndex>>,
    /// Every tag there is and how many decks carry it, the most used first.
    all_tags: Vec<(String, usize)>,
    /// The decks that answer the search and the tag, in order.
    found: Vec<Found>,
    /// How many chapters each deck's guide has, for those with one.
    guides: HashMap<String, usize>,
    /// How high the rows were measured to be, by everything that is measured in one: a page of three hundred decks shows ten, and
    /// asks how high each of them is at every layout.
    tall: RefCell<HashMap<String, i32>>,
    /// Those not counted yet, under way.
    counting: Option<Work<()>>,
    /// All of them, under way, where the window waits for no disk.
    whole: Option<Work<HashMap<String, usize>>>,
    /// When they were read, which each row's age is counted from.
    read_at: i64,
    /// What they were read from.
    from: Option<Stamp>,
    /// What the page finds decks by.
    pub filter: Field,
    /// Whether that field has the keys.
    pub finding: bool,
    /// The tag kept to.
    pub tag: Option<String>,
    /// The deck whose row the pointer is on, by its id.
    pub hovered: Option<String>,
    /// The time, in epoch milliseconds.
    pub clock: fn() -> i64,
}

/// What a reading was made from: the deck on the builder, whether it is saved, the pool, and the guides as last written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Stamp(Option<String>, bool, usize, u64, u64);

impl Stamp {
    pub(crate) fn of(app: &App) -> Self {
        let guides = app.held::<Books>().map_or(0, |books| books.version);
        Stamp(app.builder.deck_id.clone(), app.builder.dirty, app.builder.cards.cards().len(), guides, app.every.came)
    }

    /// Whether all that is new since `was` is that the decks came which were asked for then.
    pub(crate) fn only_came(&self, was: Option<&Stamp>) -> bool {
        was.is_some_and(|was| was != self && Stamp(was.0.clone(), was.1, was.2, was.3, self.4) == *self)
    }
}

/// How long a page waits for the disk as it opens, where the window does not wait for it: an ordinary one has answered by then, and
/// the page is whole in its first frame. From one that sleeps it comes when it comes, and what was read before stands until then.
const PATIENCE: Duration = Duration::from_millis(40);

/// The saved decks as they were last read, and those on their way.
#[derive(Default)]
pub(crate) struct Every {
    /// None until they were read once: there may be some, and nobody is told that there are none.
    last: Option<Vec<StoredDeck>>,
    asked: Option<Asked<Option<Vec<StoredDeck>>>>,
    /// Copies on their way, which stand among them ([`duplicates`]).
    copies: Vec<Copying>,
    /// The app closes on a slow drive: no version is worth waiting for. The next opening gives a deck the one it lacks.
    hurries: Arc<AtomicBool>,
    /// How often some came after whoever asked for them had gone on.
    came: u64,
}

/// Every saved deck, the last changed first, and before them the copies that are on their way; none where they cannot be read, and what
/// was read before stands. `known`: those that just came, and no others.
pub(crate) fn every(app: &mut App, known: bool) -> Option<Vec<StoredDeck>> {
    let mut all = every_kept(app, known)?;
    let copies = app.every.copies.iter().map(|copying| &copying.copy);
    let new: Vec<StoredDeck> = copies.filter(|copy| all.iter().all(|d| d.entry.id != copy.entry.id)).cloned().collect();
    all.splice(0..0, new.into_iter().rev());
    Some(all)
}

fn every_kept(app: &mut App, known: bool) -> Option<Vec<StoredDeck>> {
    let Some(library) = &mut app.library else { return Some(Vec::new()) };
    if !library.waits_for_nobody() {
        return decks::all(library).ok();
    }
    if known {
        return app.every.last.clone();
    }
    let asked = library.ask("every deck", |library| decks::all(library).ok());
    match asked.within(PATIENCE) {
        Answer::Came(Some(all)) => {
            app.every.asked = None;
            app.every.last = Some(all.clone());
            Some(all)
        }
        Answer::Came(None) | Answer::Never => None,
        Answer::Waits => {
            app.every.asked = Some(asked);
            app.every.last.clone()
        }
    }
}

/// Whether the decks came that somebody asked for and did not wait for: the pages that show them read them again.
pub fn came(app: &mut App) -> bool {
    let came = match app.every.asked.as_ref().map(Asked::now) {
        None | Some(Answer::Waits) => return false,
        Some(Answer::Came(all)) => all,
        Some(Answer::Never) => None,
    };
    app.every.asked = None;
    let Some(all) = came else { return false };
    app.every.last = Some(all);
    app.every.came += 1;
    true
}

impl Held for Library {
    fn make(_: &App) -> Self {
        Library {
            decks: None,
            tags: Vec::new(),
            tagged: None,
            all_tags: Vec::new(),
            found: Vec::new(),
            guides: HashMap::new(),
            tall: RefCell::default(),
            counting: None,
            whole: None,
            read_at: 0,
            from: None,
            filter: Field::default(),
            finding: false,
            tag: None,
            hovered: None,
            clock: now,
        }
    }
}

impl Library {
    /// Every deck, the last changed first; none until they are read.
    pub fn decks(&self) -> Option<&[StoredDeck]> {
        self.decks.as_deref()
    }

    /// The deck called `id`.
    pub fn deck(&self, id: &str) -> Option<&StoredDeck> {
        self.decks.as_ref()?.iter().find(|d| d.entry.id == id)
    }

    /// The decks that answer the search and the tag, in order.
    pub fn found(&self) -> &[Found] {
        &self.found
    }

    /// The tags of the deck at `at`.
    pub fn tags(&self, at: usize) -> &[String] {
        self.tags.get(at).map_or(&[], Vec::as_slice)
    }

    /// Every tag and how many decks carry it, the most used first.
    pub fn all_tags(&self) -> &[(String, usize)] {
        &self.all_tags
    }

    /// When the decks were read, in epoch milliseconds.
    pub fn read_at(&self) -> i64 {
        self.read_at
    }

    /// The decks read again, their tags and what is found among them with them.
    pub fn read(&mut self, app: &mut App) {
        self.tall.borrow_mut().clear();
        let stamp = Stamp::of(app);
        let known = stamp.only_came(self.from.as_ref());
        self.from = Some(stamp);
        self.read_at = (self.clock)();
        // A library that cannot be read shows what was read before it.
        let Some(mut all) = every(app, known) else { return };
        // A web's decks are left to their web.
        let webs = app.held::<Webs>().map(Webs::library);
        all.retain(|d| !webs.is_some_and(|webs| webs.holds(&d.entry.id)));
        let cards = &app.builder.cards;
        // A deck of the same cards, in the same pool, has the tags it had.
        let same = self.tagged.as_ref().is_some_and(|was| Arc::ptr_eq(was, cards));
        let was = self.decks.iter().flatten().zip(std::mem::take(&mut self.tags)).filter(|_| same);
        let mut was: HashMap<&str, _> = was.map(|(d, tags)| (d.entry.id.as_str(), (&d.entry.deck, tags))).collect();
        let tags = all.iter().map(|d| match was.remove(d.entry.id.as_str()) {
            Some((deck, tags)) if *deck == d.entry.deck => tags,
            _ => deck_tags::of(&d.entry.deck, |id| cards.by_id(id)),
        });
        self.tags = tags.collect();
        self.tagged = Some(cards.clone());
        self.all_tags = counted(&self.tags);
        self.count(app, &all);
        self.decks = Some(all);
        self.find(app);
    }

    /// How many chapters the guides of `all` have, as far as that is known by now.
    fn count(&mut self, app: &App, all: &[StoredDeck]) {
        let ids = all.iter().map(|d| d.entry.id.as_str());
        if !app.library.as_ref().is_some_and(Shelf::waits_for_nobody) {
            (self.guides, self.counting) = shelf::chapters_so_far(app, ids);
            return;
        }
        let ids: Vec<String> = ids.map(String::from).collect();
        match shelf::chapters_within(app, &ids, PATIENCE) {
            Ok(guides) => (self.guides, self.counting) = (guides, None),
            // Those known from before stand until then.
            Err(counting) => self.whole = Some(counting),
        }
    }

    /// How many chapters the guide of the deck called `id` has; none without one.
    pub fn guide(&self, id: &str) -> Option<usize> {
        self.guides.get(id).copied()
    }

    /// How high the words `said` stand, `measured` the first time they are asked about.
    pub fn tall(&self, said: String, measured: impl FnOnce() -> i32) -> i32 {
        let mut tall = self.tall.borrow_mut();
        // Every search finds other cards to say, so what was measured is not kept for ever.
        if tall.len() >= HEIGHTS && !tall.contains_key(&said) {
            tall.clear();
        }
        *tall.entry(said).or_insert_with(measured)
    }

    /// How many heights are kept: the same after a layout that measured nothing anew.
    pub fn heights(&self) -> usize {
        self.tall.borrow().len()
    }

    /// The guides as they were counted away from the window, once they all are. Whether they are now.
    pub fn hear(&mut self, app: &App) -> bool {
        match self.whole.as_ref().and_then(Work::next) {
            None => {}
            Some(Came::Found(guides)) => {
                (self.guides, self.whole) = (guides, None);
                return true;
            }
            Some(_) => self.whole = None,
        }
        let over = shelf::counted_all(&mut self.counting);
        if over {
            self.guides = shelf::chapters(app, self.decks.iter().flatten().map(|d| d.entry.id.as_str()));
        }
        over
    }

    /// The same when what they were read from has changed since. Whether it had.
    pub fn follow(&mut self, app: &mut App) -> bool {
        let stale = self.from.as_ref() != Some(&Stamp::of(app));
        if stale {
            self.read(app);
        }
        stale
    }

    /// What is found among them, after the words or the tag changed.
    pub fn find(&mut self, app: &App) {
        let cards = &app.builder.cards;
        let words = self.filter.text();
        let blank = kotlin::is_blank(words);
        let mut found = Vec::new();
        for (at, stored) in self.decks.iter().flatten().enumerate() {
            let own = self.tags(at);
            if self.tag.as_ref().is_some_and(|tag| !own.contains(tag)) {
                continue;
            }
            let entry = &stored.entry;
            if let Some(why) = deck_tags::search(&entry.name, &entry.deck, own, words, |id| cards.by_id(id)) {
                found.push(Found { at, cards: if blank { Vec::new() } else { why.cards } });
            }
        }
        self.found = found;
    }

    /// Keeps to `tag`, or to every deck when it is the one kept to already.
    pub fn keep_to(&mut self, app: &App, tag: Option<&str>) {
        self.tag = tag.filter(|t| self.tag.as_deref() != Some(*t)).map(String::from);
        self.find(app);
    }
}

/// Every tag and how many decks carry it: the most used first, then by name.
fn counted(tags: &[Vec<String>]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for tag in tags.iter().flatten() {
        match out.iter_mut().find(|(seen, _)| seen == tag) {
            Some((_, n)) => *n += 1,
            None => out.push((tag.clone(), 1)),
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| kotlin::compare(&a.0, &b.0)));
    out
}

/// The decks read again and shown as they are now, after something changed them.
pub fn reread(app: &mut App) {
    app.with(|library: &mut Library, app| library.read(app));
}

/// The deck on the builder as it stood when its save was asked for (`DeckBuilderState.Standing`), so that what is done to the
/// builder next is never written under its id: under its id, or a new one on its first save, its name or Untitled deck, its groups
/// written into its payload beside every key the builder does not own.
struct Standing {
    id: String,
    /// Of a deck that was in no library as its first save was asked for: whether it, or one asked for since, came there. Until one
    /// did the deck is nowhere, and has no id.
    landed: Option<Arc<AtomicBool>>,
    name: String,
    deck: Deck,
    extended: Option<Object>,
    /// The covers it is given once it is there.
    owes: Vec<i32>,
    cards: Arc<CardIndex>,
}

impl Standing {
    fn of(state: &BuilderState) -> Self {
        Standing {
            id: state.deck_id.clone().unwrap_or_else(new_id),
            landed: state.deck_id.is_none().then(Arc::default),
            name: named(&state.name).to_string(),
            deck: state.deck.clone(),
            extended: deck_groups_codec::write(state.extended.as_ref(), &state.stored_groups()),
            owes: state.owes.clone(),
            cards: Arc::clone(&state.cards),
        }
    }

    /// Whether the builder still has this deck as it was, so that it is saved once this is.
    fn is_still(&self, state: &BuilderState) -> bool {
        state.deck_id.as_deref() == Some(&self.id)
            && state.deck == self.deck
            && named(&state.name) == self.name
            && deck_groups_codec::write(state.extended.as_ref(), &state.stored_groups()) == self.extended
    }

    /// Written, its notes kept.
    fn write(&self, library: &Database) -> Result<(), String> {
        let notes = decks::by_id(library, &self.id).map_err(|why| why.to_string())?;
        let notes = notes.map(|stored| stored.entry.notes).unwrap_or_default();
        decks::save(library, &self.id, &self.name, &self.deck, self.extended.as_ref(), &notes, now())
            .map_err(|why| why.to_string())?;
        if let Some(landed) = &self.landed {
            landed.store(true, Ordering::SeqCst);
        }
        Ok(())
    }

    /// Whether the deck is nowhere yet, as far as is known.
    fn unborn(&self) -> bool {
        self.landed.as_ref().is_some_and(|landed| !landed.load(Ordering::SeqCst))
    }

    /// Its version kept (`keepVersion`): only once the pool is read, since prints are by card.
    fn keep_version(&self, root: &DataRoot, hurries: &AtomicBool) {
        if self.cards.cards().is_empty() {
            return;
        }
        let saved = Saved {
            deck_id: &self.id,
            deck: &self.deck,
            name: &self.name,
            at: now(),
            parent_deck: None,
            parent_print: None,
        };
        record_unless(hurries, root, &saved, Some(&|id| self.cards.by_id(id)));
    }
}

/// The deck on the builder saved whole (`DeckBuilderState.save`), its notes kept ([`Standing`]).
///
/// # Errors
///
/// The library cannot be written, said in words.
pub fn save(library: &Database, state: &mut BuilderState) -> Result<(), String> {
    let standing = Standing::of(state);
    standing.write(library)?;
    state.stand_on(Some(standing.id));
    state.extended = standing.extended;
    state.dirty = false;
    Ok(())
}

/// A save of the deck on the builder that was asked for and not heard of yet ([`save_away`]).
pub struct Saving {
    standing: Arc<Standing>,
    asked: Asked<Result<Option<Seen>, Unsaved>>,
    /// The person asked for it, and is told.
    by_hand: bool,
}

/// Why a deck was not saved.
#[derive(Debug)]
pub struct Unsaved {
    /// In words.
    pub why: String,
    /// The library went away with its drive.
    pub gone: bool,
}

/// What came of a save that was asked for.
#[derive(Debug)]
pub struct Heard {
    /// The library's file after it, or why it was not written.
    pub came: Result<Option<Seen>, Unsaved>,
    /// Whether the person asked for it.
    pub by_hand: bool,
}

/// Whether the deck on the builder is being saved as it stands.
pub fn being_saved(app: &App) -> bool {
    app.saving.as_ref().is_some_and(|saving| saving.standing.is_still(&app.builder))
}

/// The deck on the builder saved, and its version kept, by the library's own thread ([`neue_store::shelf`]): [`heard`] says what came
/// of it, and until then the deck is not said to be saved. One that waits still is not written: this one has all of it.
pub fn save_away(app: &mut App, by_hand: bool) {
    let before = app.saving.take();
    let mut standing = Standing::of(&app.builder);
    let mut by_hand = by_hand;
    if let Some(before) = before {
        by_hand |= before.by_hand;
        if before.standing.id == standing.id {
            standing.landed.clone_from(&before.standing.landed);
        }
    }
    app.builder.stand_on(Some(standing.id.clone()));
    let root = app.folder.clone();
    let Some(library) = &mut app.library else { return };
    let standing = Arc::new(standing);
    let (away, written) = (Arc::clone(&standing), Arc::new(AtomicBool::new(false)));
    let (writes, folder) = (Arc::clone(&written), root.clone());
    let asked = library.ask("the deck", move |library| {
        if let Err(why) = away.write(library) {
            return Err(Unsaved { why, gone: neue_store::gone(library) });
        }
        writes.store(true, Ordering::SeqCst);
        Ok(folder.and_then(|root| neue_store::seen(&root, library)))
    });
    // Its version is made of all those before it, each a file to read: whatever else is to be saved goes first.
    if let Some(root) = root {
        let (version, hurries) = (Arc::clone(&standing), Arc::clone(&app.every.hurries));
        library.ask_last(move |_| {
            if written.load(Ordering::SeqCst) {
                version.keep_version(&root, &hurries);
            }
        });
    }
    app.saving = Some(Saving { standing, asked, by_hand });
}

/// What came of the save that was asked for, once: the deck is saved from then on where it is still as it was.
pub fn heard(app: &mut App) -> Option<Heard> {
    let came = match app.saving.as_ref()?.asked.now() {
        Answer::Waits => return None,
        Answer::Came(came) => came,
        Answer::Never => Err(Unsaved { why: "something went wrong in the app".into(), gone: false }),
    };
    let Saving { standing, by_hand, .. } = app.saving.take()?;
    let state = &mut app.builder;
    if came.is_ok() {
        if standing.is_still(state) {
            state.extended.clone_from(&standing.extended);
            state.dirty = false;
        }
        pay(app, &standing);
    } else if standing.unborn() && state.deck_id.as_deref() == Some(&standing.id) {
        state.stand_on(None);
    }
    Some(Heard { came, by_hand })
}

/// The covers `of` came with chosen for it, now that it is in the library.
fn pay(app: &mut App, of: &Standing) {
    if !of.owes.is_empty() {
        set_covers(app, &of.id, Some(of.owes.clone()));
        app.builder.paid(&of.id);
    }
}

/// How long the library is waited for as the app closes, to be asked whether it has the deck.
const ASKED: std::time::Duration = std::time::Duration::from_secs(1);

/// Whether the library has the builder's deck just as it stands: its cards, its name and what it holds beside them. A deck
/// changed and changed back is; one the library does not answer for within a moment is not.
pub fn is_kept(app: &App) -> bool {
    let state = &app.builder;
    // One that was just refused is not waited for again.
    let (Some(library), Some(id), false) = (&app.library, &state.deck_id, state.prefs.auto_save) else { return false };
    let had = waited(library);
    let _ = library.busy_timeout(had.min(ASKED).min(library.left()));
    let stored = decks::by_id(library, id);
    let _ = library.busy_timeout(had);
    let Ok(Some(stored)) = stored else { return false };
    let now = deck_groups_codec::write(state.extended.as_ref(), &state.stored_groups());
    stored.entry.name == named(&state.name) && stored.entry.deck == state.deck && lies_beside(&stored, now.as_ref())
}

/// Whether `extended` is what `stored` holds beside its cards, as it is or as this build would write it again.
fn lies_beside(stored: &StoredDeck, extended: Option<&Object>) -> bool {
    let had = stored.extended.as_ref();
    extended == had || extended == deck_groups_codec::write(had, &deck_groups_codec::read(had)).as_ref()
}

/// Whether a deck of the library's is what `text`, a `.ydkx`, holds (`libraryHolds`): called `name` as a file's name has it,
/// with its cards and what lies beside them. One the library does not answer for within a moment is not.
pub fn holds_copy(app: &App, name: &str, text: &str) -> bool {
    let Some(library) = &app.library else { return false };
    let copy = ydk_codec::parse(text).document;
    // No deck of the library's is so large, and Open says why.
    if copy.deck.too_many().is_some() {
        return false;
    }
    let had = waited(library);
    let _ = library.busy_timeout(had.min(ASKED).min(library.left()));
    let all = decks::all(library);
    let _ = library.busy_timeout(had);
    let called = |stored: &StoredDeck| file_names::safe(&format!("{}.ydkx", in_a_file(&stored.entry.name)));
    let name = format!("{name}.ydkx");
    all.unwrap_or_default().iter().any(|stored| {
        called(stored) == name && stored.entry.deck == copy.deck && lies_beside(stored, copy.extended.as_ref())
    })
}

/// Where what does not read is kept (`UnreadDocuments`).
const UNREAD: &str = "backups/unread";

/// What decks hold beside their cards and does not read, kept whole in files of its own, and the decks let go of it, so they
/// can be saved and synced again (`UnreadDocuments`, B643). Sync then meets its place afresh, and takes the groups back from
/// another device. What cannot be kept stays where it is, and [`decks::save`] writes nothing over it. Asked as the library is
/// opened, and said.
pub fn set_aside(app: &mut App) {
    let (Some(library), Some(root)) = (&mut app.library, &app.folder) else { return };
    let Ok(unread) = decks::unread(library) else { return };
    if unread.is_empty() {
        return;
    }
    let keep = |of: &decks::Unread| -> Result<(), String> {
        let plain = |c: char| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' };
        let id: String = of.id.chars().map(plain).take(80).collect();
        let at = format!("{UNREAD}/deck-{id}-{}.json", &sha256::hex(of.text.as_bytes())[..12]);
        let said = |why: neue_profile::Refusal| why.to_string();
        root.create_dir(UNREAD).map_err(said)?;
        if root.read(&at).ok().as_deref() != Some(of.text.as_bytes()) {
            root.write(&at, of.text.as_bytes()).map_err(said)?;
        }
        if root.read(&at).map_err(said)? == of.text.as_bytes() { Ok(()) } else { Err("it was not kept whole".into()) }
    };
    let mut let_go = |of: &decks::Unread| -> Result<(), String> {
        let one = library.transaction().map_err(|why| why.to_string())?;
        crate::sync::meet_afresh(&one)?;
        decks::let_go(&one, of).and_then(|()| one.commit()).map_err(|why| why.to_string())
    };
    let (kept, stay): (Vec<_>, Vec<_>) = unread.iter().partition(|of| keep(of).and_then(|()| let_go(of)).is_ok());
    let names = |of: &[&decks::Unread]| {
        of.iter().map(|of| format!("\u{201c}{}\u{201d}", of.name)).collect::<Vec<_>>().join(", ")
    };
    // Said this once, and what else the start has to say comes after it: it is said beside this, never in its place.
    let mut says = |words: String| app.notes.beside(Note::new(words).lasting(30_000).staying());
    if !kept.is_empty() {
        says(format!(
            "The groups and siding of {} could not be read. Nothing was deleted: they are kept in {UNREAD} in the data folder. \
             If this device syncs, the next sync brings back what your other devices hold.",
            names(&kept)
        ));
    }
    if !stay.is_empty() {
        says(format!(
            "The groups and siding of {} could not be read or set aside, so it cannot be saved. Free some space, and open the app again.",
            names(&stay)
        ));
    }
}

/// The deck on the builder saved, and its version kept. Why not, when it was not.
///
/// # Errors
///
/// The library cannot be written, said in words.
pub fn save_builder(app: &mut App) -> Result<(), String> {
    let Some(library) = &app.library else { return Err("there is no library to save it in".into()) };
    // One that is under way ends first, and is not heard of: this one is written over it.
    library.settle();
    let unborn = app.saving.take().is_some_and(|before| before.standing.unborn());
    let standing = Standing::of(&app.builder);
    if let Err(why) = save(library, &mut app.builder) {
        if unborn {
            app.builder.stand_on(None);
        }
        return Err(why);
    }
    let standing = Standing { id: app.builder.deck_id.clone().unwrap_or_default(), ..standing };
    if let Some(root) = &app.folder {
        standing.keep_version(root, &app.every.hurries);
    }
    pay(app, &standing);
    Ok(())
}

/// What is said once the person's own save is done.
pub fn saved_words(app: &App) -> String {
    format!("Saved \"{}\".", named(&app.builder.name))
}

/// A deck's name, or what one with none is called.
pub fn named(name: &str) -> &str {
    or_untitled(name)
}

/// Whether the deck called `id` is on the builder with changes that are not saved yet.
pub fn changed(app: &App, id: &str) -> bool {
    app.builder.dirty && app.builder.deck_id.as_deref() == Some(id)
}

/// A saved deck as it stands, which is as a person sees it: one that is on the builder with changes not saved yet, with them
/// ([`changed`]). What is saved stays as it is.
pub fn as_it_stands(app: &App, mut stored: StoredDeck) -> StoredDeck {
    if changed(app, &stored.entry.id) {
        let state = &app.builder;
        stored.extended = deck_groups_codec::write(state.extended.as_ref(), &state.stored_groups());
        (stored.entry.name, stored.entry.deck) = (named(&state.name).to_string(), state.deck.clone());
    }
    stored
}

/// What was made of a deck, `said`, and that it was made of changes not saved yet where it was.
pub(crate) fn with_changes(said: String, changed: bool) -> String {
    if changed { format!("{said}, {NOT_SAVED_YET}") } else { said }
}

/// What is said of whatever is made of a deck as it stands, and not as it was saved last ([`as_it_stands`]).
pub(crate) const NOT_SAVED_YET: &str = "with the changes you have not saved yet";

/// The deck called `id` put on the builder (`DeckBuilderState.load`). Whether it was there.
pub fn load(app: &mut App, id: &str) -> bool {
    let stored = app.library.as_deref().and_then(|library| decks::by_id(library, id).ok().flatten());
    let Some(stored) = stored else { return false };
    backups::opened_meanwhile(app, &stored);
    app.builder.load(stored);
    true
}

/// A deck of a web put on the builder, and the builder turned to (`openDeck`): a web's decks are gone through without a
/// question, so what is on the builder and not kept is saved as it goes.
pub fn open_kept(app: &mut App, id: &str) {
    app.go(crate::shell::PageId::Builder, None);
    step_to(app, id);
}

/// The same with the page left as it is. Whether the deck is on the builder now.
pub fn step_to(app: &mut App, id: &str) -> bool {
    if app.builder.deck_id.as_deref() == Some(id) {
        return true;
    }
    if !keep_standing(app) {
        return false;
    }
    let there = load(app, id);
    if !there {
        app.with(|webs: &mut Webs, app| webs.reread(app));
    }
    there
}

/// Why the deck here is not to be saved yet: a backup is being put back, and it would lie over the one just restored (B1370). One
/// never saved lies over none.
pub(crate) fn held_for_a_backup(app: &App) -> Option<String> {
    let name = named(&app.builder.name);
    (app.builder.deck_id.is_some() && backups::restoring(app))
        .then(|| format!("A backup is being put back. \u{201c}{name}\u{201d} can be saved once that is done"))
}

/// Whether it is so, which is said to the person.
pub fn waits_for_a_backup(app: &mut App) -> bool {
    let Some(why) = held_for_a_backup(app) else { return false };
    app.note(why);
    true
}

/// What stands on the builder saved, whatever Auto save says, a deck never saved included. Whether another may take its place:
/// not where it could not be saved, which is said, or the changes would be gone with it (B162, B320). Nor while a backup is put
/// back ([`waits_for_a_backup`]).
#[must_use]
pub fn keep_standing(app: &mut App) -> bool {
    let state = &app.builder;
    if app.library.is_none() || !state.unkept() {
        return true;
    }
    if waits_for_a_backup(app) {
        return false;
    }
    match save_builder(app) {
        Ok(()) => true,
        Err(why) => {
            app.failed(format!("The deck was not saved: {why}"));
            false
        }
    }
}

/// A copy of a deck that was asked for and not heard of yet: how it stands in the lists until then, what it is a copy of, and what
/// comes of it.
pub(crate) struct Copying {
    copy: StoredDeck,
    /// The id of what it is a copy of, and its name.
    source: String,
    of: String,
    /// Whether it has changes of the builder's that its source has not.
    changed: bool,
    asked: Asked<Result<(), String>>,
}

/// Whether a copy of the deck `id` was asked for and not heard of yet.
pub(crate) fn is_copied(app: &App, id: &str) -> bool {
    app.every.copies.iter().any(|copying| copying.source == id)
}

/// The deck called `id` duplicated (`duplicate`): a copy after its name, with its payload, its notes, its covers and its
/// version. Its new id, once all of it is kept.
///
/// # Errors
///
/// The library cannot be written, said in words.
pub fn duplicate(app: &mut App, id: &str) -> Result<String, String> {
    let copying = copies(app, id)?;
    let came = copying.asked.within(Duration::MAX);
    copied(app, &copying, came)
}

/// The same for the person, who does not wait for a slow drive: the copy stands among the decks at once, and it is said to be made
/// when it is ([`copies_heard`]).
pub fn duplicates(app: &mut App, id: &str) {
    match copies(app, id) {
        Ok(copying) => match copying.asked.within(PATIENCE) {
            Answer::Waits => app.every.copies.push(copying),
            came => _ = copy_said(app, &copying, came),
        },
        Err(why) => app.failed(format!("{NOT_DUPLICATED}: {why}")),
    }
    reread(app);
}

const NOT_DUPLICATED: &str = "The deck was not duplicated";

/// The copies that are made by now said, and those that could not be taken from the lists again. Whether there were any, and whether
/// all of them are kept.
pub fn copies_heard(app: &mut App) -> Option<bool> {
    let (mut any, mut kept) = (false, true);
    for copying in std::mem::take(&mut app.every.copies) {
        match copying.asked.now() {
            Answer::Waits => app.every.copies.push(copying),
            came => {
                kept &= copy_said(app, &copying, came);
                any = true;
            }
        }
    }
    if any {
        reread(app);
    }
    any.then_some(kept)
}

/// Whether a copy is still being made.
pub fn copies_wait(app: &App) -> bool {
    !app.every.copies.is_empty()
}

fn copy_said(app: &mut App, copying: &Copying, came: Answer<Result<(), String>>) -> bool {
    let made = copied(app, copying, came);
    let kept = made.is_ok();
    let made = made.map(|_| with_changes(format!("Duplicated \u{201c}{}\u{201d}", copying.of), copying.changed));
    app.note_ended(made.map_err(|why| format!("{NOT_DUPLICATED}: {why}")));
    kept
}

/// The copy of the deck called `id` asked of the library's own thread, its row and then every file that goes with it. Where one of
/// them is refused the row is taken out again.
fn copies(app: &mut App, id: &str) -> Result<Copying, String> {
    let held = app.held::<Library>().and_then(|library| library.deck(id)).cloned();
    let library = app.library.as_ref().ok_or("there is no library")?;
    // As the page has it; the thread reads it anew.
    let stored = match held {
        Some(stored) => stored,
        None => decks::by_id(library, id).map_err(|why| why.to_string())?.ok_or("the deck is gone")?,
    };
    let (stored, changed) = (as_it_stands(app, stored), changed(app, id));
    let library = app.library.as_mut().ok_or("there is no library")?;
    let (of, at, new) = (stored.entry.name.clone(), now(), new_id());
    let entry =
        DeckEntry { id: new.clone(), name: copy_name(&of), created_at: at, updated_at: at, ..stored.entry.clone() };
    let copy = StoredDeck { entry, ..stored };
    let (from, root, cards, named_of) =
        (id.to_string(), app.folder.clone(), Arc::clone(&app.builder.cards), of.clone());
    let standing = changed.then(|| copy.clone());
    let asked = library.ask_each(move |library| {
        let mut stored = decks::by_id(library, &from).map_err(|why| why.to_string())?.ok_or("the deck is gone")?;
        if let Some(standing) = standing {
            (stored.entry.name, stored.entry.deck, stored.extended) =
                (named_of, standing.entry.deck, standing.extended);
        }
        let (entry, extended) = (&stored.entry, stored.extended.as_ref());
        decks::save(library, &new, &copy_name(&entry.name), &entry.deck, extended, &entry.notes, at)
            .map_err(|why| why.to_string())?;
        let carried = root.map_or(Ok(()), |root| carry_in(library, &root, &cards, &from, &new));
        if carried.is_err() {
            let _ = decks::delete(library, &new);
        }
        carried
    });
    Ok(Copying { copy, source: id.to_string(), of, changed, asked })
}

fn copy_name(of: &str) -> String {
    format!("{of} copy")
}

/// What came of a copy: its covers are chosen as its source's, or what was kept for it by then goes.
fn copied(app: &mut App, copying: &Copying, came: Answer<Result<(), String>>) -> Result<String, String> {
    let (id, from) = (copying.copy.entry.id.clone(), &copying.source);
    match came {
        Answer::Came(Ok(())) => {
            let own = covers(app, from).to_vec();
            if !own.is_empty() {
                set_covers(app, &id, Some(own));
            }
            Ok(id)
        }
        Answer::Came(Err(why)) => {
            gone(app, &id);
            Err(why)
        }
        Answer::Waits | Answer::Never => {
            gone(app, &id);
            Err("something went wrong in the app".into())
        }
    }
}

/// What goes with a copy (`carryMeasurements`, `carryLearning`): it begins as its source's version, and takes its
/// Shootout's hands, what Ai learned of it, the goldfish's runs, the Mapper's library and the combos. What the folder will
/// not take is only not carried.
pub(crate) fn carry(app: &App, from: &str, to: &str) {
    let (Some(library), Some(root)) = (&app.library, &app.folder) else { return };
    let _ = carry_in(library, root, &app.builder.cards, from, to);
}

/// The same with what it needs of the app alone, on whatever thread.
fn carry_in(library: &Database, root: &DataRoot, cards: &CardIndex, from: &str, to: &str) -> Result<(), String> {
    let by_id = |id: &str| decks::by_id(library, id).ok().flatten();
    let Some(copy) = by_id(to) else { return Ok(()) };
    let source = by_id(from);
    let find = |id: CardId| cards.by_id(id);
    let known = !cards.cards().is_empty();
    let cards: Option<deck_versions::Cards<'_, '_>> = if known { Some(&find) } else { None };
    if let (true, Some(source)) = (known, &source) {
        record(root, &of_entry(&source.entry), cards);
    }
    let print = source.map(|s| neue_core::ai::evidence::ledger::fingerprint(&s.entry.deck, cards));
    let saved = Saved { at: now(), parent_deck: Some(from), parent_print: print.as_deref(), ..of_entry(&copy.entry) };
    let versioned = record(root, &saved, cards) || copy.entry.deck.main.is_empty() || !versions(root, to).is_empty();
    let versioned = if versioned { Ok(()) } else { Err("its first version could not be written".to_string()) };
    versioned
        .and(shelf::carry(root, from, to))
        .and(crate::shootout::carry(root, from, to))
        .and(crate::tools::carry_files(root, from, to))
}

/// The cards chosen for a deck's cover (`prefs.covers`).
pub fn covers<'a>(app: &'a App, id: &str) -> &'a [i32] {
    app.settings().covers.0.iter().find(|(deck, _)| deck == id).map_or(&[], |(_, cards)| cards.as_slice())
}

/// A deck's covers set, or let go of; one already there keeps its place, as Kotlin's map does.
pub fn set_covers(app: &mut App, id: &str, cards: Option<Vec<i32>>) {
    app.update_settings(|s| {
        let all = &mut s.covers.0;
        match (cards, all.iter().position(|(deck, _)| deck == id)) {
            (Some(cards), Some(at)) => all[at].1 = cards,
            (Some(cards), None) => all.push((id.to_string(), cards)),
            (None, Some(at)) => {
                all.remove(at);
            }
            (None, None) => {}
        }
    });
}

/// What is said after `why` something of the settings' kind was not saved: only what the disk refused is tried again.
pub(crate) fn again(why: &neue_store::prefs::SaveError) -> &'static str {
    if matches!(why, neue_store::prefs::SaveError::Sqlite(_)) { " It will be tried again." } else { "" }
}

/// The deck called `id` deleted, and everything kept for it; the builder opens the next one when it was on it
/// (`NeueApp.kt`'s `Delete the deck`).
///
/// # Errors
///
/// The library cannot be written, said in words.
pub fn delete(app: &mut App, id: &str) -> Result<(), String> {
    let library = app.library.as_deref().ok_or("there is no library")?;
    decks::delete(library, id).map_err(|why| why.to_string())?;
    gone(app, id);
    Ok(())
}

/// `deckGone`: the deck called `id` is out of the library, whichever way it left: deleted there, by Ai at the person's word, out
/// of its web or with it (B426). Everything kept for it goes too, and the builder never stays on it, where the next save would
/// bring it back.
pub(crate) fn gone(app: &mut App, id: &str) {
    // A copy deleted before it was heard of is not said to be made.
    app.every.copies.retain(|copying| copying.copy.entry.id != id);
    forget(app, id);
    let settings = app.settings();
    if settings.default_deck_id.as_deref() == Some(id) || settings.covers.0.iter().any(|(deck, _)| deck == id) {
        app.update_settings(|s| {
            s.default_deck_id = s.default_deck_id.take().filter(|d| d != id);
            s.covers.0.retain(|(deck, _)| deck != id);
        });
    }
    // The builder is never left empty while the library has a deck to open.
    if app.builder.deck_id.as_deref() == Some(id) {
        let left = app.library.as_deref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
        let left: Vec<DeckEntry> = left.into_iter().map(|d| d.entry).collect();
        let next = starting_deck(&left, app.settings().default_deck_id.as_deref()).map(String::from);
        if !next.is_some_and(|next| load(app, &next)) {
            app.builder.new_deck();
        }
    }
    app.builder.gone_behind(id);
}

/// Everything kept for a deck deleted with it: its Shootout's hands, the Mapper's boards, the goldfish's, its versions, and all
/// that Ai learned of it, from the one list ([`crate::tools::forget_deck`]), its guide with it, and that guide on the person's
/// site.
fn forget(app: &mut App, id: &str) {
    crate::ai::hands::loses_deck(app, id);
    crate::study::deck_gone(app, id);
    crate::ai::playbook_series::deck_gone(app, id);
    crate::tray::deck_gone(app, id);
    crate::goals::deck_gone(app, id);
    crate::ai::nights::deck_gone(app, id);
    crate::ai::swarm::deck_gone(app, id, app.folder.clone());
    crate::shootout::forget(app, id);
    crate::seminars::forget_deck(app, id);
    crate::mapper::forget(app, id);
    crate::effects::forget(app, id);
    shelf::forget(app, id);
    crate::site::forget_deck(app, id);
    let Some(root) = &app.folder else { return };
    crate::tools::forget_deck(root, id);
    // What sync put aside of any of it goes too: a deck's files are named by its id, or lie in a folder that is.
    let safe = neue_core::ai::memory::ai_memory::safe_id(id);
    let its = |part: &str| {
        part == id || part.strip_prefix(&safe).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', ' ']))
    };
    let mut files = root.files_and_halves(crate::sync::ASIDE).unwrap_or_default();
    files.retain(|file| halves::own(file).split('/').skip(2).any(its));
    for file in files.into_iter().chain(root.files_and_halves(&deck_versions::dir(id)).unwrap_or_default()) {
        // One that cannot be removed is a version of a deck nobody can open; the rest still go.
        let _ = root.remove_file(&file);
    }
}

/// A number as `Long.toString(36)` writes one that is not negative.
pub(crate) fn base36(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            return out.iter().rev().collect();
        }
    }
}

/// A deck as its last save left it.
pub(crate) fn of_entry(entry: &DeckEntry) -> Saved<'_> {
    Saved {
        deck_id: &entry.id,
        deck: &entry.deck,
        name: &entry.name,
        at: entry.updated_at,
        parent_deck: None,
        parent_print: None,
    }
}

/// The versions kept of the deck called `id`, the oldest first (`DeckVersionStore.of`). A file that does not read is passed
/// by.
pub fn versions(root: &DataRoot, id: &str) -> Vec<DeckVersion> {
    versions_unless(&AtomicBool::new(false), root, id).unwrap_or_default()
}

/// The same, given up between two files once `hurries`: none then.
pub(crate) fn versions_unless(hurries: &AtomicBool, root: &DataRoot, id: &str) -> Option<Vec<DeckVersion>> {
    let read = |file: &String| {
        if hurries.load(Ordering::SeqCst) {
            return None;
        }
        let text = String::from_utf8(root.read(file).ok()?).ok()?;
        deck_versions::decode(&text)
    };
    let mut all: Vec<DeckVersion> = root
        .files(&deck_versions::dir(id))
        .unwrap_or_default()
        .iter()
        .filter(|f| f.strip_suffix(".json").is_some())
        .filter_map(read)
        .collect();
    all.sort_by_key(|v| v.at);
    // What was read of them before is not all of them.
    (!hurries.load(Ordering::SeqCst)).then_some(all)
}

/// The deck `id` as it came, kept as its first version, so that what is changed of it later is known.
pub(crate) fn begins(app: &App, id: &str) {
    let (Some(library), Some(root)) = (&app.library, &app.folder) else { return };
    let Some(stored) = decks::by_id(library, id).ok().flatten().filter(|_| !app.builder.cards.cards().is_empty())
    else {
        return;
    };
    record(root, &of_entry(&stored.entry), Some(&|id: CardId| app.builder.cards.by_id(id)));
}

/// How many cards the deck `id`, whose list is `now`, differs by from the first list kept of it, or of the deck it was copied from.
pub(crate) fn changed_since_it_came(app: &App, id: &str, now: &Deck) -> i32 {
    let Some(root) = &app.folder else { return 0 };
    let came = deck_versions::lineage(id, |id| versions(root, id));
    let mut from = came.iter().rev().map(|(deck, _)| deck.as_str()).chain([id]);
    let Some(first) = from.find_map(|id| versions(root, id).into_iter().next()) else { return 0 };
    let changes = deck_versions::changes(&first.deck(), now, Some(&|id: CardId| app.builder.cards.by_id(id)));
    let copies = |sign: i32| changes.iter().map(|c| (c.delta * sign).max(0)).sum::<i32>();
    copies(1).max(copies(-1))
}

/// Whether the app closes on a drive that is slow, where no version of a deck is waited for.
pub fn hurries(app: &App, yes: bool) {
    app.every.hurries.store(yes, Ordering::SeqCst);
}

/// Whether the version `saved` would make is held already, by its own file alone: most saves change no card, and a deck of a year has
/// many versions to read.
pub(crate) fn holds(root: &DataRoot, saved: &Saved<'_>, cards: Option<deck_versions::Cards<'_, '_>>) -> bool {
    let print = neue_core::ai::evidence::ledger::fingerprint(saved.deck, cards);
    let text = root.read(&deck_versions::path(saved.deck_id, &print)).ok();
    let held = text.and_then(|text| deck_versions::decode(&String::from_utf8(text).ok()?));
    held.is_some_and(|held| held.print == print)
}

/// A save's version kept, when its cards changed by card (`DeckVersionStore.record`). Whether one was. A deck with no Main
/// Deck has none.
pub fn record(root: &DataRoot, saved: &Saved<'_>, cards: Option<deck_versions::Cards<'_, '_>>) -> bool {
    record_unless(&AtomicBool::new(false), root, saved, cards)
}

/// The same, given up once `hurries`.
fn record_unless(
    hurries: &AtomicBool,
    root: &DataRoot,
    saved: &Saved<'_>,
    cards: Option<deck_versions::Cards<'_, '_>>,
) -> bool {
    let Some((path, text)) = versioned(hurries, root, saved, cards) else { return false };
    root.create_dir(&deck_versions::dir(saved.deck_id)).and_then(|()| root.write(&path, text.as_bytes())).is_ok()
}

/// The version a save makes, where it goes and what it says; none where its cards are held already, or once `hurries`.
fn versioned(
    hurries: &AtomicBool,
    root: &DataRoot,
    saved: &Saved<'_>,
    cards: Option<deck_versions::Cards<'_, '_>>,
) -> Option<(String, String)> {
    if saved.deck.main.is_empty() || holds(root, saved, cards) {
        return None;
    }
    let made = deck_versions::next(&versions_unless(hurries, root, saved.deck_id)?, saved, cards)?;
    let path = deck_versions::path(&made.deck_id, &made.print);
    // The one it would be written over, if there is one: held now, it is there, and its label, its date and what it came from are not made
    // again (B1420). One that a power cut left short says nothing, and is.
    let free = match root.read(&path) {
        Ok(bytes) => String::from_utf8(bytes).ok().and_then(|text| deck_versions::decode(&text)).is_none(),
        Err(_) => root.is_none(&path),
    };
    free.then(|| deck_versions::encode(&made).ok())?.map(|text| (path, text))
}

/// Every deck given a version for the cards it holds now (`sweepVersions`), the deck as the person left it: the decks still to be
/// looked at, and those on their way.
///
/// It goes the library's own ordered way, a deck at a time and each asked for only while nothing else is: what the person saves,
/// renames or deletes meanwhile is done before the next, which is read as it then stands. A deck that is gone has none made, and
/// an app closed half way goes on the next time it is opened, since a deck that has its version is passed by. One that does not
/// read, or breaks it down, goes without one, and those after it are looked at all the same.
pub(crate) struct Sweep {
    /// None until the library was asked which there are.
    left: Option<Vec<String>>,
    asked: Option<Asked<Turned>>,
    /// How many went without one, until that is said.
    without: usize,
}

/// What a turn of it came to: the decks still left, and how many went without a version.
#[derive(Default)]
struct Turned {
    left: Vec<String>,
    without: usize,
}

impl Held for Sweep {
    fn make(_: &App) -> Self {
        Sweep { left: None, asked: None, without: 0 }
    }
}

/// How long the library is kept for decks that have their version, before it is let go of for whoever else asks. One that has a
/// version made is the last of its turn.
const A_TURN: Duration = Duration::from_millis(8);

/// The next of them asked for, once there are cards. Whether any is still to be looked at.
pub fn sweep_versions(app: &mut App) -> bool {
    app.with(|sweep: &mut Sweep, app| {
        match sweep.asked.as_ref().map(Asked::now) {
            Some(Answer::Waits) => return true,
            Some(Answer::Came(turned)) => {
                sweep.left = Some(turned.left);
                sweep.without += turned.without;
            }
            // One that broke it down would again: the next opening's.
            Some(Answer::Never) => sweep.left = Some(Vec::new()),
            None => {}
        }
        sweep.asked = None;
        let cards = Arc::clone(&app.builder.cards);
        let (Some(root), Some(library)) = (app.folder.clone(), &mut app.library) else { return false };
        if cards.cards().is_empty() || sweep.left.as_ref().is_some_and(Vec::is_empty) {
            return false;
        }
        if library.idle() {
            let (left, open) = (sweep.left.take(), app.builder.deck_id.clone());
            let hurries = Arc::clone(&app.every.hurries);
            // Last: whatever the person asks for before it is begun goes ahead of it.
            sweep.asked =
                Some(library.ask_last(move |library| swept(library, &root, &cards, &hurries, left, open.as_deref())));
        }
        true
    })
}

/// How many decks went without a version since that was last asked, once none is left to be looked at: for the log.
pub fn without_versions(app: &mut App) -> Option<usize> {
    app.with(|sweep: &mut Sweep, _| {
        let over = sweep.asked.is_none() && sweep.left.as_ref().is_some_and(Vec::is_empty);
        Some(if over { std::mem::take(&mut sweep.without) } else { 0 }).filter(|n| *n > 0)
    })
}

/// One turn of it: the decks looked at until one had a version made, and those still left. The deck that is `open` goes first,
/// before a save can put other cards in the place of those the person left. Once `hurries` the deck it is at is left for later.
fn swept(
    library: &Database,
    root: &DataRoot,
    cards: &CardIndex,
    hurries: &AtomicBool,
    left: Option<Vec<String>>,
    open: Option<&str>,
) -> Turned {
    let began = Instant::now();
    // The last is the next.
    let left = left.unwrap_or_else(|| decks::ids(library).unwrap_or_default());
    let mut turned = Turned { left, without: 0 };
    if let Some(at) = turned.left.iter().position(|id| Some(id.as_str()) == open) {
        let open = turned.left.remove(at);
        turned.left.push(open);
    }
    while let Some(id) = turned.left.pop() {
        let made = catch_unwind(AssertUnwindSafe(|| {
            decks::by_id(library, &id).map(|stored| {
                let entry = stored?.entry;
                versioned(hurries, root, &of_entry(&entry), Some(&|id| cards.by_id(id)))
            })
        }));
        let made = match made {
            Ok(Ok(made)) => made,
            // A library that does not answer went with its drive, or another program has it: the next opening's.
            Ok(Err(why)) if !decks::is_its_own_fault(&why) => return Turned { left: Vec::new(), ..turned },
            Ok(Err(_)) | Err(_) => {
                turned.without += 1;
                continue;
            }
        };
        if hurries.load(Ordering::SeqCst) {
            turned.left.push(id);
            break;
        }
        if let Some((path, text)) = made {
            // Not waited for on the disk: the deck stands in the library, and a file that a power cut left short reads as none
            // and is made again.
            let _ = root.write_again(&path, text.as_bytes());
            break;
        }
        if began.elapsed() >= A_TURN {
            break;
        }
    }
    turned
}

/// The names of the decks there are, by id.
pub fn names(app: &App) -> HashMap<String, String> {
    let all = app.library.as_deref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
    all.into_iter().map(|d| (d.entry.id, d.entry.name)).collect()
}

/// `UUID.randomUUID()`'s shape, from the system's own randomness (`RandomState`'s keys) and the clock.
pub fn new_id() -> String {
    let mut bits = [0u8; 16];
    for (i, half) in bits.chunks_mut(8).enumerate() {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_i64(now());
        hasher.write_usize(i);
        half.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    bits[6] = (bits[6] & 0x0f) | 0x40;
    bits[8] = (bits[8] & 0x3f) | 0x80;
    let hex: String = bits.iter().fold(String::new(), |mut out, b| {
        out.push(char::from_digit(u32::from(b >> 4), 16).unwrap_or('0'));
        out.push(char::from_digit(u32::from(b & 0x0f), 16).unwrap_or('0'));
        out
    });
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

/// Now, in epoch milliseconds.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// Java's `"%.<places>f"`: the number as it is written, cut after so many places, a half and more going up. Rust's own
/// `{:.1}` rounds the number it is in binary, a half to the even one.
pub fn fixed(x: f64, places: usize) -> String {
    let written = x.abs().to_string();
    let (whole, part) = written.split_once('.').unwrap_or((&written, ""));
    let kept = part.bytes().chain(std::iter::repeat(b'0')).take(places);
    let mut digits: Vec<u8> = whole.bytes().chain(kept).collect();
    if part.as_bytes().get(places).is_some_and(|next| *next >= b'5') {
        let nines = digits.iter().rev().take_while(|d| **d == b'9').count();
        let at = digits.len() - nines;
        digits[at..].fill(b'0');
        match at.checked_sub(1) {
            Some(last) => digits[last] += 1,
            None => digits.insert(0, b'1'),
        }
    }
    let point = digits.len() - places;
    let mut said = String::from(if x.is_sign_negative() { "-" } else { "" });
    said.extend(digits[..point].iter().map(|d| char::from(*d)));
    if places > 0 {
        said.push('.');
        said.extend(digits[point..].iter().map(|d| char::from(*d)));
    }
    said
}

/// The calendar day `days` after 1 January 1970, in the proleptic Gregorian calendar.
pub fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// A moment's day as the app says one, `8 Dec 2026` (`d MMM yyyy`), by the device's own clock.
pub fn written_day(app: &App, at: i64) -> String {
    let (year, month, day) = civil(at.saturating_add((app.zone)(at)).div_euclid(86_400_000));
    format!("{day} {} {year}", short_month(month))
}

/// A month's name as `MMM` writes it in English, January the first.
pub fn short_month(month: i64) -> &'static str {
    const NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    usize::try_from(month - 1).ok().and_then(|m| NAMES.get(m)).copied().unwrap_or_default()
}

/// A moment's day, `yyyy-MM-dd`, in UTC (`IsoDate.of`).
pub fn day(ms: i64) -> String {
    let (year, month, day) = civil(ms.div_euclid(86_400_000));
    format!("{year:04}-{month:02}-{day:02}")
}

/// The day a moment is where the person is (`AppDependencies.day`, B142); `zone` as [`ago`] has it.
pub fn day_of(at: i64, zone: fn(i64) -> i64) -> String {
    day(at.saturating_add(zone(at)))
}

/// How long ago (`ago`): `just now`, `5m ago`, `3h ago`, `2d ago`, then the day where the
/// device is; `zone` says how far that is ahead of UTC at a moment.
pub fn ago(at: i64, now: i64, zone: fn(i64) -> i64) -> String {
    match (now - at) / 1000 {
        s if s < 60 => "just now".to_string(),
        s if s < 3600 => format!("{}m ago", s / 60),
        s if s < 86_400 => format!("{}h ago", s / 3600),
        s if s < 86_400 * 14 => format!("{}d ago", s / 86_400),
        _ => day(at.saturating_add(zone(at))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every answer here is `String.format`'s, on Java 21.
    #[test]
    fn a_number_is_cut_to_its_places_as_java_cuts_it() {
        for (x, said) in [
            (6.25, ["6", "6.3", "6.25", "6.250"]),
            (0.05, ["0", "0.1", "0.05", "0.050"]),
            (0.25, ["0", "0.3", "0.25", "0.250"]),
            (1.005, ["1", "1.0", "1.01", "1.005"]),
            (2.675, ["3", "2.7", "2.68", "2.675"]),
            (12.35, ["12", "12.4", "12.35", "12.350"]),
            (0.95, ["1", "1.0", "0.95", "0.950"]),
            (0.125, ["0", "0.1", "0.13", "0.125"]),
            (99.95, ["100", "100.0", "99.95", "99.950"]),
            (3.0, ["3", "3.0", "3.00", "3.000"]),
            (1e16, ["10000000000000000", "10000000000000000.0", "10000000000000000.00", "10000000000000000.000"]),
            (0.349_999_999, ["0", "0.3", "0.35", "0.350"]),
        ] {
            assert_eq!([0, 1, 2, 3].map(|places| fixed(x, places)), said, "{x}");
        }
        assert_eq!([-0.04, -0.05].map(|x| fixed(x, 1)), ["-0.0", "-0.1"]);
    }

    #[test]
    fn a_day_count_is_its_calendar_day() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_802), (2026, 12, 15));
        assert_eq!(civil(-1), (1969, 12, 31));
        assert_eq!((day(0), day(-1)), ("1970-01-01".to_string(), "1969-12-31".to_string()));
        assert_eq!((day_of(0, |_| -1), day_of(-1, |_| 1)), (day(-1), day(0)));
    }

    #[test]
    fn a_new_id_has_a_random_uuid_s_shape() {
        let id = new_id();
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert!(parts[2].starts_with('4'), "{id}");
        assert!(id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()), "{id}");
        assert_ne!(new_id(), id);
    }

    #[test]
    fn how_long_ago_turns_at_the_minute_the_hour_the_day_and_the_fortnight() {
        let now = 1_800_000_000_000;
        let said = |seconds: i64| ago(now - seconds * 1000, now, |_| 0);
        assert_eq!([said(-5), said(0), said(59)], ["just now"; 3]);
        assert_eq!([said(60), said(3599), said(3600)], ["1m ago", "59m ago", "1h ago"]);
        assert_eq!([said(86_399), said(86_400), said(86_400 * 14 - 1)], ["23h ago", "1d ago", "13d ago"]);
        assert_eq!(said(86_400 * 14), "2027-01-01");
        // The day is the device's at that moment: past midnight ahead of UTC, the day before behind it.
        let late = 1_797_975_000_000; // 21:30 on the 22nd.
        assert_eq!(ago(late, now * 2, |_| 3 * 3_600_000), "2026-12-23");
        assert_eq!(ago(late, now * 2, |_| -22 * 3_600_000), "2026-12-21");
        assert_eq!(ago(late, late + 1000, |_| 3 * 3_600_000), "just now");
    }
}
