//! `core/duel/DuelSeats.kt`: whose cards the person at the table plays. Another seat's open pile is for pointing at and
//! reading, unless the person plays both seats.
//!
//! Parity lane: `duel-view`.

use crate::stored::generated::DuelPrefs;

use super::action::Place;
use super::state::{DuelState, PileKind};
use super::view::DuelSight;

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

    /// `shown(s, uid, viewers, strip)`: whether the table shows the person the card's face: the eyes it is drawn through (none:
    /// all of it) see it, or it lies in the pile they have open and is their own. A Deck looked through is read card by card,
    /// though nobody "sees" a Deck.
    #[must_use]
    pub fn shown(s: &DuelState, uid: i32, viewers: &[i32], strip: Option<(i32, PileKind)>) -> bool {
        if viewers.is_empty() || viewers.iter().any(|v| DuelSight::sees(s, uid, Some(*v))) {
            return true;
        }
        let Some(Place::Pile(at)) = s.place_of(uid) else { return false };
        let own = s.card(uid).is_some_and(|c| viewers.contains(&c.owner));
        strip == Some((at.seat, at.kind)) && at.kind != PileKind::Hand && own
    }

    /// `ownDeck(s, uid, viewers)`: whether the card lies in the Deck of one of the viewers: nobody sees it, and it is theirs to
    /// play all the same. What its keys refuse says nothing of it.
    #[must_use]
    pub fn own_deck(s: &DuelState, uid: i32, viewers: &[i32]) -> bool {
        matches!(s.place_of(uid), Some(Place::Pile(at)) if at.kind == PileKind::Deck && viewers.contains(&at.seat))
    }
}
