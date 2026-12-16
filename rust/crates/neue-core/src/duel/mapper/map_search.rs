//! `core/duel/mapper/MapSearch.kt`'s `MovePrior`, the order a search tries moves in, and the one number of the map's
//! the turn's search reads (`SET_CHOICES`). The map itself is R4.4.
//!
//! **A prior may only reorder.** Only the hand-written order, `MovePrior.NONE`, is here: the playbook's order
//! (`PlaybookOrder`) reads Ai's data, which is R6, and `MovePrior.ahead` joins it to another. So [`MovePrior`] is the
//! seam a later stage fills, and [`none`] is every prior a search of this stage is given.
//!
//! Parity lane: `search-turn`.

use std::rc::Rc;

use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::fx_state::FxTable;

/// `MapSearch.SET_CHOICES`: ways of Setting before the End Phase tried from one table; past it a search is incomplete.
pub const SET_CHOICES: usize = 16;

/// `MovePrior`: `moves` (seat `seat`'s on `t`) in the order to try them, the same moves, every one.
pub trait MovePrior {
    /// `order(t, seat, moves, step)`, `step` the search's depth.
    fn order(&self, t: &FxTable, seat: i32, moves: &[FxMove], step: i32) -> Vec<FxMove>;

    /// `at(root, seat)`: the prior for one search from `root`.
    fn at(self: Rc<Self>, root: &FxTable, seat: i32) -> Rc<dyn MovePrior>;

    /// Whether this is `MovePrior.NONE`, which a search tells apart by identity.
    fn none(&self) -> bool {
        false
    }
}

/// `MovePrior.NONE`: the hand-written order, the moves as the engine lists them.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoPrior;

impl MovePrior for NoPrior {
    fn order(&self, _: &FxTable, _: i32, moves: &[FxMove], _: i32) -> Vec<FxMove> {
        moves.to_vec()
    }

    fn at(self: Rc<Self>, _: &FxTable, _: i32) -> Rc<dyn MovePrior> {
        self
    }

    fn none(&self) -> bool {
        true
    }
}

/// `MovePrior.NONE`.
#[must_use]
pub fn none() -> Rc<dyn MovePrior> {
    Rc::new(NoPrior)
}
