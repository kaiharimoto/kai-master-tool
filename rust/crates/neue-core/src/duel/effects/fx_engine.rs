//! `core/duel/effects/FxEngine.kt`: the engine's two doors, what a seat may start now ([`moves`]) and a move made
//! ([`play`]), and what passes between the engine and whoever answers its choices ([`Decision`], [`Chooser`]).
//!
//! The engine never guesses: every choice with more than one legal answer is put to the chooser, and an answer out of
//! bounds cancels the whole use. It is a referee above the table, every thing it does ordinary `DuelAction`s, and
//! deterministic.
//!
//! Parity lanes: `fx-moves`, `fx-rules`.

use std::rc::Rc;

use crate::board::board_card::{CardPosition, DuelPhase};
use crate::duel::action::{DuelAction, Place, Zone};
use crate::duel::state::DuelState;
use crate::duel::word::Word;

use super::card_script::{DeclareKind, Dest, FxTag, Spot};
use super::fx_chain;
use super::fx_state::{FxEvent, FxState, FxTable, Pending};
use super::fx_summons;

/// `Purpose`: what a card choice is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Purpose {
    Target,
    Cost,
    Summon,
    Add,
    Send,
    Banish,
    Destroy,
    Return,
    Attach,
    Material,
    Tribute,
    Discard,
    Reveal,
    Other,
}

impl Purpose {
    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Target => "TARGET",
            Self::Cost => "COST",
            Self::Summon => "SUMMON",
            Self::Add => "ADD",
            Self::Send => "SEND",
            Self::Banish => "BANISH",
            Self::Destroy => "DESTROY",
            Self::Return => "RETURN",
            Self::Attach => "ATTACH",
            Self::Material => "MATERIAL",
            Self::Tribute => "TRIBUTE",
            Self::Discard => "DISCARD",
            Self::Reveal => "REVEAL",
            Self::Other => "OTHER",
        }
    }
}

/// `StepKind`: which part of an effect a card choice belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum StepKind {
    Cost,
    Target,
    Does,
}

impl StepKind {
    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Cost => "COST",
            Self::Target => "TARGET",
            Self::Does => "DOES",
        }
    }
}

/// `FxSource`: the effect a decision is for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct FxSource {
    pub uid: i32,
    pub effect: Word,
    pub label: Word,
}

/// `Landing`: where a step takes the cards it picks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Landing {
    pub dest: Dest,
    pub seat: i32,
    pub positions: Vec<CardPosition>,
}

/// `Decision.Cards`.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Cards {
    pub why: String,
    pub among: Vec<i32>,
    pub min: i32,
    pub max: i32,
    pub purpose: Purpose,
    pub to: Option<Landing>,
    pub from: Vec<Option<Place>>,
    pub effect: Option<FxSource>,
    pub step: Option<String>,
    pub hidden: bool,
    pub looked: Vec<Spot>,
    pub by: Option<i32>,
    pub refused: Vec<(i32, String)>,
    pub step_kind: Option<StepKind>,
}

impl Cards {
    /// `Decision.Cards(why, among, min, max)` with every other field at its default.
    #[must_use]
    pub fn new(why: &str, among: Vec<i32>, min: i32, max: i32) -> Self {
        Self {
            why: why.to_string(),
            among,
            min,
            max,
            purpose: Purpose::Other,
            to: None,
            from: Vec::new(),
            effect: None,
            step: None,
            hidden: false,
            looked: Vec::new(),
            by: None,
            refused: Vec::new(),
            step_kind: None,
        }
    }
}

/// `Decision`: a choice the engine puts to a [`Chooser`]. Every answer is a list of indexes into the decision's own
/// list; a yes or no is `[1]` or `[0]`.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub enum Decision {
    Cards(Cards),
    Zone {
        among: Vec<Zone>,
        card: Option<i32>,
        positions: Vec<CardPosition>,
        effect: Option<FxSource>,
        closed: Vec<(Zone, String)>,
    },
    Position {
        card: i32,
        among: Vec<CardPosition>,
        effect: Option<FxSource>,
    },
    Order {
        triggers: Vec<Pending>,
        labels: Vec<String>,
        by: Option<i32>,
    },
    YesNo {
        why: String,
        effect: Option<FxSource>,
        by: Option<i32>,
    },
    Option {
        among: Vec<String>,
        effect: Option<FxSource>,
        /// The seat its text names, where that is not its user (B57).
        by: Option<i32>,
    },
    Declare {
        kind: DeclareKind,
        among: Vec<String>,
        effect: Option<FxSource>,
        open: bool,
    },
}

/// `Chooser`: answers a [`Decision`].
pub trait Chooser {
    /// `choose(d)`.
    fn choose(&mut self, d: &Decision) -> Vec<i32>;

    /// `name(d)`: an open name declaration answered by any card of the pool, or none to answer from its list.
    fn name(&mut self, _d: &Decision) -> Option<i32> {
        None
    }

    /// `told(d, answer)`: `d` was settled without asking, it had one legal answer.
    fn told(&mut self, _d: &Decision, _answer: &[i32]) {}

    /// Not Kotlin's: whether it reads what a decision says beside its choice, which is all a person's window shows: why it
    /// is asked, the step it is, where its cards stand and whether they are hidden, and what is refused or closed and why.
    /// A search answers by the cards, zones and seats alone, so for it the engine leaves these empty.
    fn reads_words(&self) -> bool {
        true
    }
}

/// `Chooser.CANCEL`: the answer that cancels the whole use.
pub const CANCEL: [i32; 1] = [-1];

