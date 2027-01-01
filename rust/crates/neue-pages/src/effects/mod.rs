//! The library of written effects as a search reads it (`effects/Effects.kt`'s `readAll`, `readOne` and `trust`,
//! `goldfishKit`): `<data>/effects/`, each card's compiled script, what a person accepted of its warnings, and the marks of the
//! cards played by hand. It is read whole, on a thread, and what has changed since it was compiled is compiled there
//! ([`compile`]); elsewhere such a card is read as one that does not compile, so nothing plays by an effect it no longer has.
//! A file that is there and does not read is said, and never written over.

pub(crate) mod asks;
pub(crate) mod card;
pub mod compile;
pub(crate) mod coverage;
pub mod goldfish;
pub(crate) mod told;
mod writing;

use crate::ai::AiState;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use neue_core::ai::evidence::ledger;
use neue_core::ai::providers::prices::{self, Price};
use neue_core::backup::paths::{compiled_of, review_of, source_of};
use neue_core::deck::deck_dependents::Combo;
use neue_core::duel::ai::combos::{self, ComboBook};
use neue_core::duel::effects::fx_asks::{self, FxAsked, FxOffer, Offered, PerCard};
use neue_core::duel::effects::fx_check;
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_library::{self, ASKED, FOLDER, FxEntry, FxReview, FxStatus, PLAYED};
use neue_core::duel::effects::fx_trust::{FxPlayed, FxTrust};
use neue_core::duel::effects::fx_words;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::mapper::compare::deck_coverage::DeckCoverage;
use neue_core::kotlin;
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use crate::library::{base36, now};
use crate::pages::duel::store::{Kept, Store};
use crate::pages::rows::Rows;
use crate::shell::{App, Held};
use crate::work::{Came, Work};
use crate::world::{LineKind, Worlds, on_worlds};
use goldfish::GoldfishRuns;

const NOT_COMPILED: &str = "Its source has changed since it was compiled.";

/// What needs the person first: broken, then failing, then warned.
pub(crate) fn order(status: FxStatus) -> u8 {
    match status {
        FxStatus::Broken => 0,
        FxStatus::Failing => 1,
        FxStatus::Warned => 2,
        _ => 3,
    }
}

fn text(root: &DataRoot, name: &str) -> Option<String> {
    String::from_utf8(root.read(&format!("{FOLDER}/{name}")).ok()?).ok()
}

/// The cards the files of the folder are for, in order, and those past the most it holds.
fn listed(names: &[String]) -> (Vec<i32>, Vec<i32>) {
    let mut cards = Vec::new();
    for name in names {
        let card = source_of(name).or_else(|| compiled_of(name)).or_else(|| review_of(name));
        cards.extend(card.filter(|card| !cards.contains(card)));
    }
    fx_library::capped(&cards)
}

/// The cards the files of the folder are for, as many as a library holds.
pub fn kept(names: &[String]) -> Vec<i32> {
    listed(names).0
}

/// `readOne`: a card as the library holds it, checked against the pool.
pub fn entry(
    root: &DataRoot,
    names: &[String],
    card: i32,
    pool: &CardIndex,
    canonical: &dyn Fn(i32) -> i32,
) -> FxEntry {
    let there = |name: String| if names.contains(&name) { text(root, &name) } else { None };
    let mut entry = FxEntry::new(card);
    entry.source_hash = there(fx_library::js(card)).map(|source| FxCodec::short(&source));
    let compiled = fx_library::json(card);
    entry.compiled = names.contains(&compiled).then(|| match text(root, &compiled) {
        Some(text) => FxCodec::read(&text),
        None => FxRead::Bad("Unreadable".to_string()),
    });
    if fx_library::needs_compile(entry.source_hash.as_deref(), entry.compiled.as_ref()) {
        entry.compile_error = Some(NOT_COMPILED.to_string());
    }
    entry.review = there(fx_library::review(card)).and_then(|text| FxReview::decode(Some(&text)));
    let find = |code: i32| pool.by_id(CardId(code));
    entry.report = entry.script().map(|script| {
        let name = |code: i32| find(code).map(|c| c.name.clone());
        fx_check::full(script, find(card), canonical, Some(card), Some(FxCodec::encode(script).len()), &name)
    });
    entry
}

