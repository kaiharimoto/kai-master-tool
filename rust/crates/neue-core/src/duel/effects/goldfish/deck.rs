//! `core/duel/effects/goldfish/GoldfishDeck.kt`'s `GoldfishDeck` and `GoldfishReduce`: a deck as the goldfish deals
//! it, and what the scripts in play and the target let a search skip. The Mapper builds `GoldfishReduce` with no target
//! (an `EndBoard` without conditions).
//!
//! Parity lanes: `goldfish-run`, `mapper-run`, `mapper-compare`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::duel::effects::card_script::{
    Area, CardFrame, CardScript, Cond, Event, Filter, Num, Op, Pick, Proc, Rel, Spot,
};
use crate::duel::effects::fx_facts::FxCard;
use crate::duel::effects::fx_filters::{self, FxScope};
use crate::duel::effects::fx_state::{FxState, FxTable};
use crate::duel::effects::fx_walk;
use crate::duel::state::DuelState;

use super::end_board::{self, BoardCond};
use super::kit::{BLANK, GoldfishKit};

/// `GoldfishDeck`: a Main Deck in the order listed and an Extra Deck, by passcode.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GoldfishDeck {
    /// `main`.
    pub main: Vec<i32>,
    /// `extra`.
    pub extra: Vec<i32>,
    /// `id`.
    pub id: Option<String>,
    /// `fingerprint`: the deck's print, given.
    pub fingerprint: String,
    /// `name`.
    pub name: String,
    /// `also`: earlier prints of the same deck, never stale.
    pub also: Vec<String>,
    /// `keyAs`: a variant's Main Deck keyed as another's, entry for entry; none for a deck as it is.
    pub key_as: Option<Vec<i32>>,
}

impl GoldfishDeck {
    /// `GoldfishDeck(main, extra)`.
    #[must_use]
    pub fn new(main: Vec<i32>, extra: Vec<i32>) -> Self {
        Self { main, extra, ..Self::default() }
    }
}

/// `GoldfishReduce(kit, deck, target)`: the deck's blanks, whether the Deck's order is read and zones matter.
pub struct GoldfishReduce<'k> {
    kit: &'k GoldfishKit,
    deck: GoldfishDeck,
    looks: Vec<Filter>,
    /// `named`: the filters the target judges cards by.
    named: Vec<Filter>,
    table: FxTable,
    blanks: RefCell<Option<HashMap<i32, bool>>>,
    /// `orderFree`: no script in play draws, mills from the top or waits for a draw.
    pub order_free: bool,
    /// `zonesMatter`: a Link Monster in the deck.
    pub zones_matter: bool,
    /// `endTriggers`: an effect in play triggers in the End Phase.
    pub end_triggers: bool,
}

impl<'k> GoldfishReduce<'k> {
    /// `GoldfishReduce(kit, deck, EndBoard(id, name, ""))`.
    #[must_use]
    pub fn new(kit: &'k GoldfishKit, deck: &GoldfishDeck) -> Self {
        Self::toward(kit, deck, &[])
    }

