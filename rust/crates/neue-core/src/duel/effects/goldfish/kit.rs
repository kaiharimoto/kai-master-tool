//! `core/duel/effects/goldfish/GoldfishDeck.kt`'s `GoldfishKit`: what a search reads by, the trusted scripts' book,
//! the pool's facts and the duel's catalogue over a list of cards, and which cards it plays as inert.
//!
//! Kotlin builds it over `FxTrust`, the effect library's statuses. Only the trust a list of scripts written in full
//! has is here (`FxTrust` over entries with no finding, each `UNTESTED`): the bench's, every reference script trusted
//! as written. The library's statuses and warnings are Ai's effect writing, a later slice.
//!
//! Parity lanes: `search-moves`, `search-ladder` (the bench's print).

use std::collections::HashMap;
use std::rc::Rc;

use crate::duel::state::CardInst;
use crate::duel::verbs::{DuelCardInfo, DuelCatalog};
use crate::model::card::Card;

use super::super::card_script::CardScript;
use super::super::fx_codec::FxCodec;
use super::super::fx_facts::FxFacts;
use super::super::fx_state::FxTable;
use super::super::script_book::ScriptBook;

/// `DuelCatalog.cached { code -> cards(code)?.let(DuelCardInfo::of) }`: the catalogue over a pool of cards.
#[derive(Debug, Clone)]
pub struct PoolCatalog {
    by_id: Rc<HashMap<i32, Card>>,
}

impl DuelCatalog for PoolCatalog {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        self.by_id.get(&code).map(DuelCardInfo::of)
    }
}

/// `GoldfishKit`: the book, the facts, the catalogue, and each trusted script's hash.
#[derive(Debug, Clone)]
pub struct GoldfishKit {
    /// `book`: exactly the trusted scripts (`ScriptBook.trusted`).
    pub book: Rc<ScriptBook>,
    /// `facts`.
    pub facts: Rc<FxFacts>,
    /// `catalog`.
    pub catalog: PoolCatalog,
    /// The trusted scripts by the card each names, for `trust.hash`.
    trusted: Rc<Vec<(i32, CardScript)>>,
}

impl GoldfishKit {
    /// `GoldfishKit.of(FxTrust(scripts, canonical = facts::canonical), pool)`: every one of `scripts` trusted as
    /// written, over `pool` (every printing resolves).
    #[must_use]
    pub fn of(scripts: &[CardScript], pool: &[Card]) -> Self {
        let mut by_id: HashMap<i32, Card> = HashMap::new();
        for c in pool {
            for p in c.passcodes() {
                by_id.insert(p.0, c.clone());
            }
        }
        let facts = Rc::new(FxFacts::of_cards(pool));
        let f = facts.clone();
        let canon: Rc<dyn Fn(i32) -> i32> = Rc::new(move |c| f.canonical(c));
        // `scripts.associate { s.card to … }`: a card's last script stands, in its first card's place.
        let mut entries: Vec<(i32, CardScript)> = Vec::new();
        for s in scripts {
            match entries.iter_mut().find(|(c, _)| *c == s.card) {
                Some(e) => e.1 = s.clone(),
                None => entries.push((s.card, s.clone())),
            }
        }
        let list: Vec<CardScript> = entries.iter().map(|(_, s)| s.clone()).collect();
        let book = Rc::new(ScriptBook::trusted(&list, canon));
        Self { book, facts, catalog: PoolCatalog { by_id: Rc::new(by_id) }, trusted: Rc::new(entries) }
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

    /// `trust.hash(code)`: the trusted script's hash (`FxCodec.hash`), none without one.
    #[must_use]
    pub fn hash(&self, code: i32) -> Option<String> {
        let card = self.book.canonical(code);
        self.trusted.iter().find(|(c, _)| *c == card).map(|(_, s)| FxCodec::hash(s))
    }
}