/// The library as it was read: its cards in order, the marks of those played by hand, and those past the most it holds.
#[derive(Debug, Clone, Default)]
pub struct Shelf {
    entries: Vec<(i32, FxEntry)>,
    played: FxPlayed,
    /// What the person asked to have written, and what it took (`asked.json`).
    pub asked: FxAsked,
    /// Files that are there and do not read, by name: they stand as they are.
    pub unread: Vec<String>,
    /// Cards past `FxPaths.MOST_SCRIPTS`: kept on disk, never read.
    pub over: Vec<i32>,
    /// Why the folder could not be looked into, where it is there and could not.
    pub closed: Option<String>,
}

impl Shelf {
    /// Every card of the library in `root` as it is there, checked against `pool`.
    pub fn read(root: Option<&DataRoot>, pool: &CardIndex) -> Self {
        Shelf::of(root, pool, None)
    }

    /// `readAll`: the same, with whatever has changed since it was compiled compiled first. Not on the window's thread.
    pub fn compiled(root: Option<&DataRoot>, pool: &Arc<CardIndex>) -> Self {
        Shelf::of(root, pool, Some(pool))
    }

    fn of(root: Option<&DataRoot>, pool: &CardIndex, compiles: Option<&Arc<CardIndex>>) -> Self {
        let Some(root) = root else { return Shelf::default() };
        let canonical = |code: i32| pool.by_id(CardId(code)).map_or(code, |c| c.id.0);
        let (names, closed) = match root.list(FOLDER) {
            Ok(names) => (names, None),
            // Nothing written yet has no folder.
            Err(_) if root.is_none(FOLDER) => (Vec::new(), None),
            Err(why) => (Vec::new(), Some(why.to_string())),
        };
        let (kept, over) = listed(&names);
        let one = |card: i32| match compiles {
            Some(pool) => compile::read_one(root, card, pool, false),
            None => entry(root, &names, card, pool, &canonical),
        };
        let entries: Vec<(i32, FxEntry)> = kept.iter().map(|c| (*c, one(*c))).collect();
        let there = |name: &str| names.iter().any(|n| n == name);
        let (asked, played) = (text(root, ASKED), text(root, PLAYED));
        let lost = |name: &str, reads: bool| (there(name) && !reads).then(|| name.to_string());
        let reads =
            |text: Option<&String>| text.is_some_and(|t| kotlinx::decode::<FxAsked>(t, &fx_library::JSON).is_ok());
        let mut unread: Vec<String> = lost(ASKED, reads(asked.as_ref())).into_iter().collect();
        let reads =
            |text: Option<&String>| text.is_some_and(|t| kotlinx::decode::<FxPlayed>(t, &fx_library::JSON).is_ok());
        unread.extend(lost(PLAYED, reads(played.as_ref())));
        unread.extend(entries.iter().filter_map(|(c, e)| lost(&fx_library::review(*c), e.review.is_some())));
        let (asked, played) = (FxAsked::decode(asked.as_deref()), FxPlayed::decode(played.as_deref()));
        Shelf { entries, played, asked, unread, over, closed }
    }

    /// `entry(code)`: what it holds of a card, by any of its printings.
    pub fn entry(&self, pool: &CardIndex, code: i32) -> Option<&FxEntry> {
        let card = pool.by_id(CardId(code)).map_or(code, |c| c.id.0);
        self.entries.iter().find(|(c, _)| *c == card).map(|(_, e)| e)
    }

    /// `status(code)`.
    pub fn status(&self, pool: &CardIndex, code: i32) -> FxStatus {
        let without = || fx_library::status_without(pool.by_id(CardId(code)));
        self.entry(pool, code).map_or_else(without, FxEntry::status)
    }

    /// `words(code)`: its script in words, a line an effect.
    pub fn words(&self, pool: &CardIndex, code: i32) -> Vec<fx_words::Line> {
        let name = |c: i32| pool.by_id(CardId(c)).map(|c| c.name.clone());
        self.entry(pool, code).and_then(FxEntry::script).map(|s| fx_words::of(s, &name)).unwrap_or_default()
    }

