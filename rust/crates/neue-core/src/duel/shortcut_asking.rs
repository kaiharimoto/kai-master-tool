//! `core/duel/ShortcutAsking.kt`: a Shortcut asked for at the table **by replay**. The use runs with the answers given so
//! far; the first decision they do not reach stops the run, and the window shows it. An answer is added and the use runs
//! again from the start: the engine is deterministic, so every run reaches the same next question. Nothing is committed
//! until a run ends done.
//!
//! Parity lane: `duel-shortcuts`.

use std::collections::VecDeque;
use std::rc::Rc;

use crate::board::board_card::CardPosition;

use super::Thrown;
use super::action::Zone;
use super::effects::fx_engine::{CANCEL, Chooser, Decision};
use super::shortcuts::{ShortcutResult, Shortcuts};
use super::state::DuelState;
use super::text::shortcut_line::{self, AnswerChooser, ShortcutAnswers, ShortcutAsk};
use super::verbs::DuelCatalog;

/// `Given`: one answer the person gave the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Given {
    /// Indexes into the decision's own list.
    Pick(Vec<i32>),
    /// An open name declaration answered with any card of the pool: its passcode.
    Name(i32),
}

/// `ShortcutStep`: what a run with the answers given so far came to.
#[derive(Debug, Clone)]
pub enum ShortcutStep {
    /// The first decision the answers do not reach; the decisions answered on the way; and whether it is the card's own
    /// "which Shortcut", put before the engine runs.
    Asking {
        /// `decision`.
        decision: Box<Decision>,
        /// `asked`.
        asked: Vec<Decision>,
        /// `which`.
        which: bool,
    },
    /// Every choice made.
    Done(Box<ShortcutResult>),
    /// Not legal: the rule that forbids it.
    Refused(String),
    /// Cancelled with nothing asked.
    Cancelled,
}

/// `ReplayChooser`: answers from the list, and stops at the first decision it does not reach.
#[derive(Debug, Clone, Default)]
pub struct ReplayChooser {
    queue: VecDeque<Given>,
    /// `asked`: the decisions answered from the list, in order.
    pub asked: Vec<Decision>,
    /// `question`: the first decision the list did not reach.
    pub question: Option<Decision>,
}

impl ReplayChooser {
    /// `ReplayChooser(given)`.
    #[must_use]
    pub fn new(given: &[Given]) -> Self {
        Self { queue: given.iter().cloned().collect(), ..Self::default() }
    }
}

impl Chooser for ReplayChooser {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        if self.question.is_some() {
            return CANCEL.to_vec();
        }
        let Some(next) = self.queue.pop_front() else {
            self.question = Some(d.clone());
            return CANCEL.to_vec();
        };
        self.asked.push(d.clone());
        match next {
            Given::Pick(answer) => answer,
            // A name given where an index was asked: the window's answers fell out of step; nothing is made.
            Given::Name(_) => CANCEL.to_vec(),
        }
    }

    fn name(&mut self, d: &Decision) -> Option<i32> {
        if !matches!(d, Decision::Declare { open: true, .. }) || self.question.is_some() {
            return None;
        }
        let Some(Given::Name(code)) = self.queue.front() else { return None };
        let code = *code;
        self.queue.pop_front();
        self.asked.push(d.clone());
        Some(code)
    }
}

/// `ShortcutAsking.Placement`: a card placed in this use, not yet committed, and its position once known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Placement {
    pub card: Option<i32>,
    pub zone: Zone,
    pub position: Option<CardPosition>,
}

/// `ShortcutAsking`: what was asked, by which seat, and the answers given so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutAsking {
    /// `ask`.
    pub ask: ShortcutAsk,
    /// `seat`.
    pub seat: i32,
    /// `given`.
    pub given: Vec<Given>,
}

/// The typed answers first, then the window's: names go to whichever has one.
struct Both<'a>(AnswerChooser<'a>);

impl Chooser for Both<'_> {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        self.0.choose(d)
    }

    fn name(&mut self, d: &Decision) -> Option<i32> {
        self.0.name(d).or_else(|| self.0.fallback_name(d))
    }

    fn told(&mut self, d: &Decision, answer: &[i32]) {
        self.0.told(d, answer);
    }
}

impl ShortcutAsking {
    /// `ShortcutAsking(ask, seat)`.
    #[must_use]
    pub fn new(ask: ShortcutAsk, seat: i32) -> Self {
        Self { ask, seat, given: Vec::new() }
    }

