//! `core/duel/net/NetReplay.kt`: a networked duel is neither kept as a replay nor reviewed while it goes on, since the
//! host's log holds the guest's hidden cards.
//!
//! Parity lane: `duel-wire`.

use crate::duel::log::{DuelGame, DuelHeader};
use crate::duel::record::duel_results;
use crate::duel::state::DuelState;
use crate::kotlin;

/// `REFUSED`.
pub const REFUSED: &str =
    "A networked duel is two people's while it goes on: keep it as a replay, or review it, once it has ended.";

/// `LEFT`: what a table that was left says to a move.
pub const LEFT: &str = "This table was left: it stays as you saw it. New duel starts another.";

/// `id(now)`: how a duel dealt over the network is named, which [`networked`] reads.
#[must_use]
pub fn id(now: i64) -> String {
    format!("n{now}")
}

/// Whether a duel's id is one that [`id`] gives.
#[must_use]
pub fn named(id: &str) -> bool {
    kotlin::length(id) > 10 && id.strip_prefix('n').is_some_and(|digits| digits.bytes().all(|b| b.is_ascii_digit()))
}

/// `networked(game)`: whether a duel was played by two people over a network, as its own record says: by its name, or by who
/// made its moves. It is so for good, whether the table is open, was left, or is read back from its file.
#[must_use]
pub fn networked(game: &DuelGame) -> bool {
    let named = named(&game.header.id);
    named || game.entries.iter().any(|e| e.by.as_ref().is_some_and(|by| by.net))
}

/// `keepRefusal(networked, live)`: why the duel in play may not be kept as a replay now, or none.
#[must_use]
pub fn keep_refusal(networked: bool, live: Option<&DuelState>) -> Option<&'static str> {
    (networked && live.is_some_and(|s| duel_results::ending(s).is_none())).then_some(REFUSED)
}

/// `keepsLeft(game, from)`: whether a duel left as another takes the table is kept as a replay: it was played, from entry
/// `from` on, and it is not two people's still going, whose hidden cards the host's record holds.
#[must_use]
pub fn keeps_left(game: &DuelGame, from: usize) -> bool {
    game.begun(from) && keep_refusal(networked(game), Some(&game.state)).is_none()
}

/// `reviewRefusal(networked, live, record)`: why a replay may not be reviewed now, or none.
#[must_use]
pub fn review_refusal(networked: bool, live: Option<&DuelGame>, record: &DuelHeader) -> Option<&'static str> {
    let live = live.filter(|g| g.header.id == record.id)?;
    keep_refusal(networked, Some(&live.state))
}