    /// The entries, by the card each is kept under.
    pub fn entries(&self) -> &[(i32, FxEntry)] {
        &self.entries
    }
}

/// What a kit is made from, on whichever thread it is to be read (`goldfishKit()`): the library and the pool, both shared.
#[derive(Clone)]
pub struct Recipe {
    shelf: Arc<Shelf>,
    pool: Arc<CardIndex>,
}

impl Recipe {
    /// Of a library and a pool.
    pub fn of(shelf: Arc<Shelf>, pool: Arc<CardIndex>) -> Self {
        Recipe { shelf, pool }
    }

    /// The kit. A card of the pool is read when it is first asked for.
    pub fn kit(&self) -> GoldfishKit {
        GoldfishKit::shared(self.trust(), &self.pool)
    }

    /// What of the library is played by itself (`FxTrust`).
    pub fn trust(&self) -> FxTrust {
        let index = self.pool.clone();
        let canonical = move |code: i32| index.by_id(CardId(code)).map_or(code, |c| c.id.0);
        FxTrust::new(self.shelf.entries.clone(), self.shelf.played.clone(), Rc::new(canonical))
    }
}

/// `goldfishKit()` for one search, the library read here.
pub fn kit(root: Option<&DataRoot>, pool: &Arc<CardIndex>) -> GoldfishKit {
    Recipe::of(Arc::new(Shelf::read(root, pool)), pool.clone()).kit()
}

/// [`Recipe::trust`] of the library read here.
pub fn trust(root: Option<&DataRoot>, pool: &Arc<CardIndex>) -> FxTrust {
    Recipe::of(Arc::new(Shelf::read(root, pool)), pool.clone()).trust()
}

/// The Effects app's tabs (`EffectsTab`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// The library, and what of the open deck to write.
    #[default]
    Library,
    /// The goldfish on the open deck.
    Goldfish,
}

/// What the Effects app is set to: its tab, and what of the open deck is to be written.
#[derive(Debug, Default)]
pub struct Pane {
    /// The tab.
    pub tab: Tab,
    /// Which choice of cards, by its place.
    pub(crate) chosen: usize,
    /// The cards left out of it.
    pub(crate) left: Vec<i32>,
    /// The open deck's combos.
    pub(crate) combos: Vec<Combo>,
    /// Its combos' file is there and does not read.
    pub(crate) combos_unread: bool,
    /// Whether a deck's were read, and the deck they are of.
    of: (bool, Option<String>),
    /// The warnings being accepted, by their card and their key, with why as it is typed.
    pub(crate) whys: Vec<((i32, String), String)>,
}

/// The library of effects as the pages have it (`Effects`), read on a thread of its own when a page first asks for it, and
/// again when the pool is another.
#[derive(Default)]
pub struct Effects {
    shelf: Arc<Shelf>,
    /// The library has been read.
    pub loaded: bool,
    /// Moves on with every reading.
    pub revision: u32,
    /// What the Effects app is set to.
    pub pane: Pane,
    /// The coverage unfolded on the page (`CoverageStrip`'s `shown`), folded again as the deck or the library changes.
    pub(crate) unfolded: Option<DeckCoverage>,
    /// Why the library could not be read.
    pub problem: Option<String>,
    reading: Option<Work<Shelf>>,
    /// The pool it was checked against, by where its cards are.
    against: usize,
    kit: RefCell<Option<(u32, usize, Rc<GoldfishKit>)>>,
    compiling: writing::Compiling,
    authoring: Option<writing::Authoring>,
    gate: Rc<RefCell<writing::Gate>>,
    today: RefCell<Option<(TodayOf, Rc<Today>)>>,
    /// Moves on as the whole library is another, and what a card's row was changed to since, by how often.
    readings: u32,
    touched: HashMap<i32, u32>,
    sorted: RefCell<Option<Sorted>>,
    /// How tall the rows of its long lists are.
    pub(crate) rows: Rows,
}

/// A card of the library as its list has it: its status, its name, and where it is among the entries.
pub(crate) type Row = (FxStatus, String, usize);

/// The list, and the library and the pool it was sorted for.
type Sorted = ((u32, usize), Rc<Vec<Row>>);

