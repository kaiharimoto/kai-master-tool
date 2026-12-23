//! `core/duel/DuelSeats.kt`: whose cards the person at the table plays. Another seat's open pile is for pointing at and
//! reading, unless the person plays both seats.
//!
//! Parity lane: `duel-view`.

use crate::stored::generated::DuelPrefs;

use super::state::DuelState;

/// `DuelPrefs.KNOW_ALL`: both hands face-up.
pub const KNOW_ALL: &str = "all";
/// `DuelPrefs.KNOW_SEAT`: only the acting seat's hand.
pub const KNOW_SEAT: &str = "seat";

/// `DuelSeats`.
pub struct DuelSeats;

impl DuelSeats {
    /// `playsBoth(prefs, networked, aiSeated)`: a hot-seat with both hands face-up, the tester's table.
    #[must_use]
    pub fn plays_both(prefs: &DuelPrefs, networked: bool, ai_seated: bool) -> bool {
        !networked && !ai_seated && prefs.knowledge == KNOW_ALL
    }

    /// `stripPlays(s, pileSeat, bottom, playsBoth)`: a card in `pile_seat`'s open pile answers with its verbs.
    #[must_use]
    pub fn strip_plays(s: &DuelState, pile_seat: i32, bottom: i32, plays_both: bool) -> bool {
        s.solo || pile_seat == bottom || plays_both
    }
}
