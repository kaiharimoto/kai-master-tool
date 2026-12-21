//! `core/duel/effects/FxState.kt`: what the table does not hold and the engine folds beside it, never stored, and the
//! engine's view of a duel at one moment ([`FxTable`]).
//!
//! The look-up sets and maps (Normal Summons made, summons, sends, Sets, Special Summons by name, properly summoned
//! monsters, instances, tokens) are only ever asked about, never walked, so they are ordered sets and maps here; the
//! lists the engine reads in order (uses, grants, restrictions, deeds, links, pending triggers, Level changes,
//! negations) keep Kotlin's order. A link's bindings and declarations keep theirs, which a tag's memo writes.
//!
//! What Kotlin works out once a table (the restrictions in force, each refusal) is worked out as it is asked here.
//!
//! Parity lanes: `fx-state`, `fx-filters`, `fx-moves`.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::duel::action::Place;
use crate::duel::card_map::Printed;
use crate::duel::shared::Shared;
use crate::duel::state::{CardInst, DuelState, PileKind, UNTIL_DUEL};
use crate::duel::word::Word;

use super::card_script::{
    Ban, CardScript, Cause, Declared, Event, Filter, LevelChange, Negation, Pick, ProcKind, Restriction,
};
use super::fx_facts::{FxCard, FxFacts};
use super::script_book::ScriptBook;

/// Names bound to cards, in the order first bound: a map whose order a tag's memo writes.
pub type Bound = Shared<Vec<(Word, Vec<i32>)>>;

/// What was declared, by the name each declaration bound it under, in the order first bound.
pub type Declarations = Shared<Vec<(Word, Declared)>>;

/// `mapOf(Pick.SELF to listOf(uid))`: nothing bound but the card itself.
#[must_use]
pub(crate) fn bound_to(uid: i32) -> Bound {
    vec![(Word::Known(Pick::SELF), vec![uid])].into()
}

/// `bound[name]`.
#[must_use]
pub(crate) fn bound_get<'a>(bound: &'a Bound, name: &str) -> Option<&'a Vec<i32>> {
    bound.iter().find(|(k, _)| *k == *name).map(|(_, v)| v)
}

/// `bound[name] = v`: in its place when it is there, else at the end.
pub(crate) fn bound_put(bound: &mut Bound, name: &Word, v: Vec<i32>) {
    match bound.iter_mut().find(|(k, _)| k == name) {
        Some(entry) => entry.1 = v,
        None => bound.push((name.clone(), v)),
    }
}

/// `declared[name] = d`.
pub(crate) fn declared_put(declared: &mut Declarations, name: &Word, d: Declared) {
    match declared.iter_mut().find(|(k, _)| k == name) {
        Some(entry) => entry.1 = d,
        None => declared.push((name.clone(), d)),
    }
}

/// `OptUse`: a once-per-turn use.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct OptUse {
    pub seat: i32,
    pub card: i32,
    pub effect: Word,
    pub key: String,
    pub uid: i32,
    /// The card's instance when used.
    pub life: i32,
    pub turn: i32,
    /// Once per Duel: never dropped at the turn's end.
    pub duel: bool,
    pub link: Option<i32>,
    pub refunds: bool,
}

/// `Deed`: something a seat did this turn.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Deed {
    pub seat: i32,
    pub uid: i32,
    pub ban: Ban,
    pub extra: bool,
    pub link: Option<i32>,
}

/// `NormalGrant`: "Normal Summon 1 more".
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct NormalGrant {
    pub seat: i32,
    pub source: i32,
    pub filter: Filter,
    pub used: bool,
}

/// `InForce`: a restriction in force on `seat`, left by `source`.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct InForce {
    pub restriction: Restriction,
    pub seat: i32,
    pub source: i32,
    pub turn: i32,
    pub lock: Option<i32>,
    pub link: Option<i32>,
}

/// `FxEvent`: something that happened, for triggers to read.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct FxEvent {
    pub event: Event,
    pub uid: i32,
    pub seat: i32,
    pub from: Option<Place>,
    pub to: Option<Place>,
    pub cause: Option<Cause>,
    pub summon: Option<ProcKind>,
    pub source: Option<i32>,
    pub batch: i32,
}

impl FxEvent {
    /// An event with nothing but its kind, card and seat.
    #[must_use]
    pub fn of(event: Event, uid: i32, seat: i32) -> Self {
        Self { event, uid, seat, from: None, to: None, cause: None, summon: None, source: None, batch: 0 }
    }
}

/// `Pending`: a trigger waiting to go on a chain.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Pending {
    pub uid: i32,
    pub card: i32,
    pub effect: Word,
    pub seat: i32,
    pub mandatory: bool,
    pub event: FxEvent,
    /// Nothing has happened since its event.
    pub last: bool,
}

