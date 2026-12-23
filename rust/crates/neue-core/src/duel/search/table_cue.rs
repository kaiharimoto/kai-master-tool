//! `core/duel/search/TableCue.kt`: what is asked of a seat at a person's own table, read off the table and the engine's
//! priority, as a match's referee would cue it.
//!
//! Parity lane: `table-cue`.

use crate::duel::effects::fx_engine;
use crate::duel::effects::fx_state::FxTable;

use super::seat_door::CueKind;

/// `TableCue.of(t, seat)`: an ask to move on to answer, a window its move must answer, a chain it has priority on, its turn;
/// none when nothing waits on it. The opening roll is the table's own, and one player's table has no other seat.
#[must_use]
pub fn of(t: &FxTable, seat: i32) -> Option<CueKind> {
    let s = &t.state;
    if s.solo || s.conceded.is_some() || s.seats.iter().any(|p| p.lp <= 0) || s.before_turn_one() {
        return None;
    }
    if let Some(p) = &s.proposal {
        return (p.seat != seat).then_some(CueKind::Answer);
    }
    if let Some(w) = &s.window {
        return (w.responder == seat).then_some(CueKind::Respond);
    }
    if let Some(newest) = s.chain.last() {
        if fx_engine::next(t) != seat {
            return None;
        }
        let own = newest.seat == seat && t.fx.passes >= 1;
        return Some(if own { CueKind::Resolve } else { CueKind::Chain });
    }
    (s.active == seat).then_some(CueKind::Play)
}
