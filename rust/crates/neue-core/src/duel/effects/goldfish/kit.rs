//! `core/duel/effects/goldfish/GoldfishDeck.kt`'s `GoldfishKit`: what a search reads by, the trusted scripts' book,
//! the pool's facts and the duel's catalogue over a list of cards, and which cards it plays as inert.
//!
//! It is built over what the library of effects trusts ([`FxTrust`]): an untested or warned script is used, a broken,
//! unsupported or missing one does nothing.
//!
//! Parity lanes: `goldfish-run`, `search-moves`, `search-ladder` (the bench's print).

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use crate::duel::state::CardInst;
use crate::duel::verbs::{CachedCatalog, DuelCardInfo, DuelCatalog};
use crate::model::card::{Card, CardId};
use crate::search::card_index::CardIndex;

use super::super::card_script::CardScript;
use super::super::fx_check::FxReport;
use super::super::fx_codec::FxRead;
use super::super::fx_facts::FxFacts;
use super::super::fx_library::FxEntry;
use super::super::fx_state::FxTable;
use super::super::fx_trust::{FxPlayed, FxTrust};
use super::super::script_book::ScriptBook;

/// `DuelCatalog.cached { code -> cards(code)?.let(DuelCardInfo::of) }`: the catalogue over a pool of cards.
#[derive(Debug, Clone)]
pub struct PoolCatalog {
    known: Rc<CachedCatalog>,
}

impl DuelCatalog for PoolCatalog {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        self.known.info(code)
    }
}

/// `GoldfishKit.BLANK`: a card that is nothing, no facts, no script, picked by no effect, outside every passcode range.
pub const BLANK: i32 = 999_999_999;

/// `GoldfishKit`: the book, the facts, the catalogue, and each trusted script's hash.
#[derive(Clone)]
pub struct GoldfishKit {
    /// `book`: exactly the trusted scripts (`ScriptBook.trusted`).
    pub book: Rc<ScriptBook>,
    /// `facts`.
    pub facts: Rc<FxFacts>,
    /// `catalog`.
    pub catalog: PoolCatalog,
    /// `trust`.
    pub trust: Rc<FxTrust>,
}

impl GoldfishKit {
    /// `GoldfishKit.of(trust, pool)`: what `trust` trusts, over `pool` (every printing resolves).
    #[must_use]
    pub fn over(trust: FxTrust, pool: &[Card]) -> Self {
        Self::with(Rc::new(trust), Rc::new(FxFacts::of_cards(pool)), pool)
    }

    /// `GoldfishKit(trust) { index.byId(CardId(it)) }`: what `trust` trusts, over the app's own pool, shared as it is: a
    /// card is read when it is first asked for, so a kit costs next to nothing to make.
    #[must_use]
    pub fn shared(trust: FxTrust, index: &Arc<CardIndex>) -> Self {
        let pool = index.clone();
        let known = CachedCatalog::new(Box::new(move |code| pool.by_id(CardId(code)).map(DuelCardInfo::of)));
        Self::made(Rc::new(trust), Rc::new(FxFacts::over(index)), known)
    }

    /// `GoldfishKit.of(FxTrust(scripts, canonical = facts::canonical), pool)`: every one of `scripts` trusted as
    /// written, over `pool`.
    #[must_use]
    pub fn of(scripts: &[CardScript], pool: &[Card]) -> Self {
        let facts = Rc::new(FxFacts::of_cards(pool));
        let f = facts.clone();
        // `scripts.associate { s.card to … }`: a card's last script stands, in its first card's place.
        let mut entries: Vec<(i32, FxEntry)> = Vec::new();
        for s in scripts {
            let mut entry = FxEntry::new(s.card);
            entry.compiled = Some(FxRead::Script(s.clone()));
            entry.report = Some(FxReport { card: s.card, findings: Vec::new() });
            match entries.iter_mut().find(|(c, _)| *c == s.card) {
                Some(e) => e.1 = entry,
                None => entries.push((s.card, entry)),
            }
        }
        let trust = FxTrust::new(entries, FxPlayed::default(), Rc::new(move |c| f.canonical(c)));
        Self::with(Rc::new(trust), facts, pool)
    }

    fn with(trust: Rc<FxTrust>, facts: Rc<FxFacts>, pool: &[Card]) -> Self {
        let mut by_id: HashMap<i32, Card> = HashMap::new();
        for c in pool {
            for p in c.passcodes() {
                by_id.insert(p.0, c.clone());
            }
        }
        let known = CachedCatalog::new(Box::new(move |code| by_id.get(&code).map(DuelCardInfo::of)));
        Self::made(trust, facts, known)
    }

    fn made(trust: Rc<FxTrust>, facts: Rc<FxFacts>, known: CachedCatalog) -> Self {
        Self { book: Rc::new(trust.book()), facts, catalog: PoolCatalog { known: Rc::new(known) }, trust }
    }

    /// `canonical(code)`.
    #[must_use]
    pub fn canonical(&self, code: i32) -> i32 {
        self.book.canonical(code)
    }

    /// `known(code)`: a trusted script, or a Normal Monster (nothing to know).
    #[must_use]
    pub fn known(&self, code: i32) -> bool {
        self.book.has(code) || self.facts.get(code).is_some_and(|f| f.normal())
    }

    /// `inert(code)`: played as inert, never activated, summoned, Set, material or a Tribute.
    #[must_use]
    pub fn inert(&self, code: i32) -> bool {
        !self.known(code)
    }

    /// `inertUid(uid, t)`: `uid` on `t` is a card played as inert (a token never is).
    #[must_use]
    pub fn inert_uid(&self, uid: i32, t: &FxTable) -> bool {
        let Some(c) = t.state.card(uid) else { return false };
        let c: &CardInst = c;
        if c.token {
            return false;
        }
        self.inert(c.code)
    }

    /// `name(code)`: a card's name, the pool's, then its facts'; `#code` for a card neither knows.
    #[must_use]
    pub fn name(&self, code: i32) -> String {
        if code == BLANK {
            return "a blank card".to_string();
        }
        if let Some(c) = self.catalog.info(code) {
            return c.name;
        }
        self.facts.get(code).map_or_else(|| format!("#{code}"), |f| f.name.clone())
    }

    /// `trust.library(cards)`: the trusted scripts' print over `cards`, what moving makes a run or a library stale.
    #[must_use]
    pub fn library(&self, cards: &[i32]) -> String {
        self.trust.library(cards)
    }

    /// `trust.hash(code)`: the trusted script's hash (`FxCodec.hash`), none without one.
    #[must_use]
    pub fn hash(&self, code: i32) -> Option<String> {
        self.trust.hash(code)
    }
}