/// `FxLink`: a chain link as the engine knows it.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct FxLink {
    pub link: i32,
    pub seat: i32,
    pub uid: i32,
    pub card: i32,
    pub effect: Word,
    pub speed: i32,
    pub bound: Bound,
    pub effect_negated: bool,
    pub script: Word,
    pub verified: bool,
    /// Each bound card's instance as it was bound.
    pub lives: BTreeMap<i32, i32>,
    pub declared: Declarations,
    /// The activated card's instance as its link formed.
    pub life: i32,
}

/// `FxState`: a state made from another shares every list and map it does not change, as Kotlin's `copy()` does.
#[derive(Debug, Clone, PartialEq, Default)]
#[allow(missing_docs)]
pub struct FxState {
    pub turn: i32,
    pub normals: Shared<BTreeMap<i32, i32>>,
    pub grants: Shared<Vec<NormalGrant>>,
    pub uses: Shared<Vec<OptUse>>,
    pub summoned: Shared<BTreeMap<i32, ProcKind>>,
    pub sent: Shared<BTreeSet<i32>>,
    pub set_cards: Shared<BTreeSet<i32>>,
    pub specials: Shared<BTreeMap<i32, BTreeSet<i32>>>,
    pub restrictions: Shared<Vec<InForce>>,
    pub deeds: Shared<Vec<Deed>>,
    pub links: Shared<Vec<FxLink>>,
    pub pending: Shared<Vec<Pending>>,
    pub levels: Shared<Vec<LevelChange>>,
    pub negated: Shared<Vec<Negation>>,
    pub proper: Shared<BTreeSet<i32>>,
    pub lives: Shared<BTreeMap<i32, i32>>,
    pub tokens: Shared<BTreeMap<i32, Rc<FxCard>>>,
    pub inferred: bool,
    pub rolls: i32,
    pub batch: i32,
    pub since: i32,
    pub priority: Option<i32>,
    pub passes: i32,
    pub resolving: bool,
}

impl FxState {
    /// `FxState()` with its defaults: turn 1.
    #[must_use]
    pub fn new() -> Self {
        Self { turn: 1, ..Self::default() }
    }

    /// `at(s)`: a fresh state for the table `s`, its turn.
    #[must_use]
    pub fn at(s: &DuelState) -> Self {
        Self { turn: s.turn, ..Self::default() }
    }

    /// `life(uid)`: the card's instance.
    #[must_use]
    pub fn life(&self, uid: i32) -> i32 {
        self.lives.get(&uid).copied().unwrap_or(0)
    }

    /// `normalsUsed(seat)`.
    #[must_use]
    pub fn normals_used(&self, seat: i32) -> i32 {
        self.normals.get(&seat).copied().unwrap_or(0)
    }

    /// `forTurn(turn)`: the same when it is already that turn's, else the per-turn parts dropped.
    #[must_use]
    pub fn for_turn(&self, turn: i32) -> Self {
        self.clone().into_turn(turn)
    }

    /// [`FxState::for_turn`] of a state no one else needs.
    pub(crate) fn into_turn(self, turn: i32) -> Self {
        if turn == self.turn {
            return self;
        }
        Self {
            turn,
            normals: Shared::default(),
            grants: Shared::default(),
            uses: self.uses.iter().filter(|u| u.duel).cloned().collect(),
            summoned: Shared::default(),
            sent: Shared::default(),
            set_cards: Shared::default(),
            specials: Shared::default(),
            restrictions: self.restrictions.iter().filter(|r| r.restriction.until == UNTIL_DUEL).cloned().collect(),
            deeds: Shared::default(),
            links: Shared::default(),
            pending: Shared::default(),
            levels: self.levels.iter().filter(|l| l.until == UNTIL_DUEL).cloned().collect(),
            negated: self.negated.iter().filter(|n| n.until == UNTIL_DUEL).cloned().collect(),
            priority: None,
            passes: 0,
            resolving: false,
            ..self
        }
    }

    /// `moved(uid, to)`: a new instance from now on; back in the hand, the Deck or the Extra Deck, no longer properly
    /// summoned.
    #[must_use]
    pub fn moved(&self, uid: i32, to: Option<&Place>) -> Self {
        let mut next = self.clone();
        next.move_card(uid, to);
        next
    }