    /// `GoldfishReduce(kit, deck, target)`, of the target's conditions: no card one of them could count is a blank.
    #[must_use]
    pub fn toward(kit: &'k GoldfishKit, deck: &GoldfishDeck, target: &[BoardCond]) -> Self {
        let mut codes: Vec<i32> = Vec::new();
        for c in deck.main.iter().chain(deck.extra.iter()).map(|c| kit.canonical(*c)) {
            if !codes.contains(&c) {
                codes.push(c);
            }
        }
        let in_play: Vec<&CardScript> = codes.iter().filter_map(|c| kit.book.script(*c)).collect();
        let order_free = !in_play.iter().any(|s| {
            s.effects.iter().any(|e| {
                e.trigger.as_ref().is_some_and(|t| t.on.event == Event::Drawn)
                    || fx_walk::effect_steps(e).iter().any(|st| matches!(st.op, Op::Draw(_)) || picks(&st.op).iter().any(|p| p.top))
            }) || s.summon.as_ref().is_some_and(|sm| {
                sm.procs.iter().any(|p| {
                    matches!(p, Proc::Inherent(i) if fx_walk::steps(&i.cost).iter().any(|st| matches!(st.op, Op::Draw(_)) || picks(&st.op).iter().any(|p| p.top)))
                })
            })
        });
        let end_triggers = in_play
            .iter()
            .any(|s| s.effects.iter().any(|e| e.trigger.as_ref().is_some_and(|t| t.on.event == Event::EndPhase)));
        let mut seen: Vec<i32> = Vec::new();
        let zones_matter = deck.main.iter().chain(deck.extra.iter()).any(|c| {
            if seen.contains(c) {
                return false;
            }
            seen.push(*c);
            kit.facts.get(*c).is_some_and(|f| f.frames.contains(&CardFrame::Link))
        });
        let mut looks: Vec<Filter> = Vec::new();
        for s in &in_play {
            for e in &s.effects {
                for p in &e.targets {
                    if hand_or_deck(&p.from) {
                        looks.push(p.where_.clone());
                    }
                }
                for st in fx_walk::effect_steps(e) {
                    looks.extend(filters_of(&st.op));
                }
                if let Some(c) = &e.condition {
                    looks.extend(cond_filters(c));
                }
            }
            if let Some(sm) = &s.summon {
                for p in &sm.procs {
                    if let Proc::Inherent(i) = p {
                        for st in fx_walk::steps(&i.cost) {
                            looks.extend(filters_of(&st.op));
                        }
                        if let Some(c) = &i.condition {
                            looks.extend(cond_filters(c));
                        }
                    }
                }
            }
        }
        let table = FxTable {
            state: Rc::new(DuelState::default()),
            fx: Rc::new(FxState::default()),
            book: kit.book.clone(),
            facts: kit.facts.clone(),
            seed: 0,
        };
        let named = target.iter().flat_map(end_board::filters).cloned().collect();
        let (deck, blanks) = (deck.clone(), RefCell::new(None));
        Self { kit, deck, looks, named, table, blanks, order_free, zones_matter, end_triggers }
    }

    fn work(&self, c: i32) -> bool {
        if c == BLANK {
            return true;
        }
        if self.kit.known(c) {
            return false;
        }
        let Some(facts) = self.kit.facts.get(c) else { return false };
        let scope = FxScope::new(&self.table, 0, None);
        !self.looks.iter().chain(&self.named).any(|f| could_match(f, &facts, &scope))
    }

    /// `blank(code)`: whether `code` is a blank, a card no effect in play could pick and no target names.
    #[must_use]
    pub fn blank(&self, code: i32) -> bool {
        let c = self.kit.canonical(code);
        if self.blanks.borrow().is_none() {
            let mut out: HashMap<i32, bool> = HashMap::new();
            for d in self.deck.main.iter().chain(self.deck.extra.iter()).map(|d| self.kit.canonical(*d)) {
                out.entry(d).or_insert_with(|| self.work(d));
            }
            *self.blanks.borrow_mut() = Some(out);
        }
        let known = self.blanks.borrow().as_ref().and_then(|b| b.get(&c).copied());
        known.unwrap_or_else(|| self.work(c))
    }

    /// `reduce(hand)`: `hand`'s engine part, its cards that are not blanks, canonical and sorted.
    #[must_use]
    pub fn reduce(&self, hand: &[i32]) -> Vec<i32> {
        let mut out: Vec<i32> = hand.iter().map(|c| self.kit.canonical(*c)).filter(|c| !self.blank(*c)).collect();
        out.sort_unstable();
        out
    }
}

fn hand_or_deck(from: &[Spot]) -> bool {
    from.iter().any(|s| (s.rel == Rel::You || s.rel == Rel::Any) && (s.area == Area::Hand || s.area == Area::Deck))
}