/// What [`Today`] was counted of: the library, the pool, and the open deck.
type TodayOf = (u32, usize, Deck, Option<String>, String);

/// The open deck as the goldfish deals it, and what of it the library plays.
pub(crate) struct Today {
    pub deck: GoldfishDeck,
    pub library: String,
    pub coverage: DeckCoverage,
}

fn place(pool: &CardIndex) -> usize {
    pool.cards().as_ptr().addr()
}

impl Held for Effects {
    fn make(app: &App) -> Self {
        let mut made = Effects::default();
        made.load(app);
        made
    }
}

impl Effects {
    /// `load()`: the library read again. What was read before stands until it is.
    pub fn load(&mut self, app: &App) {
        let (root, pool) = (app.folder.clone(), app.builder.cards.clone());
        self.against = place(&pool);
        self.gate_pool(&pool);
        let begun = Work::begin("the library of effects", app.waker.clone(), move |_, tell| {
            tell.say(Shelf::compiled(root.as_ref(), &pool));
        });
        match begun {
            Ok(work) => self.reading = Some(work),
            Err(why) => self.problem = Some(why),
        }
    }

    /// The library made this, for a scene and a test.
    pub fn give(&mut self, read: Shelf) {
        self.reading = None;
        self.stand(read);
    }

    /// Its cards.
    pub fn shelf(&self) -> &Arc<Shelf> {
        &self.shelf
    }

    /// What a thread makes its kit from.
    pub fn recipe(&self, app: &App) -> Recipe {
        Recipe::of(self.shelf.clone(), app.builder.cards.clone())
    }

    /// `goldfishKit()`: the window's own, made once for a library and a pool.
    pub fn kit(&self, app: &App) -> Rc<GoldfishKit> {
        let of = (self.revision, place(&app.builder.cards));
        if let Some((revision, pool, kit)) = &*self.kit.borrow()
            && (*revision, *pool) == of
        {
            return kit.clone();
        }
        let kit = Rc::new(self.recipe(app).kit());
        *self.kit.borrow_mut() = Some((of.0, of.1, kit.clone()));
        kit
    }

    /// The open deck and what of it plays, counted once for a library, a pool and a deck.
    pub(crate) fn today(&self, app: &App) -> Rc<Today> {
        let b = &app.builder;
        let of = (self.revision, place(&b.cards), b.deck.clone(), b.deck_id.clone(), b.name.clone());
        if let Some((was, today)) = &*self.today.borrow()
            && *was == of
        {
            return today.clone();
        }
        let (deck, kit) = (goldfish_deck(app), self.kit(app));
        let library = kit.trust.library(&[&deck.main[..], &deck.extra].concat());
        let today = Rc::new(Today { coverage: DeckCoverage::of(&deck, &kit), deck, library });
        *self.today.borrow_mut() = Some((of, today.clone()));
        today
    }

    /// The library's cards as its list has them, what needs the person first.
    pub(crate) fn sorted(&self, app: &App) -> Rc<Vec<Row>> {
        let of = (self.revision, place(&app.builder.cards));
        if let Some((was, rows)) = &*self.sorted.borrow()
            && *was == of
        {
            return rows.clone();
        }
        let called =
            |card: i32| app.builder.cards.by_id(CardId(card)).map_or_else(|| card.to_string(), |c| c.name.clone());
        let entries = self.shelf.entries().iter().enumerate();
        let mut rows: Vec<Row> = entries.map(|(i, (card, entry))| (entry.status(), called(*card), i)).collect();
        rows.sort_by(|a, b| order(a.0).cmp(&order(b.0)).then_with(|| kotlin::compare(&a.1, &b.1)));
        let rows = Rc::new(rows);
        *self.sorted.borrow_mut() = Some((of, rows.clone()));
        rows
    }

    /// Which of a card's readings its row is of: another once the library is read again or its review is changed.
    pub(crate) fn told(&self, app: &App, card: i32) -> (u32, usize, i32, u32) {
        (self.readings, place(&app.builder.cards), card, self.touched.get(&card).copied().unwrap_or(0))
    }

    /// `status(code)`.
    pub fn status(&self, app: &App, code: i32) -> FxStatus {
        self.shelf.status(&app.builder.cards, code)
    }