    /// [`FxState::moved`], in place.
    pub fn move_card(&mut self, uid: i32, to: Option<&Place>) {
        let hidden =
            matches!(to, Some(Place::Pile(p)) if matches!(p.kind, PileKind::Hand | PileKind::Deck | PileKind::Extra));
        let life = self.life(uid);
        self.lives.insert(uid, life.wrapping_add(1));
        if (hidden || matches!(to, None | Some(Place::Void))) && self.proper.contains(&uid) {
            self.proper.remove(&uid);
        }
    }
}

/// `FxTable`: the engine's view of a duel at one moment: the table, what the engine folds beside it, the scripts it
/// plays by and the pool's facts.
#[derive(Debug, Clone)]
pub struct FxTable {
    /// `state`.
    pub state: Rc<DuelState>,
    /// `fx`.
    pub fx: Rc<FxState>,
    /// `book`.
    pub book: Rc<ScriptBook>,
    /// `facts`.
    pub facts: Rc<FxFacts>,
    /// `seed`: the duel's seed.
    pub seed: i64,
}

impl FxTable {
    /// `MOST_LEVEL`: the highest Level a change can make.
    pub const MOST_LEVEL: i32 = 99;

    /// The same table with `fx`.
    #[must_use]
    pub fn with_fx(&self, fx: FxState) -> Self {
        Self { fx: Rc::new(fx), ..self.clone() }
    }

    /// `inst(uid)`.
    #[must_use]
    pub fn inst(&self, uid: i32) -> Option<&Rc<CardInst>> {
        self.state.card(uid)
    }

    /// `card(uid)`: a card's printed facts, a token's from what made it, before any Level change.
    #[must_use]
    pub fn card(&self, uid: i32) -> Option<Rc<FxCard>> {
        let p = self.state.cards.position(uid)?;
        let c = self.state.cards.card_at(p);
        if !c.token
            && let Some(printed) = self.printed()
        {
            return printed.at(p).card.clone();
        }
        let made = if c.token && !self.fx.tokens.is_empty() { self.fx.tokens.get(&uid).cloned() } else { None };
        made.or_else(|| self.facts.of_inst(c))
    }

    /// `code(uid)`: a card's canonical passcode.
    #[must_use]
    pub fn code(&self, uid: i32) -> Option<i32> {
        let p = self.state.cards.position(uid)?;
        let c = self.state.cards.card_at(p);
        if c.token && c.code == 0 {
            return None;
        }
        Some(self.canonical_at(p))
    }

    /// `book.canonical(code)` of the card at a position among the table's cards.
    pub(crate) fn canonical_at(&self, p: usize) -> i32 {
        self.printed()
            .map_or_else(|| self.book.canonical(self.state.cards.card_at(p).code), |printed| printed.at(p).code)
    }

    /// The table's cards as they are printed, by its book and facts.
    fn printed(&self) -> Option<&Printed> {
        self.state.cards.printed(&self.book, &self.facts)
    }

    /// `script(uid)`: the card's script, by any printing.
    #[must_use]
    pub fn script(&self, uid: i32) -> Option<&CardScript> {
        let p = self.state.cards.position(uid)?;
        let c = self.state.cards.card_at(p);
        if c.token && c.code == 0 {
            return None;
        }
        match self.printed() {
            Some(printed) => printed.at(p).script.map(|i| self.book.script_at(i)),
            None => self.book.script(c.code),
        }
    }

    /// `level(uid)`: its printed Level with every change still in effect on this instance applied, in order.
    #[must_use]
    pub fn level(&self, uid: i32) -> Option<i32> {
        let mut level = i64::from(self.card(uid)?.level?);
        let life = self.fx.life(uid);
        for ch in &self.fx.levels {
            if ch.uid != uid || ch.life != life {
                continue;
            }
            if let Some(to) = ch.to {
                level = i64::from(to);
            }
            if let Some(by) = ch.by {
                level += i64::from(by);
            }
        }
        // In Long and clamped, so a change past any Level never wraps round.
        Some(i32::try_from(level.clamp(1, i64::from(Self::MOST_LEVEL))).expect("clamped"))
    }

    /// `negated(uid)`: its effects negated now, face-up on the field, still the instance that was negated.
    #[must_use]
    pub fn negated(&self, uid: i32) -> bool {
        let n = &self.fx.negated;
        if n.is_empty() {
            return false;
        }
        let life = self.fx.life(uid);
        if !n.iter().any(|x| x.uid == uid && x.life == life) {
            return false;
        }
        matches!(self.state.place_of(uid), Some(Place::Zone(_))) && self.state.card(uid).is_some_and(|c| c.face_up())
    }

    /// `current()`: the same table with its state for the table's turn.
    #[must_use]
    pub fn current(&self) -> Self {
        if self.fx.turn == self.state.turn { self.clone() } else { self.with_fx(self.fx.for_turn(self.state.turn)) }
    }
}