    /// `ShortcutAsking.use(uid, seat, effect, answers)`.
    #[must_use]
    pub fn used(uid: i32, seat: i32, effect: Option<&str>, answers: ShortcutAnswers) -> Self {
        Self::new(ShortcutAsk::Use { uid, effect: effect.map(str::to_string), answers }, seat)
    }

    /// `ShortcutAsking.resolve(seat, all)`.
    #[must_use]
    pub fn resolve(seat: i32, all: bool) -> Self {
        Self::new(ShortcutAsk::Resolve { all, answers: ShortcutAnswers::default() }, seat)
    }

    /// `run(shortcuts, s, catalog, secret)`: the next question, the moves to commit, or why not.
    pub fn run(
        &self,
        shortcuts: &Shortcuts,
        s: &Rc<DuelState>,
        catalog: &dyn DuelCatalog,
        secret: i64,
    ) -> Result<ShortcutStep, Thrown> {
        let mut replay = ReplayChooser::new(&self.given);
        let typed = self.ask.answers();
        let r = if typed.is_empty() {
            shortcut_line::run(&self.ask, shortcuts, s, self.seat, catalog, &mut replay)?
        } else {
            let names = shortcuts.names.clone();
            let first = AnswerChooser::new(typed, s, self.seat, catalog, secret, Some(&mut replay), names);
            shortcut_line::run(&self.ask, shortcuts, s, self.seat, catalog, &mut Both(first))?
        };
        Ok(match (replay.question, r.problem.clone()) {
            (Some(q), _) => {
                let which = self.is_which(&q, &replay.asked);
                ShortcutStep::Asking { decision: Box::new(q), asked: replay.asked, which }
            }
            (None, Some(why)) => ShortcutStep::Refused(why),
            (None, None) if r.cancelled => ShortcutStep::Cancelled,
            (None, None) if r.ok() => ShortcutStep::Done(Box::new(r)),
            (None, None) => ShortcutStep::Refused("Nothing to do".to_string()),
        })
    }

    /// `answer(a)`: the person's answer to the question standing.
    #[must_use]
    pub fn answer(&self, a: &[i32]) -> Self {
        self.with(Given::Pick(a.to_vec()))
    }

    /// `named(code)`: an open name declaration answered with a card of the pool.
    #[must_use]
    pub fn named(&self, code: i32) -> Self {
        self.with(Given::Name(code))
    }

    fn with(&self, given: Given) -> Self {
        let mut next = self.clone();
        next.given.push(given);
        next
    }

    /// `back()`: the last answer taken back, or none: the whole use cancelled.
    #[must_use]
    pub fn back(&self) -> Option<Self> {
        let mut next = self.clone();
        next.given.pop().map(|_| next)
    }

    /// `uid`: the card using the effect, when it is a card's use.
    #[must_use]
    pub fn uid(&self) -> Option<i32> {
        match &self.ask {
            ShortcutAsk::Use { uid, .. } => Some(*uid),
            ShortcutAsk::Resolve { .. } => None,
        }
    }

    fn is_which(&self, q: &Decision, asked: &[Decision]) -> bool {
        matches!(q, Decision::Option { effect: None, .. })
            && asked.is_empty()
            && matches!(&self.ask, ShortcutAsk::Use { effect: None, .. })
    }

    /// `placed(asked)`: the cards placed so far in this use, read off the answers given.
    #[must_use]
    pub fn placed(&self, asked: &[Decision]) -> Vec<Placement> {
        let mut out: Vec<Placement> = Vec::new();
        for (d, given) in asked.iter().zip(&self.given) {
            let Given::Pick(answer) = given else { continue };
            let [a] = answer.as_slice() else { continue };
            let Ok(a) = usize::try_from(*a) else { continue };
            match d {
                Decision::Zone { among, card, positions, .. } => {
                    let Some(z) = among.get(a) else { continue };
                    let position = if let [only] = positions.as_slice() { Some(*only) } else { None };
                    out.push(Placement { card: *card, zone: *z, position });
                }
                Decision::Position { card, among, .. } => {
                    let Some(p) = among.get(a) else { continue };
                    if let Some(at) = out.iter_mut().rev().find(|x| x.card == Some(*card)) {
                        at.position = Some(*p);
                    }
                }
                _ => {}
            }
        }
        out
    }
}
