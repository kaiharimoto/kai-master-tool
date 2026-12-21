//! `core/duel/effects/ScriptBook.kt`: the scripts the engine plays by. Any printing resolves to its card's one script
//! through the canonical passcode; a script of a newer vocabulary is never here; of two scripts for one card the first
//! is kept. What Kotlin works out once a book (the unread effects and procedures, the triggers, the events they wait
//! for) is worked out as the book is made; the canonical passcodes and the hashes are remembered as they are asked.
//!
//! The pool-backed constructors (`over`, `canonical(cards)`) are the page's: the port's books are made over a
//! canonical function, as the engine's tests and the reference cards make theirs.
//!
//! Parity lane: `fx-book`.

use std::cell::RefCell;
use std::rc::Rc;

use crate::duel::word::Word;

use super::super::quick::QuickMap;
use super::card_script::{CardScript, Effect, Event, FxTag, FxVocab, Kind};
use super::fx_codec::FxCodec;
use super::fx_walk;

type Canon = Rc<dyn Fn(i32) -> i32>;

/// `ScriptBook`.
pub struct ScriptBook {
    /// Each card's script, in the order first given, by its canonical passcode.
    scripts: Vec<(i32, CardScript)>,
    at: QuickMap<i32, usize>,
    canon_from: Canon,
    /// `verifiedOnly`.
    pub verified_only: bool,
    /// `trustedOnly`.
    pub trusted_only: bool,
    canons: RefCell<QuickMap<i32, i32>>,
    hashes: RefCell<QuickMap<i32, Word>>,
    unread_effects: QuickMap<i32, Vec<Word>>,
    unread_procs: QuickMap<i32, Vec<usize>>,
    triggers: Vec<i32>,
    awaited: Vec<Event>,
}

impl std::fmt::Debug for ScriptBook {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ScriptBook({} scripts)", self.scripts.len())
    }
}

impl ScriptBook {
    fn new(scripts: Vec<(i32, CardScript)>, canon_from: Canon, verified_only: bool, trusted_only: bool) -> Self {
        let at = scripts.iter().enumerate().map(|(i, (c, _))| (*c, i)).collect();
        let mut unread_effects = QuickMap::default();
        let mut unread_procs = QuickMap::default();
        let mut triggers = Vec::new();
        let mut awaited: Vec<Event> = Vec::new();
        for (card, s) in &scripts {
            let effects: Vec<Word> =
                s.effects.iter().filter(|e| fx_walk::unread_effect(e)).map(|e| e.id.clone()).collect();
            if !effects.is_empty() {
                unread_effects.insert(*card, effects);
            }
            let procs: Vec<usize> = s
                .summon
                .as_ref()
                .map(|r| r.procs.iter().enumerate().filter(|(_, p)| fx_walk::unread_proc(p)).map(|(i, _)| i).collect())
                .unwrap_or_default();
            if !procs.is_empty() {
                unread_procs.insert(*card, procs);
            }
            if s.effects.iter().any(|e| e.kind == Kind::Trigger) {
                triggers.push(*card);
            }
            for e in &s.effects {
                if e.kind == Kind::Trigger
                    && let Some(t) = &e.trigger
                    && !awaited.contains(&t.on.event)
                {
                    awaited.push(t.on.event);
                }
            }
        }
        Self {
            scripts,
            at,
            canon_from,
            verified_only,
            trusted_only,
            canons: RefCell::new(QuickMap::default()),
            hashes: RefCell::new(QuickMap::default()),
            unread_effects,
            unread_procs,
            triggers,
            awaited,
        }
    }

    /// `EMPTY`.
    #[must_use]
    pub fn empty() -> Self {
        Self::new(Vec::new(), Rc::new(|c| c), false, false)
    }

    fn index(scripts: &[CardScript], canonical: &dyn Fn(i32) -> i32) -> Vec<(i32, CardScript)> {
        let mut out: Vec<(i32, CardScript)> = Vec::new();
        for s in scripts {
            if s.vocab > FxVocab::VERSION {
                continue;
            }
            let card = canonical(s.card);
            if !out.iter().any(|(c, _)| *c == card) {
                out.push((card, s.clone()));
            }
        }
        out
    }

    /// `all(scripts, canonical)`: every script, every effect.
    #[must_use]
    pub fn all(scripts: &[CardScript], canonical: Canon) -> Self {
        let indexed = Self::index(scripts, &*canonical);
        Self::new(indexed, canonical, false, false)
    }

