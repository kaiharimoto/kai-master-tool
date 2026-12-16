//! `core/duel/text/DuelNotation.kt`: a place's short name from the viewer's own side (`m3`, `oh2`, `gy1`, `e2`). Only
//! the coordinate of a card is here, which the app's own players type their attacks and Sets with (R4.3); reading a
//! typed coordinate back is the command line's, a later slice.
//!
//! Parity lane: `search-ladder` (through the players' typed moves).

use crate::duel::action::Place;
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::view::{DuelSight, DuelView};

/// `DuelNotation.handOrder(s, seat, viewer, secret)`: a hand in the order `viewer` is shown it, their own in its real
/// order, the other seat's sorted by each card's veil.
#[must_use]
pub fn hand_order(s: &DuelState, seat: i32, viewer: i32, secret: i64) -> Vec<i32> {
    let Some(hand) = usize::try_from(seat).ok().and_then(|i| s.seats.get(i)).map(|x| x.hand.clone()) else {
        return Vec::new();
    };
    if seat == viewer {
        return hand.to_vec();
    }
    let epoch = |uid: i32| s.epoch.0.iter().find(|(u, _)| *u == uid).map_or(0, |(_, e)| *e);
    let mut out = hand.to_vec();
    out.sort_by_key(|uid| {
        if DuelSight::sees(s, *uid, Some(viewer)) { *uid } else { DuelView::veil(secret, *uid, epoch(*uid)) }
    });
    out
}

/// `DuelNotation.slotCoord(place, viewer)`: the coordinate of a place, filled or empty.
#[must_use]
pub fn slot_coord(place: &Place, viewer: i32) -> Option<String> {
    match place {
        Place::Zone(z) => {
            let mine = z.seat == viewer;
            let (mine, short, index) = match z.kind {
                ZoneKind::Monster => (mine, "m", Some(z.index)),
                ZoneKind::Spell => (mine, "s", Some(z.index)),
                ZoneKind::Field => (mine, "fz", None),
                ZoneKind::Emz => (true, "e", Some(z.index)),
            };
            Some(coord(mine, short, z.kind == ZoneKind::Emz, index))
        }
        Place::Pile(p) => {
            let short = match p.kind {
                PileKind::Hand => "h",
                PileKind::Gy => "gy",
                PileKind::Banished => "ban",
                PileKind::Extra => "ex",
                PileKind::Deck => "dk",
            };
            let at = p.at.filter(|a| *a >= 0);
            if p.kind == PileKind::Hand && at.is_none() {
                None
            } else {
                Some(coord(p.seat == viewer, short, false, at))
            }
        }
        _ => None,
    }
}

/// `Coord.toString()`: `m3`, `ogy2`, `e1`, `fz`.
fn coord(mine: bool, short: &str, emz: bool, index: Option<i32>) -> String {
    let mut out = String::new();
    if !mine && !emz {
        out.push('o');
    }
    out.push_str(short);
    if short != "fz"
        && let Some(i) = index
    {
        out.push_str(&(i + 1).to_string());
    }
    out
}

/// `DuelNotation.coordOf(s, uid, viewer, secret)`: the coordinate of the card `uid` for `viewer`; none for a material,
/// a card gone, and a Deck card the viewer does not know.
#[must_use]
pub fn coord_of(s: &DuelState, uid: i32, viewer: i32, secret: i64) -> Option<String> {
    let p = s.place_of(uid)?;
    if let Place::Pile(pile) = &p {
        if pile.kind == PileKind::Deck && !DuelSight::sees(s, uid, Some(viewer)) {
            return None;
        }
        if pile.kind == PileKind::Hand {
            let order = hand_order(s, pile.seat, viewer, secret);
            let i = order.iter().position(|u| *u == uid).map_or(-1, |i| i32::try_from(i).expect("a hand"));
            let mut at = *pile;
            at.at = Some(i);
            return slot_coord(&Place::Pile(at), viewer);
        }
    }
    slot_coord(&p, viewer)
}
