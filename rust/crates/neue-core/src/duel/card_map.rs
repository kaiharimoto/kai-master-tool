//! `core/duel/CardMap.kt`: a table's cards by uid, in the order a `LinkedHashMap` keeps them.
//!
//! Kotlin holds a table's cards two ways: the plain map a table was read, dealt or rebuilt as (`cards - uid`, `cards +
//! (uid to card)`), and the `CardMap` `DuelRules` keeps once it has changed a card, whose uids and their places are
//! shared by every table made from it while no card joins or leaves. The answers are the same either way; what
//! differs is how a table's place index is built (`DuelState.placeOf`), so [`Cards`] says which it is ([`Cards::kept`])
//! and shares its places ([`Cards::same_positions`]) exactly where Kotlin's `CardMap` does.
//!
//! `IntTable`, the index a plain map's table builds, answers as a full walk of the table does, so it is that walk
//! here (`DuelState::walked`), not a type of its own.

use std::cell::OnceCell;
use std::rc::Rc;

use crate::json::Element;
use crate::kotlinx::{self, Config, Failure, Typed};

use super::effects::fx_facts::{FxCard, FxFacts};
use super::effects::script_book::ScriptBook;
use super::quick::QuickMap;
use super::state::CardInst;

/// Each uid's position among the cards: never changed once built, so the maps made from one share it.
///
/// Asked several times a card for every move made, so a dealt card's uid (below [`Slots::LOW`]: seat 0's from 1, seat
/// 1's from 1001) is an index into a list. Any other, a token's or a file's, is looked up in a map.
#[derive(Debug)]
struct Slots {
    /// Each low uid's position, [`Slots::NONE`] where the table holds no such card.
    low: Vec<u32>,
    rest: QuickMap<i32, usize>,
    printed: OnceCell<Printed>,
}

/// What the cards of a table are as `book` and `facts` have them, by position: worked out once for all the tables that
/// share their positions, since a card in its position is the same card on each, whatever has happened to it.
#[derive(Debug)]
pub(crate) struct Printed {
    book: Rc<ScriptBook>,
    facts: Rc<FxFacts>,
    cards: Vec<Print>,
    /// The cards whose scripts hold a trigger effect, no token, by uid.
    pub(crate) watchers: Vec<i32>,
}

/// One card as it is printed.
#[derive(Debug)]
pub(crate) struct Print {
    /// Its canonical passcode.
    pub(crate) code: i32,
    /// Its script's place in the book.
    pub(crate) script: Option<usize>,
    /// Its facts; a token's are its own, not these.
    pub(crate) card: Option<Rc<FxCard>>,
}

impl Printed {
    fn of(held: &[Rc<CardInst>], book: &Rc<ScriptBook>, facts: &Rc<FxFacts>) -> Self {
        let print = |c: &Rc<CardInst>| Print {
            code: book.canonical(c.code),
            script: book.place(c.code),
            card: if c.token { None } else { facts.get(c.code) },
        };
        let mut watchers: Vec<i32> = held.iter().filter(|c| !c.token && book.watches(c.code)).map(|c| c.uid).collect();
        watchers.sort_unstable();
        Self { book: book.clone(), facts: facts.clone(), cards: held.iter().map(print).collect(), watchers }
    }

    /// The card at a position.
    pub(crate) fn at(&self, position: usize) -> &Print {
        &self.cards[position]
    }
}

impl Slots {
    const LOW: usize = 2048;
    const NONE: u32 = u32::MAX;

    fn low(uid: i32) -> Option<usize> {
        usize::try_from(uid).ok().filter(|u| *u < Self::LOW)
    }

    fn of(uids: &[i32]) -> Rc<Self> {
        let top = uids.iter().filter_map(|u| Self::low(*u)).max().map_or(0, |u| u + 1);
        let mut low = vec![Self::NONE; top];
        let mut rest = QuickMap::default();
        for (p, &u) in uids.iter().enumerate() {
            match Self::low(u) {
                Some(i) => low[i] = u32::try_from(p).expect("a table's cards"),
                None => {
                    rest.insert(u, p);
                }
            }
        }
        Rc::new(Self { low, rest, printed: OnceCell::new() })
    }

    fn at(&self, uid: i32) -> Option<usize> {
        match usize::try_from(uid).ok().and_then(|u| self.low.get(u)) {
            Some(&Self::NONE) => None,
            Some(&p) => usize::try_from(p).ok(),
            None if self.rest.is_empty() => None,
            None => self.rest.get(&uid).copied(),
        }
    }
}

/// `DuelState.cards`: the cards by uid, in their order.
#[derive(Debug, Clone)]
pub struct Cards {
    uids: Rc<Vec<i32>>,
    held: Vec<Rc<CardInst>>,
    slots: Rc<Slots>,
    /// A `CardMap`, made by `DuelRules`; false for the plain map a table was read, dealt or rebuilt as.
    kept: bool,
}

impl Default for Cards {
    fn default() -> Self {
        Self::plain(Vec::new())
    }
}

impl Cards {
    /// A plain map of `entries` by their keys, a key given twice keeping its first place and its last card
    /// (`LinkedHashMap.put`).
    pub(crate) fn plain(entries: Vec<(i32, CardInst)>) -> Self {
        let mut uids: Vec<i32> = Vec::with_capacity(entries.len());
        let mut held: Vec<Rc<CardInst>> = Vec::with_capacity(entries.len());
        for (key, card) in entries {
            if let Some(p) = uids.iter().position(|&u| u == key) {
                held[p] = Rc::new(card);
            } else {
                uids.push(key);
                held.push(Rc::new(card));
            }
        }
        Self::built(uids, held, false)
    }