/// The pick an operation makes, if it makes one.
pub(crate) fn picks(op: &Op) -> Vec<&Pick> {
    match op {
        Op::Move(o) => vec![&o.pick],
        Op::Add(o) | Op::Send(o) | Op::Discard(o) | Op::Destroy(o) | Op::Tribute(o) | Op::Reveal(o) => vec![&o.pick],
        Op::Banish(o) => vec![&o.pick],
        Op::Return(o) => vec![&o.pick],
        Op::SpecialSummon(o) => vec![&o.pick],
        Op::Attach(o) => vec![&o.pick],
        Op::Counter(o) => vec![&o.pick],
        Op::ChangeLevel(o) => vec![&o.pick],
        Op::NegateEffects(o) => vec![&o.pick],
        _ => Vec::new(),
    }
}

fn filters_of(op: &Op) -> Vec<Filter> {
    let mut out: Vec<Filter> =
        picks(op).into_iter().filter(|p| hand_or_deck(&p.from)).map(|p| p.where_.clone()).collect();
    match op {
        Op::If(o) => out.extend(cond_filters(&o.cond)),
        Op::Lp(o) => out.extend(num_filters(&o.delta)),
        Op::PayLp(o) => out.extend(num_filters(&o.n)),
        Op::ChangeLevel(o) => {
            if let Some(n) = &o.to {
                out.extend(num_filters(n));
            }
            if let Some(n) = &o.by {
                out.extend(num_filters(n));
            }
        }
        _ => {}
    }
    out
}

fn num_filters(n: &Num) -> Vec<Filter> {
    match n {
        Num::Count(c) if hand_or_deck(&c.from) => vec![c.where_.clone()],
        _ => Vec::new(),
    }
}

fn cond_filters(c: &Cond) -> Vec<Filter> {
    match c {
        Cond::Count(o) => {
            let mut out = if hand_or_deck(&o.from) { vec![o.where_.clone()] } else { Vec::new() };
            out.extend(num_filters(&o.n));
            out
        }
        Cond::Controls(o) => num_filters(&o.n),
        Cond::Compare(o) => {
            let mut out = num_filters(&o.left);
            out.extend(num_filters(&o.right));
            out
        }
        Cond::Lp(o) => num_filters(&o.n),
        Cond::All(o) => o.all.iter().flat_map(cond_filters).collect(),
        Cond::AnyOf(o) => o.any.iter().flat_map(cond_filters).collect(),
        Cond::Not(o) => cond_filters(&o.not),
        _ => Vec::new(),
    }
}

/// Whether `f` could match a card with the printed `facts`: what a name alone cannot settle is taken to match.
fn could_match(f: &Filter, facts: &FxCard, scope: &FxScope) -> bool {
    match f {
        Filter::All(a) => a.all.iter().all(|x| could_match(x, facts, scope)),
        Filter::AnyOf(a) => a.any.iter().any(|x| could_match(x, facts, scope)),
        Filter::Not(n) => {
            if certain(&n.not) {
                !fx_filters::printed(&n.not, facts, None, scope)
            } else {
                true
            }
        }
        Filter::Itself => false,
        _ => {
            if certain(f) {
                fx_filters::printed(f, facts, None, scope)
            } else {
                true
            }
        }
    }
}

/// A filter judged off the printed card alone.
fn certain(f: &Filter) -> bool {
    match f {
        Filter::All(a) => a.all.iter().all(certain),
        Filter::AnyOf(a) => a.any.iter().all(certain),
        Filter::Not(n) => certain(&n.not),
        Filter::Itself
        | Filter::NotSelf
        | Filter::Same(_)
        | Filter::Lowest(_)
        | Filter::Highest(_)
        | Filter::Declared(_)
        | Filter::Unknown(_)
        | Filter::FaceUp
        | Filter::FaceDown
        | Filter::Controller(_) => false,
        _ => true,
    }
}