    /// `accept(card, key, why)`: the person takes a warning as it is, and says why. Whether it stands.
    pub fn accept(&mut self, app: &mut App, card: i32, key: &str, why: &str) -> bool {
        let old = self.shelf.entry(&app.builder.cards, card).and_then(|e| e.review.clone());
        let old = old.unwrap_or_else(|| FxReview::new(canonical(app, card)));
        old.accept(key, why, fx_library::PERSON, now()).is_some_and(|next| self.save_review(app, next))
    }

    /// `withdraw(card, key)`: the person takes an acceptance back.
    pub fn withdraw(&mut self, app: &mut App, card: i32, key: &str) -> bool {
        let next = self.shelf.entry(&app.builder.cards, card).and_then(|e| Some(e.review.as_ref()?.withdraw(key)));
        next.is_some_and(|next| self.save_review(app, next))
    }

    /// A card's review written, then taken as it now is. One that is there and does not read is not written over.
    fn save_review(&mut self, app: &mut App, review: FxReview) -> bool {
        let (card, name) = (review.card, fx_library::review(review.card));
        if self.shelf.unread.contains(&name) {
            app.failed(format!("{name} could not be read, so it is left as it is and nothing was changed."));
            return false;
        }
        if let Some(root) = &app.folder {
            let kept = root
                .create_dir(FOLDER)
                .and_then(|()| root.write(&format!("{FOLDER}/{name}"), review.encode().as_bytes()));
            if let Err(why) = kept {
                app.failed(format!("The effect was not saved: {why}"));
                return false;
            }
        }
        let library = Arc::make_mut(&mut self.shelf);
        match library.entries.iter_mut().find(|(c, _)| *c == card) {
            Some((_, entry)) => entry.review = Some(review),
            None => library.entries.push((card, FxEntry { review: Some(review), ..FxEntry::new(card) })),
        }
        self.revision += 1;
        *self.touched.entry(card).or_default() += 1;
        // A reading under way may have read the review as it was.
        if self.reading.is_some() {
            self.load(app);
        }
        true
    }

    /// `offerFor(cards, what, deck)`: what having `cards` written would take on the person's connection.
    pub fn offer(&self, app: &App, cards: &[i32], what: &str, deck: Option<&str>) -> FxOffer {
        static LAST: Mutex<i64> = Mutex::new(0);

        let (per, price) = pricing(app, &self.shelf);
        // `newRequestId()`.
        // Its moment, or the next where another was made in it: one answer is to one offer (B1269).
        let own = {
            let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
            *last = last.wrapping_add(1).max(now());
            *last
        };
        let id = format!("fxr-{}", base36(own.unsigned_abs()));
        let about = Offered { id: &id, what, deck };
        FxOffer::of(about, cards, |c| canonical(app, c), |c| self.status(app, c), per, price)
    }

    /// Why a warning is right as it is, as far as it is typed; none while it is not being accepted.
    pub(crate) fn why(&self, card: i32, key: &str) -> Option<&str> {
        self.pane.whys.iter().find(|((c, k), _)| *c == card && k == key).map(|(_, why)| why.as_str())
    }

    /// The open deck's combos read when it is another. Whether it was.
    pub(crate) fn read_deck(&mut self, app: &App) -> bool {
        let id = &app.builder.deck_id;
        if self.pane.of.0 && self.pane.of.1 == *id {
            return false;
        }
        let store = Store::under(app.folder.clone(), "duel");
        let kept = id.as_ref().map_or(Kept::None, |id| store.read(&combos::path(id), ComboBook::read));
        self.pane.combos_unread = kept.unread();
        let book = if let Kept::Read(book) = kept { book } else { ComboBook::default() };
        let of = |c: combos::Combo| Combo { name: c.name, needs: c.needs, steps: c.steps };
        self.pane.combos = book.combos.into_iter().map(of).collect();
        (self.pane.chosen, self.pane.left) = (0, Vec::new());
        self.pane.of = (true, id.clone());
        true
    }