    fn built(uids: Vec<i32>, held: Vec<Rc<CardInst>>, kept: bool) -> Self {
        let slots = Slots::of(&uids);
        Self { uids: Rc::new(uids), held, slots, kept }
    }

    /// Whether this is a `CardMap`, kept by `DuelRules`.
    pub(crate) fn kept(&self) -> bool {
        self.kept
    }

    /// The card `uid`, or none when the table holds none.
    pub fn get(&self, uid: i32) -> Option<&Rc<CardInst>> {
        self.position(uid).map(|p| &self.held[p])
    }

    /// Whether the table holds the card `uid`.
    pub fn contains(&self, uid: i32) -> bool {
        self.slots.at(uid).is_some()
    }

    /// Where `uid` stands among the cards.
    pub(crate) fn position(&self, uid: i32) -> Option<usize> {
        self.slots.at(uid)
    }

    /// The card at a position.
    pub(crate) fn card_at(&self, position: usize) -> &Rc<CardInst> {
        &self.held[position]
    }

    /// How many cards.
    pub fn len(&self) -> usize {
        self.uids.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.uids.is_empty()
    }

    /// The uids, in order.
    pub fn uids(&self) -> &[i32] {
        &self.uids
    }

    /// The cards, in order.
    pub fn values(&self) -> impl Iterator<Item = &Rc<CardInst>> {
        self.held.iter()
    }

    /// `cards.mapValues`: a plain map of the same cards, those `change` answers for changed.
    pub(crate) fn each(&self, change: impl Fn(&CardInst) -> Option<CardInst>) -> Self {
        let held = self.held.iter().map(|c| change(c).map_or_else(|| Rc::clone(c), Rc::new)).collect();
        Self::built(self.uids.to_vec(), held, false)
    }

    /// [`Printed`] by `book` and `facts`; none when these positions were first asked by others, as no search does.
    pub(crate) fn printed(&self, book: &Rc<ScriptBook>, facts: &Rc<FxFacts>) -> Option<&Printed> {
        let kept = self.slots.printed.get_or_init(|| Printed::of(&self.held, book, facts));
        (Rc::ptr_eq(&kept.book, book) && Rc::ptr_eq(&kept.facts, facts)).then_some(kept)
    }

    /// `samePositions`: both `CardMap`s whose uids stand in the same places, shared.
    pub(crate) fn same_positions(&self, other: &Self) -> bool {
        self.kept && other.kept && Rc::ptr_eq(&self.slots, &other.slots)
    }

    /// `CardMap.of(cards).with(uid, card)` of a card held, `f` making its change: in its place, a card of this table's
    /// own from now on, and a `CardMap` from now on. A plain map made a `CardMap` takes places of its own.
    pub(crate) fn change(&mut self, uid: i32, f: impl FnOnce(&mut CardInst)) {
        if !self.kept {
            *self = Self::built(self.uids.to_vec(), std::mem::take(&mut self.held), true);
        }
        if let Some(p) = self.position(uid) {
            let card = Rc::make_mut(&mut self.held[p]);
            let was = (card.uid, card.code, card.token);
            f(card);
            // What is printed on it is kept for every table that shares its position ([`Printed`]).
            debug_assert_eq!(was, (card.uid, card.code, card.token), "a card made another in its place");
        }
    }

    /// `cards - uid`: a plain map without it.
    pub(crate) fn without(&self, uid: i32) -> Self {
        let mut uids = Vec::with_capacity(self.uids.len());
        let mut held = Vec::with_capacity(self.held.len());
        for (u, card) in self.uids.iter().zip(&self.held) {
            if *u != uid {
                uids.push(*u);
                held.push(card.clone());
            }
        }
        Self::built(uids, held, false)
    }

    /// `cards + (uid to card)`: a plain map with it, in its place when held, else last.
    pub(crate) fn plus(&self, uid: i32, card: CardInst) -> Self {
        let mut uids = self.uids.to_vec();
        let mut held = self.held.clone();
        if let Some(p) = self.position(uid) {
            held[p] = Rc::new(card);
        } else {
            uids.push(uid);
            held.push(Rc::new(card));
        }
        Self::built(uids, held, false)
    }
}

/// `Map<Int, CardInst>` as kotlinx reads and writes it: a key given twice keeps its first place and its last card.
impl Typed for Cards {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let map = kotlinx::Map::<i32, CardInst>::read(element, config)?;
        let mut uids = Vec::with_capacity(map.0.len());
        let mut held = Vec::with_capacity(map.0.len());
        for (uid, card) in map.0 {
            uids.push(uid);
            held.push(Rc::new(card));
        }
        Ok(Self::built(uids, held, false))
    }

    fn write(&self, config: &Config) -> Result<Element, Failure> {
        let mut object = crate::json::Object::default();
        for (uid, card) in self.uids.iter().zip(&self.held) {
            object.push(uid.to_string(), card.write(config)?);
        }
        Ok(Element::Object(object))
    }

    /// A map's equality: the same uids, each with an equal card, in whatever order.
    fn same(&self, other: &Self) -> bool {
        self.len() == other.len()
            && self.uids.iter().zip(&self.held).all(|(u, card)| other.get(*u).is_some_and(|theirs| card.same(theirs)))
    }

    fn samples<M: kotlinx::samples::Maker>(maker: &mut M) -> Vec<Element> {
        kotlinx::Map::<i32, CardInst>::samples(maker)
    }
}
