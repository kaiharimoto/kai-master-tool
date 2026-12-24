//! `core/duel/dice/DiceRuns.kt` and `Toss.kt`'s `TossRuns`: a throw played out once and kept. The table asks for the same
//! run on every frame of it, and the physics is plain maths, so a run kept is the run that would have been made.
//!
//! Kotlin keeps them for the whole app; here whoever draws the table holds its own.
//!
//! Parity lane: `duel-toss`.

use std::rc::Rc;

use super::sim::{self, Run, Shape};
use super::throw::DiceThrow;
use super::toss::Toss;

/// `DiceRuns.KEEP`: both seats' throws of this round and the round before.
pub const DICE_KEPT: usize = 4;
/// `TossRuns.KEEP`.
pub const TOSSES_KEPT: usize = 6;

/// The last few throws played out, the latest asked for the first time in front.
#[derive(Debug, Clone)]
struct Kept<K> {
    runs: Vec<(K, Rc<Run>)>,
    most: usize,
    simulated: usize,
}

impl<K: PartialEq + Clone> Kept<K> {
    fn new(most: usize) -> Self {
        Self { runs: Vec::with_capacity(most), most, simulated: 0 }
    }

    fn of(&mut self, key: &K, play: impl FnOnce() -> Run) -> Rc<Run> {
        if let Some((_, run)) = self.runs.iter().find(|(k, _)| k == key) {
            return run.clone();
        }
        let run = Rc::new(play());
        self.simulated += 1;
        self.runs.insert(0, (key.clone(), run.clone()));
        self.runs.truncate(self.most);
        run
    }
}

/// `DiceRuns`: the opening roll's throws, played out.
#[derive(Debug, Clone)]
pub struct DiceRuns(Kept<DiceThrow>);

impl Default for DiceRuns {
    fn default() -> Self {
        Self(Kept::new(DICE_KEPT))
    }
}

impl DiceRuns {
    /// `of(toss)`: the throw played out to rest, made once.
    pub fn of(&mut self, toss: &DiceThrow) -> Rc<Run> {
        self.0.of(toss, || sim::run_throw(toss))
    }

    /// `simulated`: how many throws were played out here, all told.
    #[must_use]
    pub fn simulated(&self) -> usize {
        self.0.simulated
    }
}

/// `TossRuns`: the table's own die and coin, played out.
#[derive(Debug, Clone)]
pub struct TossRuns(Kept<(Shape, Toss)>);

impl Default for TossRuns {
    fn default() -> Self {
        Self(Kept::new(TOSSES_KEPT))
    }
}

impl TossRuns {
    /// `of(shape, toss)`: the throw played out to rest, made once.
    pub fn of(&mut self, shape: Shape, toss: &Toss) -> Rc<Run> {
        self.0.of(&(shape, *toss), || sim::run(shape, &toss.start, toss.far()))
    }

    /// How many throws were played out here, all told.
    #[must_use]
    pub fn simulated(&self) -> usize {
        self.0.simulated
    }
}
