//! `core/duel/search/TurnValue.kt`: what a turn's end is worth to the seat that played it, a won game above anything,
//! else a weighted sum of what the table measures. The sum is plain arithmetic in Kotlin's order, so it is the same
//! double here, bit for bit.
//!
//! Parity lane: `search-value`.

use crate::duel::effects::fx_state::FxTable;
use crate::duel::mapper::board_read::{self, BoardTraits};
use crate::duel::state::START_LP;
use crate::kotlinx_class;

use super::battle_plan;

kotlinx_class! {
    /// `ValueWeights`: a player's weights, not a ranking of boards.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct ValueWeights {
        /// `version`.
        "version" => pub version: i32 = 0,
        /// `interruptions`.
        "interruptions" => pub interruptions: f64 = 3.0,
        /// `negates`.
        "negates" => pub negates: f64 = 1.0,
        /// `bodies`.
        "bodies" => pub bodies: f64 = 1.0,
        /// `set`.
        "set" => pub set: f64 = 0.5,
        /// `hand`.
        "hand" => pub hand: f64 = 0.5,
        /// `handTraps`.
        "handTraps" => pub hand_traps: f64 = 1.0,
        /// `damage`.
        "damage" => pub damage: f64 = 1.0,
        /// `taken`.
        "taken" => pub taken: f64 = 0.5,
        /// `theirBodies`.
        "theirBodies" => pub their_bodies: f64 = 1.5,
        /// `theirInterruptions`.
        "theirInterruptions" => pub their_interruptions: f64 = 3.0,
    }
}

impl Default for ValueWeights {
    fn default() -> Self {
        Self {
            version: 0,
            interruptions: 3.0,
            negates: 1.0,
            bodies: 1.0,
            set: 0.5,
            hand: 0.5,
            hand_traps: 1.0,
            damage: 1.0,
            taken: 0.5,
            their_bodies: 1.5,
            their_interruptions: 3.0,
        }
    }
}

/// `TurnValue.Parts`: the seat's board, theirs, and the life points.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct Parts {
    pub mine: BoardTraits,
    pub their_bodies: i32,
    pub their_interruptions: i32,
    pub dealt: i32,
    pub taken: i32,
    pub won: bool,
    pub lost: bool,
}

/// `TurnValue(weights)`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TurnValue {
    /// `weights`.
    pub weights: ValueWeights,
}

/// The most cards a hand holds as its player's turn ends; the rest are discarded in its End Phase.
pub(crate) const HAND: i32 = 6;

/// `TurnValue.WIN`: a won game, above any table.
pub const WIN: f64 = 1_000_000.0;
/// `TurnValue.LOSS`.
pub const LOSS: f64 = -1_000_000.0;

impl TurnValue {
    /// `TurnValue(weights)`.
    #[must_use]
    pub fn new(weights: ValueWeights) -> Self {
        Self { weights }
    }

    /// `parts(t, seat, fodder)`.
    ///
    /// # Panics
    ///
    /// A seat the table does not have, where Kotlin throws.
    #[must_use]
    pub fn parts(&self, t: &FxTable, seat: i32, fodder: &[i32]) -> Parts {
        let s = &t.state;
        let them = 1 - seat;
        let theirs = board_read::of(t, them, &[]);
        let lp = |i: i32| s.seat(i).expect("a seat of the table").lp;
        Parts {
            mine: board_read::of(t, seat, fodder),
            their_bodies: i32::try_from(battle_plan::monsters(s, them).len()).expect("a few"),
            their_interruptions: theirs.interruptions,
            dealt: START_LP.wrapping_sub(lp(them)).max(0),
            taken: START_LP.wrapping_sub(lp(seat)).max(0),
            won: lp(them) <= 0,
            lost: lp(seat) <= 0,
        }
    }

    /// `of(t, seat, fodder)`, the cards of a hand over six counted as nothing: they are discarded as the turn ends (B1817).
    #[must_use]
    pub fn of_table(&self, t: &FxTable, seat: i32, fodder: &[i32]) -> f64 {
        let mut parts = self.parts(t, seat, fodder);
        parts.mine.hand = parts.mine.hand.min(HAND);
        self.of(&parts)
    }

    /// `of(p)`.
    #[must_use]
    pub fn of(&self, p: &Parts) -> f64 {
        if p.won {
            return WIN;
        }
        if p.lost {
            return LOSS;
        }
        let w = &self.weights;
        let m = &p.mine;
        w.interruptions * f64::from(m.interruptions)
            + w.negates * f64::from(m.negates)
            + w.bodies * f64::from(m.bodies)
            + w.set * f64::from(m.set)
            + w.hand * f64::from(m.hand)
            + w.hand_traps * f64::from(m.hand_interruptions)
            + w.damage * f64::from(p.dealt) / 1000.0
            - w.taken * f64::from(p.taken) / 1000.0
            - w.their_bodies * f64::from(p.their_bodies)
            - w.their_interruptions * f64::from(p.their_interruptions)
    }

    /// `TurnValue.words(p)`: "a win", or "2 interruptions, 3 bodies, 1200 damage dealt; they keep 1 monster".
    #[must_use]
    pub fn words(p: &Parts) -> String {
        if p.won {
            return "a win: their life points reach 0".to_string();
        }
        if p.lost {
            return "your life points reach 0".to_string();
        }
        let m = &p.mine;
        let mut mine = vec![
            format!("{} interruption{}", m.interruptions, if m.interruptions == 1 { "" } else { "s" }),
            format!("{} {}", m.bodies, if m.bodies == 1 { "body" } else { "bodies" }),
        ];
        if m.set > 0 {
            mine.push(format!("{} set", m.set));
        }
        mine.push(format!("{} kept in hand", m.hand));
        if p.dealt > 0 {
            mine.push(format!("{} damage dealt", p.dealt));
        }
        if p.taken > 0 {
            mine.push(format!("{} of your life points spent", p.taken));
        }
        let mut theirs = Vec::new();
        if p.their_bodies > 0 {
            theirs.push(format!("{} monster{}", p.their_bodies, if p.their_bodies == 1 { "" } else { "s" }));
        }
        if p.their_interruptions > 0 {
            theirs.push(format!(
                "{} interruption{} face-up",
                p.their_interruptions,
                if p.their_interruptions == 1 { "" } else { "s" }
            ));
        }
        mine.join(", ")
            + &if theirs.is_empty() {
                "; their field is empty".to_string()
            } else {
                format!("; they keep {}", theirs.join(" and "))
            }
    }
}