    fn take(&mut self, app: &App) -> bool {
        let mut changed = false;
        while let Some(came) = self.reading.as_ref().and_then(Work::next) {
            match came {
                Came::Found(read) => {
                    self.stand(read);
                    changed = true;
                }
                Came::Died(why) => {
                    self.problem = Some(why);
                    changed = true;
                }
                Came::Over => self.reading = None,
            }
        }
        changed |= self.take_compiled(app);
        // A pool brought up to date: every card is checked against it.
        if self.reading.is_none() && self.against != place(&app.builder.cards) {
            self.load(app);
        }
        changed
    }

    fn stand(&mut self, read: Shelf) {
        self.problem.clone_from(&read.closed);
        self.shelf = Arc::new(read);
        self.loaded = true;
        self.readings += 1;
        self.revision += 1;
        self.gate_moved();
    }
}

/// What a card takes to write on the person's connection, by what it took before, and that connection's price.
fn pricing(app: &App, shelf: &Shelf) -> (PerCard, Option<&'static Price>) {
    let connection = app.settings().ai.connection();
    let model = connection.map(|c| format!("{}/{}", c.provider, c.model));
    let price = connection.and_then(|c| prices::of_connection(&c.provider, c.base_url.as_deref(), &c.model));
    (fx_asks::per_card(&shelf.asked, model.as_deref()), price)
}

/// The library read, as it is from the app's start: the card a page reads beside it says what is written of it.
pub fn start(app: &mut App) {
    app.with(|_: &mut Effects, _| ());
}

/// A sync or a restore put others in the place of the written effects and of the goldfish's file.
pub(crate) fn read_again(app: &mut App) {
    if app.held::<Effects>().is_some() {
        app.with(|e: &mut Effects, app| e.load(app));
    }
    if app.held::<GoldfishRuns>().is_some() {
        app.with(|runs: &mut GoldfishRuns, app| runs.read_again(app));
    }
}

/// The same for the deck's combos, which its pane lists.
pub(crate) fn combos_came(app: &mut App) {
    if app.held::<Effects>().is_some() {
        app.with(|e: &mut Effects, _| e.pane.of.0 = false);
    }
}

/// A deck deleted: its goldfish file goes with it (`forgetDeck`).
pub(crate) fn forget(app: &mut App, id: &str) {
    if let Err(why) = app.with(|runs: &mut GoldfishRuns, _| runs.forget(id)) {
        app.failed(format!("The deck's goldfish file stayed: {why}"));
    }
}

/// A printing's card.
pub(crate) fn canonical(app: &App, code: i32) -> i32 {
    app.builder.cards.by_id(CardId(code)).map_or(code, |c| c.id.0)
}

/// `goldfishDeck()`: the builder's deck as a goldfish and the Mapper deal it.
pub fn goldfish_deck(app: &App) -> GoldfishDeck {
    let b = &app.builder;
    let codes = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
    GoldfishDeck {
        id: b.deck_id.clone(),
        fingerprint: ledger::fingerprint(&b.deck, Some(&|id| b.cards.by_id(id))),
        name: b.name.clone(),
        also: vec![ledger::fingerprint_v1(&b.deck)],
        ..GoldfishDeck::new(codes(&b.deck.main), codes(&b.deck.extra))
    }
}

/// What the person has asked to have written, as it stands now; none until the library was read.
pub(crate) fn asked(app: &App) -> Option<&FxAsked> {
    app.held::<Effects>().filter(|e| e.loaded).map(|e| &e.shelf.asked)
}

/// What the library's thread found taken in, when a page has asked for it. Whether anything drawn changed.
pub(crate) fn follow(app: &mut App) -> bool {
    // A run that was stopped says nothing of its end.
    if app.held::<AiState>().is_some_and(|ai| ai.stopped.is_some()) && app.held::<Effects>().is_some() {
        let stopped = app.with(|ai: &mut AiState, _| ai.stopped.take());
        app.with(|e: &mut Effects, app| stopped.iter().for_each(|session| e.ended(app, session)));
    }
    let took = app.held::<Effects>().is_some() && app.with(|e: &mut Effects, app| e.take(app));
    // What the person's own save came to is said where they saved it.
    let said = if took { app.with(|e: &mut Effects, _| e.unheard()) } else { Vec::new() };
    if !said.is_empty() && app.held::<Worlds>().is_some() {
        on_worlds(app, |w, _| said.into_iter().for_each(|words| w.line(LineKind::Note, words)));
    }
    let ran = app.held::<GoldfishRuns>().is_some() && app.with(|runs: &mut GoldfishRuns, app| runs.take(app));
    card::beside(app) || took || ran
}

