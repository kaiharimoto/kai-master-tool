//! `core/duel/search/Deciders.kt`: who answers a choice the engine puts, and the answer the table gives for a seat
//! that is not asked.
//!
//! Parity lanes: `search-turn`, `search-ladder`.

use crate::duel::effects::fx_engine::Decision;
use crate::duel::state::DuelState;

/// `Deciders.of(d, s, mover)`: the seat it names ("your opponent chooses"), else its effect's controller, else `mover`.
#[must_use]
pub fn of(d: &Decision, s: &DuelState, mover: i32) -> i32 {
    let by = match d {
        Decision::Cards(c) => c.by,
        Decision::Order { by, .. } | Decision::YesNo { by, .. } | Decision::Option { by, .. } => *by,
        _ => None,
    };
    if let Some(by) = by {
        return by;
    }
    let source = match d {
        Decision::Cards(c) => c.effect.as_ref(),
        Decision::Zone { effect, .. }
        | Decision::Position { effect, .. }
        | Decision::YesNo { effect, .. }
        | Decision::Option { effect, .. }
        | Decision::Declare { effect, .. } => effect.as_ref(),
        Decision::Order { .. } => None,
    };
    source.and_then(|e| s.card(e.uid)).map_or(mover, |c| c.controller)
}

/// `Deciders.first(d)`: the fewest cards it takes, in order; the first of anything else; triggers as they stand.
#[must_use]
pub fn first(d: &Decision) -> Vec<i32> {
    let n = |len: usize| i32::try_from(len).expect("a list the size of an Int");
    match d {
        Decision::Cards(c) => (0..c.min.max(1).min(n(c.among.len()))).collect(),
        Decision::Order { triggers, .. } => (0..n(triggers.len())).collect(),
        _ => vec![0],
    }
}
