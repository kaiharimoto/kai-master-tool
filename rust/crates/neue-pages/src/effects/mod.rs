//! The library of written effects as a search reads it (`effects/Effects.kt`'s `readAll`, `readOne` and `trust`,
//! `goldfishKit`): `<data>/effects/`, each card's compiled script, what a person accepted of its warnings, and the marks of the
//! cards played by hand. It is read whole, on a thread, and nothing here writes.
//!
//! Compiling a script is Ai World's, which is not here yet (R7.6): a card whose source has changed since it was compiled is
//! read as one that does not compile, so nothing plays by an effect it no longer has.

pub(crate) mod coverage;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::evidence::ledger;
use neue_core::backup::paths::{compiled_of, review_of, source_of};
use neue_core::duel::effects::fx_check;
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_library::{self, FOLDER, FxEntry, FxReview, PLAYED};
use neue_core::duel::effects::fx_trust::{FxPlayed, FxTrust};
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::mapper::compare::deck_coverage::DeckCoverage;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;
use neue_profile::DataRoot;

use crate::shell::{App, Held};
use crate::work::{Came, Work};

const NOT_COMPILED: &str = "Its source has changed since it was compiled, which this version does not do yet.";

fn text(root: &DataRoot, name: &str) -> Option<String> {
    String::from_utf8(root.read(&format!("{FOLDER}/{name}")).ok()?).ok()
}

/// `readOne`: a card as the library holds it, checked against the pool.
fn entry(root: &DataRoot, names: &[String], card: i32, pool: &CardIndex, canonical: &dyn Fn(i32) -> i32) -> FxEntry {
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
#[derive(Debug, Default)]
pub struct Shelf {
    entries: Vec<(i32, FxEntry)>,
    played: FxPlayed,
    /// Cards past `FxPaths.MOST_SCRIPTS`: kept on disk, never read.
    pub over: Vec<i32>,
}

impl Shelf {
    /// `readAll`: every card of the library in `root`, checked against `pool`.
    pub fn read(root: Option<&DataRoot>, pool: &CardIndex) -> Self {
        let Some(root) = root else { return Shelf::default() };
        let canonical = |code: i32| pool.by_id(CardId(code)).map_or(code, |c| c.id.0);
        let names = root.list(FOLDER).unwrap_or_default();
        let mut cards = Vec::new();
        for name in &names {
            let card = source_of(name).or_else(|| compiled_of(name)).or_else(|| review_of(name));
            cards.extend(card.filter(|card| !cards.contains(card)));
        }
        let (kept, over) = fx_library::capped(&cards);
        let entries = kept.iter().map(|c| (*c, entry(root, &names, *c, pool, &canonical))).collect();
        Shelf { entries, played: FxPlayed::decode(text(root, PLAYED).as_deref()), over }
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
        let index = self.pool.clone();
        let canonical = move |code: i32| index.by_id(CardId(code)).map_or(code, |c| c.id.0);
        let trust = FxTrust::new(self.shelf.entries.clone(), self.shelf.played.clone(), Rc::new(canonical));
        GoldfishKit::shared(trust, &self.pool)
    }
}

/// `goldfishKit()` for one search, the library read here.
pub fn kit(root: Option<&DataRoot>, pool: &Arc<CardIndex>) -> GoldfishKit {
    Recipe::of(Arc::new(Shelf::read(root, pool)), pool.clone()).kit()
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
    /// The coverage unfolded on the page (`CoverageStrip`'s `shown`), folded again as the deck or the library changes.
    pub(crate) unfolded: Option<DeckCoverage>,
    /// Why the library could not be read.
    pub problem: Option<String>,
    reading: Option<Work<Shelf>>,
    /// The pool it was checked against, by where its cards are.
    against: usize,
    kit: RefCell<Option<(u32, usize, Rc<GoldfishKit>)>>,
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
        let begun = Work::begin("the library of effects", app.waker.clone(), move |_, tell| {
            tell.say(Shelf::read(root.as_ref(), &pool));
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
        // A pool brought up to date: every card is checked against it.
        if self.reading.is_none() && self.against != place(&app.builder.cards) {
            self.load(app);
        }
        changed
    }

    fn stand(&mut self, read: Shelf) {
        self.shelf = Arc::new(read);
        self.loaded = true;
        self.problem = None;
        self.revision += 1;
    }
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

/// What the library's thread found taken in, when a page has asked for it. Whether anything drawn changed.
pub(crate) fn follow(app: &mut App) -> bool {
    app.held::<Effects>().is_some() && app.with(|e: &mut Effects, app| e.take(app))
}

#[cfg(test)]
mod tests {
    use neue_core::duel::effects::fx_ref;

    use super::*;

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