/// `Chooser.FIRST`: every decision answered with its first legal answer.
#[derive(Debug, Clone, Copy, Default)]
pub struct First;

impl Chooser for First {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        let none_or_first = |n: usize| if n == 0 { CANCEL.to_vec() } else { vec![0] };
        match d {
            Decision::Cards(c) => (0..c.min.min(count(c.among.len()))).collect(),
            Decision::Zone { among, .. } => none_or_first(among.len()),
            Decision::Position { among, .. } => none_or_first(among.len()),
            Decision::Order { triggers, .. } => (0..count(triggers.len())).collect(),
            Decision::YesNo { .. } => vec![1],
            Decision::Option { among, .. } | Decision::Declare { among, .. } => none_or_first(among.len()),
        }
    }
}

fn count(n: usize) -> i32 {
    i32::try_from(n).expect("a list the size of an Int")
}

/// `Chooser.legal(d, answer)`: whether `answer` is a legal one for `d`.
#[must_use]
pub fn legal(d: &Decision, answer: &[i32]) -> bool {
    if answer.iter().any(|a| *a < 0) {
        return false;
    }
    let mut distinct: Vec<i32> = Vec::new();
    for a in answer {
        if !distinct.contains(a) {
            distinct.push(*a);
        }
    }
    if distinct.len() != answer.len() {
        return false;
    }
    let one_below = |n: usize| answer.len() == 1 && answer[0] < count(n);
    match d {
        Decision::Cards(c) => {
            let n = count(answer.len());
            (c.min..=c.max).contains(&n) && answer.iter().all(|a| *a < count(c.among.len()))
        }
        Decision::Zone { among, .. } => one_below(among.len()),
        Decision::Position { among, .. } => one_below(among.len()),
        Decision::Order { triggers, .. } => {
            let mut sorted = answer.to_vec();
            sorted.sort_unstable();
            sorted == (0..count(triggers.len())).collect::<Vec<_>>()
        }
        Decision::YesNo { .. } => answer.len() == 1 && (0..=1).contains(&answer[0]),
        Decision::Option { among, .. } | Decision::Declare { among, .. } => one_below(among.len()),
    }
}

/// `FxMove`: something a seat may start now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FxMove {
    /// `Activate`: an effect activated, or a trigger put on the chain.
    Activate {
        /// `uid`.
        uid: i32,
        /// `effect`.
        effect: Word,
    },
    /// `NormalSummon`: a Normal Summon, or a Set when `set`, from the hand.
    NormalSummon {
        /// `uid`.
        uid: i32,
        /// `set`.
        set: bool,
    },
    /// `Procedure`: a summoning procedure, an index into its `SummonRule.procs`.
    Procedure {
        /// `uid`.
        uid: i32,
        /// `proc`.
        proc: i32,
    },
    /// `Phase`: on to a phase, forward only.
    Phase(DuelPhase),
    /// `Pass`.
    Pass,
    /// `Resolve`.
    Resolve,
}

/// `FxPlay.Done`: the tagged actions to commit and the table and engine state after them.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct Done {
    pub actions: Vec<DuelAction>,
    pub tags: Vec<FxTag>,
    pub state: Rc<DuelState>,
    pub fx: FxState,
    pub events: Vec<FxEvent>,
}

/// `FxPlay`: what making an [`FxMove`] came to.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // Kotlin's sealed result, made once a move: a box would buy nothing.
pub enum FxPlay {
    /// `Done`.
    Done(Done),
    /// `Refused`: not legal now, and the rule that forbids it.
    Refused(String),
    /// `Cancelled`: the chooser cancelled, nothing is committed.
    Cancelled,
}

/// `moves(t, seat)`: everything `seat` may start now: summons, procedures and phases, then activations, a pass or a
/// resolution.
#[must_use]
pub fn moves(t: &FxTable, seat: i32) -> Vec<FxMove> {
    let now = t.current();
    let mut out = fx_summons::moves(&now, seat);
    out.extend(fx_chain::moves(&now, seat));
    out
}

/// `play(t, seat, move, chooser)`: the move made.
pub fn play(t: &FxTable, seat: i32, m: &FxMove, chooser: &mut dyn Chooser) -> FxPlay {
    let now = t.current();
    match m {
        FxMove::NormalSummon { .. } | FxMove::Procedure { .. } | FxMove::Phase(_) => {
            match fx_summons::play(&now, seat, m, chooser) {
                FxPlay::Done(p) => fx_chain::after(&now, seat, p, chooser),
                other => other,
            }
        }
        FxMove::Activate { .. } | FxMove::Pass | FxMove::Resolve => fx_chain::play(&now, seat, m, chooser),
    }
}

/// `refusal(t, seat, uid, effect)`: why `seat` may not activate the effect now, in words.
#[must_use]
pub fn refusal(t: &FxTable, seat: i32, uid: i32, effect: &str) -> Option<String> {
    fx_chain::refusal(t, seat, uid, effect)
}

/// `next(t)`: who moves next.
#[must_use]
pub fn next(t: &FxTable) -> i32 {
    fx_chain::next(&t.current())
}

/// `stillLegal(d, picked)`: the candidates that may still be picked once `picked` are.
#[must_use]
pub fn still_legal(d: &Cards, picked: &[i32]) -> Vec<i32> {
    let mut chosen: Vec<i32> = Vec::new();
    for p in picked {
        if (0..count(d.among.len())).contains(p) && !chosen.contains(p) {
            chosen.push(*p);
        }
    }
    if count(chosen.len()) >= d.max {
        return Vec::new();
    }
    (0..count(d.among.len())).filter(|i| !chosen.contains(i)).collect()
}
