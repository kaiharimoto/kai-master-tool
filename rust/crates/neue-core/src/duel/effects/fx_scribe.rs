//! `core/duel/effects/FxScribe.kt`, borrowed whole though the brief left it out: the chain, the steps and a summon's
//! triggers all make their actions through it. The engine at work on one move: the table as it goes, the tagged
//! actions so far and the events they were. Every action is applied by the physics as it is made, and its state is the
//! fold of its tagged entry, so what the engine knows is exactly what its log says. Chance is stamped as the log will
//! stamp it.
//!
//! Also here, as in Kotlin's file: the engine's facts read as the duel's catalog ([`FactsCatalog`]), what the chain's
//! verbs read.
//!
//! A refusal by the physics is a refusal in words; a throw by the physics, which a correct engine never meets, is a
//! panic here, as it is an exception out of Kotlin's engine.
//!
//! Parity lane: `fx-moves`.

use crate::duel::action::{self, DuelAction};
use crate::duel::log::DuelEntry;
use crate::duel::rules::{self, DuelRandom, Outcome};
use crate::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};

use super::card_script::{CardFrame, CardType, FxTag};
use super::fx_engine::{Chooser, Decision, Done, FxPlay, legal};
use super::fx_facts::FxFacts;
use super::fx_fold;
use super::fx_state::{FxEvent, FxTable};

/// `FxStop`: why a use stopped part-way: a rule refused it, in words, or the chooser cancelled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FxStop {
    /// `cancel()`.
    Cancel,
    /// `refuse(why)`.
    Refuse(String),
}

impl FxStop {
    pub(crate) fn refuse(why: impl Into<String>) -> Self {
        Self::Refuse(why.into())
    }

    /// The play it comes to.
    pub(crate) fn play(self) -> FxPlay {
        match self {
            Self::Cancel => FxPlay::Cancelled,
            Self::Refuse(why) => FxPlay::Refused(why),
        }
    }
}

/// `MOST_ACTIONS`: the most actions one move makes.
pub const MOST_ACTIONS: usize = 1000;

/// `FxScribe`.
pub(crate) struct FxScribe<'c> {
    pub t: FxTable,
    chooser: &'c mut dyn Chooser,
    pub by: Option<i32>,
    pub actions: Vec<DuelAction>,
    pub tags: Vec<FxTag>,
    pub events: Vec<FxEvent>,
}

impl<'c> FxScribe<'c> {
    pub(crate) fn new(start: FxTable, chooser: &'c mut dyn Chooser, by: Option<i32>) -> Self {
        Self {
            t: start,
            chooser,
            by,
            // Most moves make a few actions.
            actions: Vec::with_capacity(4),
            tags: Vec::with_capacity(4),
            events: Vec::with_capacity(4),
        }
    }

    /// `emit(action, tag)`: refused, with the table's words, when the table cannot hold it.
    pub(crate) fn emit(&mut self, action: DuelAction, tag: FxTag) -> Result<(), FxStop> {
        if self.actions.len() >= MOST_ACTIONS {
            return Err(FxStop::refuse(format!("The engine stops at {MOST_ACTIONS} actions in one move.")));
        }
        let a = self.stamp(action);
        let before = self.t.state.clone();
        let after =
            match rules::apply(&before, &a, self.by).expect("the physics throws only on a table no engine makes") {
                Outcome::Ok(next) => next,
                Outcome::Refused(reason) => return Err(FxStop::refuse(format!("The table refused it: {reason}"))),
            };
        let entry = DuelEntry { i: 0, at: 0, seat: self.by, group: 0, action: a, by: None, fx: Some(tag) };
        let r = fx_fold::read(&self.t.fx, &before, &entry, &after, &self.t.book, &self.t.facts);
        self.t.state = after;
        self.t.fx = std::rc::Rc::new(r.fx);
        self.actions.push(entry.action);
        self.tags.extend(entry.fx);
        self.events.extend(r.events);
        Ok(())
    }

    /// What `a` leaves to chance, or to a number, written in as the log will write it.
    fn stamp(&self, a: DuelAction) -> DuelAction {
        match a {
            DuelAction::Shuffle(_) => DuelRandom::stamp(&a, &mut DuelRandom::for_roll(self.t.seed, self.t.fx.rolls)),
            DuelAction::Token(tk) if tk.uid.is_none() => {
                DuelAction::Token(action::Token { uid: Some(self.t.state.next_uid), ..tk })
            }
            DuelAction::Lock(l) if l.id.is_none() => {
                let held = self.t.state.locks.iter().map(|k| k.id).max().unwrap_or(0);
                DuelAction::Lock(action::Lock { id: Some(self.t.state.last_lock.max(held).wrapping_add(1)), ..l })
            }
            other => other,
        }
    }