#[cfg(test)]
mod tests {
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::duel::effects::fx_ref;

    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;

    /// The bench's cards over a data folder of its own.
    fn app() -> (App, tempfile::TempDir) {
        let dir = tempfile::tempdir().expect("a folder");
        let builder = BuilderState::new(fx_ref::cards(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(builder, Faces::new());
        app.folder = Some(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        (app, dir)
    }

    /// A reading under way as a warning is accepted had read the review as it was: it is not what stands in the end.
    #[test]
    fn a_warning_accepted_while_the_library_is_read_again_stays_accepted() {
        let (mut app, _dir) = app();
        let (root, pool) = (app.folder.clone().expect("a folder"), app.builder.cards.clone());
        let card = fx_ref::all_scripts()[0].card;
        root.create_dir(FOLDER).expect("a folder");
        let script = FxCodec::encode(&fx_ref::all_scripts()[0]);
        root.write(&format!("{FOLDER}/{}", fx_library::json(card)), script.as_bytes()).expect("written");
        let mut e = Effects { against: place(&pool), ..Effects::default() };
        e.give(Shelf::read(Some(&root), &pool));
        let before = Shelf::read(Some(&root), &pool);
        e.reading = Some(Work::begin("a reading", app.waker.clone(), move |_, tell| tell.say(before)).expect("begun"));
        assert!(e.accept(&mut app, card, "a", "The text says so"));
        while e.reading.is_some() {
            e.take(&app);
        }
        let review = e.shelf().entry(&pool, card).and_then(|e| e.review.clone());
        assert_eq!(review.map(|r| r.accepted.len()), Some(1));
    }

    /// The deck's combos a sync brought are the ones its pane lists.
    #[test]
    fn combos_that_came_by_a_sync_are_read_again() {
        let (mut app, _dir) = app();
        app.builder.deck_id = Some("demo".into());
        let root = app.folder.clone().expect("a folder");
        root.create_dir("duel/combos").expect("a folder");
        let write = |name: &str| {
            let book = format!(r#"{{"combos":[{{"id":"1","name":"{name}"}}],"version":1}}"#);
            root.write("duel/combos/demo.json", book.as_bytes()).expect("written");
        };
        let listed = |app: &mut App| {
            app.with(|e: &mut Effects, app| {
                e.read_deck(app);
                e.pane.combos.iter().map(|c| c.name.clone()).collect::<Vec<_>>()
            })
        };
        write("The old one");
        assert_eq!(listed(&mut app), ["The old one"]);
        write("The new one");
        assert_eq!(listed(&mut app), ["The old one"], "read once for a deck");
        crate::kept_pages::read_again(&mut app, |folder| folder == "duel", crate::kept_pages::From::Sync);
        assert_eq!(listed(&mut app), ["The new one"]);
    }

    /// A kit over the shared pool answers as one that has cards of its own does.
    #[test]
    fn a_shared_pool_reads_as_one_of_its_own() {
        let mut cards = fx_ref::cards();
        cards[0].alternate_ids.push(CardId(900_000_999));
        let pool = Arc::new(CardIndex::build(cards.clone()));
        let own = GoldfishKit::of(&fx_ref::all_scripts(), &cards);
        let shared = GoldfishKit::shared((*own.trust).clone(), &pool);
        let printings = cards.iter().map(|c| c.id.0).chain([900_000_999, 900_999_998]);
        for code in printings {
            assert_eq!(shared.canonical(code), own.canonical(code), "{code}");
            assert_eq!(shared.facts.canonical(code), own.facts.canonical(code), "{code}");
            assert_eq!(shared.facts.get(code), own.facts.get(code), "{code}");
            assert_eq!((shared.name(code), shared.known(code)), (own.name(code), own.known(code)), "{code}");
            assert_eq!(shared.hash(code), own.hash(code), "{code}");
        }
    }
}