    /// `verified(scripts, verified, canonical)`: verified effects only, [`FxTag::PROC`] for a card's procedures. A card
    /// with nothing verified is not in the book at all.
    #[must_use]
    pub fn verified(scripts: &[CardScript], verified: &[(i32, Vec<String>)], canonical: Canon) -> Self {
        // `verified.mapKeys { canonical(it.key) }`: a later printing's set stands for its card.
        let mut ok: Vec<(i32, &Vec<String>)> = Vec::new();
        for (code, ids) in verified {
            let card = canonical(*code);
            match ok.iter_mut().find(|(c, _)| *c == card) {
                Some(entry) => entry.1 = ids,
                None => ok.push((card, ids)),
            }
        }
        let empty = Vec::new();
        let kept = Self::index(scripts, &*canonical)
            .into_iter()
            .filter_map(|(card, s)| {
                let ids = ok.iter().find(|(c, _)| *c == card).map_or(&empty, |(_, ids)| *ids);
                let effects: Vec<Effect> =
                    s.effects.iter().filter(|e| ids.iter().any(|i| e.id == *i)).cloned().collect();
                let procs = ids.iter().any(|i| i == FxTag::PROC);
                if effects.is_empty() && !procs {
                    return None;
                }
                let summon = s
                    .summon
                    .clone()
                    .map(|r| if procs { r } else { super::card_script::SummonRule { procs: Vec::new(), ..r } });
                Some((card, CardScript { summon, effects, ..s }))
            })
            .collect();
        Self::new(kept, canonical, true, false)
    }

    /// `trusted(scripts, canonical)`: the goldfish's book, exactly the scripts it trusts, whole.
    #[must_use]
    pub fn trusted(scripts: &[CardScript], canonical: Canon) -> Self {
        let indexed = Self::index(scripts, &*canonical);
        Self::new(indexed, canonical, false, true)
    }

    /// `canonical(code)`: the canonical passcode of any printing, remembered.
    #[must_use]
    pub fn canonical(&self, code: i32) -> i32 {
        if let Some(c) = self.canons.borrow().get(&code) {
            return *c;
        }
        let c = (self.canon_from)(code);
        self.canons.borrow_mut().insert(code, c);
        c
    }

    /// `script(code)`: by any printing.
    #[must_use]
    pub fn script(&self, code: i32) -> Option<&CardScript> {
        self.place(code).map(|i| self.script_at(i))
    }

    /// Where the script of a card printed `code` is among the book's.
    pub(crate) fn place(&self, code: i32) -> Option<usize> {
        self.at.get(&self.canonical(code)).copied()
    }

    /// The script at a place of [`ScriptBook::place`]'s.
    pub(crate) fn script_at(&self, place: usize) -> &CardScript {
        &self.scripts[place].1
    }

    /// `has(code)`.
    #[must_use]
    pub fn has(&self, code: i32) -> bool {
        self.script(code).is_some()
    }

    /// `effect(code, id)`.
    #[must_use]
    pub fn effect(&self, code: i32, id: &str) -> Option<&Effect> {
        self.script(code).and_then(|s| s.effect(id))
    }

    /// `cards`: every card the book holds a script for, in the order first given.
    #[must_use]
    pub fn cards(&self) -> Vec<i32> {
        self.scripts.iter().map(|(c, _)| *c).collect()
    }

    /// `unread(code, id)`.
    #[must_use]
    pub fn unread(&self, code: i32, id: &str) -> bool {
        !self.unread_effects.is_empty()
            && self.unread_effects.get(&self.canonical(code)).is_some_and(|ids| ids.iter().any(|i| *i == *id))
    }

    /// `unreadProc(code, index)`.
    #[must_use]
    pub fn unread_proc(&self, code: i32, index: usize) -> bool {
        !self.unread_procs.is_empty()
            && self.unread_procs.get(&self.canonical(code)).is_some_and(|ids| ids.contains(&index))
    }

    /// `triggers`: the cards whose scripts hold a trigger effect, in the book's order.
    #[must_use]
    pub fn triggers(&self) -> &[i32] {
        &self.triggers
    }

    /// `watches(code)`: whether a card printed `code` holds a trigger effect.
    #[must_use]
    pub fn watches(&self, code: i32) -> bool {
        self.triggers.contains(&self.canonical(code))
    }

    /// `awaited`: the events any trigger effect waits for.
    #[must_use]
    pub fn awaited(&self) -> &[Event] {
        &self.awaited
    }

    /// `hash(code)`: the script's hash, worked out once a card; empty without one.
    #[must_use]
    pub fn hash(&self, code: i32) -> Word {
        if let Some(h) = self.hashes.borrow().get(&code) {
            return h.clone();
        }
        let h = self.script(code).map(|s| Word::from(FxCodec::hash(s))).unwrap_or_default();
        self.hashes.borrow_mut().insert(code, h.clone());
        h
    }

    /// `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.scripts.len()
    }
}
