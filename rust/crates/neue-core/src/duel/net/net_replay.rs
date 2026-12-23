//! `core/duel/net/NetReplay.kt`: a networked duel is neither kept as a replay nor reviewed while it goes on, since the
//! host's log holds the guest's hidden cards.
//!
//! Parity lane: `duel-wire`.

use crate::duel::log::{DuelGame, DuelHeader};
use crate::duel::record::duel_results;
use crate::duel::state::DuelState;

/// `REFUSED`.
pub const REFUSED: &str =
    "A networked duel is two people's while it goes on: keep it as a replay, or review it, once it has ended.";

/// `keepRefusal(networked, live)`: why the duel in play may not be kept as a replay now, or none.
#[must_use]
pub fn keep_refusal(networked: bool, live: Option<&DuelState>) -> Option<&'static str> {
    (networked && live.is_some_and(|s| duel_results::ending(s).is_none())).then_some(REFUSED)
}

/// `reviewRefusal(networked, live, record)`: why a replay may not be reviewed now, or none.
#[must_use]
pub fn review_refusal(networked: bool, live: Option<&DuelGame>, record: &DuelHeader) -> Option<&'static str> {
    let live = live.filter(|g| g.header.id == record.id)?;
    keep_refusal(networked, Some(&live.state))
}