    /// `ask(d)`: without asking when it has one legal answer, else by the chooser; an answer out of bounds cancels
    /// the whole use.
    pub(crate) fn ask(&mut self, d: &Decision) -> Result<Vec<i32>, FxStop> {
        if let Some(only) = single(d) {
            self.chooser.told(d, &only);
            return Ok(only);
        }
        let answer = self.chooser.choose(d);
        if !legal(d, &answer) {
            return Err(FxStop::Cancel);
        }
        Ok(answer)
    }

    /// [`Chooser::reads_words`], of who answers this move.
    pub(crate) fn words(&self) -> bool {
        self.chooser.reads_words()
    }

    /// `named(d, fits)`: an open name declaration answered by any card of the pool, accepted when `fits` says it may
    /// be declared; none to answer from the list.
    pub(crate) fn named(&mut self, d: &Decision, fits: impl Fn(i32) -> bool) -> Result<Option<i32>, FxStop> {
        let Some(code) = self.chooser.name(d) else { return Ok(None) };
        if !fits(code) {
            return Err(FxStop::Cancel);
        }
        Ok(Some(code))
    }

    /// `done(prefix)`.
    pub(crate) fn done(self, prefix: Vec<FxEvent>) -> Done {
        let mut events = prefix;
        events.extend(self.events);
        Done {
            actions: self.actions,
            tags: self.tags,
            state: self.t.state,
            fx: std::rc::Rc::unwrap_or_clone(self.t.fx),
            events,
        }
    }

    /// `play(t, chooser, by, body)`: what `body` made on a scribe over `t`, refused in words, or cancelled.
    pub(crate) fn play(
        t: FxTable,
        chooser: &mut dyn Chooser,
        by: Option<i32>,
        body: impl FnOnce(&mut FxScribe) -> Result<(), FxStop>,
    ) -> FxPlay {
        let mut sc = FxScribe::new(t, chooser, by);
        match body(&mut sc) {
            Ok(()) => FxPlay::Done(sc.done(Vec::new())),
            Err(stop) => stop.play(),
        }
    }
}

/// The one legal answer to `d`, or none when there is a choice to make.
fn single(d: &Decision) -> Option<Vec<i32>> {
    let count = |n: usize| i32::try_from(n).expect("a few");
    match d {
        Decision::Declare { among, open, .. } => (!open && among.len() == 1).then(|| vec![0]),
        Decision::Cards(c) => {
            if c.max <= 0 {
                Some(Vec::new())
            } else if c.min == c.max && count(c.among.len()) == c.min {
                Some((0..count(c.among.len())).collect())
            } else {
                None
            }
        }
        Decision::Zone { among, .. } => (among.len() == 1).then(|| vec![0]),
        Decision::Position { among, .. } => (among.len() == 1).then(|| vec![0]),
        Decision::Order { triggers, .. } => (triggers.len() <= 1).then(|| (0..count(triggers.len())).collect()),
        Decision::YesNo { .. } => None,
        Decision::Option { among, .. } => (among.len() == 1).then(|| vec![0]),
    }
}

/// `FxFacts.catalog()`: the duel's catalog as the engine's facts tell it, a card's kind and its Spell or Trap kind.
pub struct FactsCatalog<'a>(pub &'a FxFacts);

impl DuelCatalog for FactsCatalog<'_> {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        let c = self.0.get(code)?;
        let kind = if c.type_ == CardType::Spell && c.is_spell_sub("Field") {
            CardKind::FieldSpell
        } else if c.type_ == CardType::Spell {
            CardKind::Spell
        } else if c.type_ == CardType::Trap {
            CardKind::Trap
        } else if c.frames.contains(&CardFrame::Token) {
            CardKind::Token
        } else if c.extra_deck() {
            CardKind::ExtraMonster
        } else {
            CardKind::Monster
        };
        Some(DuelCardInfo {
            pendulum: c.pendulum(),
            link: c.link.is_some(),
            sub: c.sub.clone(),
            atk: c.atk,
            def: c.def,
            ..DuelCardInfo::new(&c.name, kind)
        })
    }
}
