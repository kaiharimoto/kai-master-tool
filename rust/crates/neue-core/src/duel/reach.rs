//! `core/duel/DuelReach.kt`: what a seat may do to a card it cannot see. Another seat's hidden card may go to its
//! owner's piles or side, but never to this seat's side, hand or materials, never face-up by this seat, never onto
//! the chain by it; a seat reveals only its own cards, and a card in another seat's hand or Deck is never a target.
//!
//! Parity lane: `duel-view`.

use std::rc::Rc;

use super::Thrown;
use super::action::{DuelAction, Place};
use super::rules::{self, Outcome};
use super::state::{DuelState, PileKind};
use super::view::DuelSight;
use crate::board::board_card::CardPosition;

/// `DuelReach`.
pub struct DuelReach;

impl DuelReach {
    /// `TAKE`.
    pub const TAKE: &str = "That card is not yours to take";
    /// `FLIP`.
    pub const FLIP: &str = "Only its controller turns that card face-up";
    /// `TARGET`.
    pub const TARGET: &str = "A card in their hand or Deck cannot be targeted";
    /// `REVEAL`.
    pub const REVEAL: &str = "You can reveal only your own cards";
    /// `ACTIVATE`.
    pub const ACTIVATE: &str = "You can activate only your own cards";

    /// `hidden(s, uid, seat)`: another seat's card, out of `seat`'s sight and control.
    #[must_use]
    pub fn hidden(s: &DuelState, uid: i32, seat: i32) -> bool {
        s.card(uid).is_some_and(|c| c.owner != seat && c.controller != seat && !DuelSight::sees(s, uid, Some(seat)))
    }

    /// `refusal(s, seat, a)`: why `seat` may not make `a` on `s`, or none.
    #[must_use]
    pub fn refusal(s: &DuelState, seat: i32, a: &DuelAction) -> Option<&'static str> {
        match a {
            DuelAction::Move(m) => {
                let takes = Self::hidden(s, m.uid, seat)
                    && match &m.to {
                        Place::Zone(z) => z.seat == seat,
                        // A graveyard or banishment is its owner's whoever's pile it was dropped on.
                        Place::Pile(p) => p.seat == seat && p.kind != PileKind::Gy && p.kind != PileKind::Banished,
                        Place::Under(_) => true,
                        Place::Void => false,
                    };
                // Laid on top (`over`): the card there becomes a material of this one, as if it were put beneath it.
                let covers = m.over
                    && match &m.to {
                        Place::Zone(z) => {
                            s.at(z).ok().flatten().is_some_and(|there| there != m.uid && Self::hidden(s, there, seat))
                        }
                        _ => false,
                    };
                // Onto the field it is turned up as it lands: that shows a hidden card as surely as a flip does.
                let shows = Self::hidden(s, m.uid, seat)
                    && matches!(m.to, Place::Zone(_))
                    && m.pos.is_none_or(CardPosition::face_up);
                if takes || covers {
                    Some(Self::TAKE)
                } else if shows {
                    Some(Self::FLIP)
                } else {
                    None
                }
            }
            DuelAction::Position(p) => (Self::hidden(s, p.uid, seat) && p.pos.face_up()).then_some(Self::FLIP),
            // A hidden card put on the chain is shown to both seats while the chain stands: a peek.
            DuelAction::ChainAdd(c) => {
                if c.uid.is_some_and(|u| Self::hidden(s, u, seat)) {
                    Some(Self::ACTIVATE)
                } else if c.targets.iter().any(|t| Self::in_hand_or_deck(s, *t, seat)) {
                    Some(Self::TARGET)
                } else {
                    None
                }
            }
            DuelAction::Target(t) => t.to.iter().any(|u| Self::in_hand_or_deck(s, *u, seat)).then_some(Self::TARGET),
            DuelAction::Reveal(r) => r
                .uids
                .iter()
                .any(|u| s.card(*u).is_none_or(|c| c.owner != seat && c.controller != seat))
                .then_some(Self::REVEAL),
            _ => None,
        }
    }

    /// `check(s, seat, actions)`: the first of `actions` `seat` may not make, folded on `s` one at a time; none when
    /// all may be made, or when one the table refuses comes first.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn check(s: &Rc<DuelState>, seat: i32, actions: &[DuelAction]) -> Result<Option<&'static str>, Thrown> {
        let mut state = s.clone();
        for a in actions {
            if let Some(why) = Self::refusal(&state, seat, a) {
                return Ok(Some(why));
            }
            match rules::apply(&state, a, Some(seat))? {
                Outcome::Ok(next) => state = next,
                Outcome::Refused(_) => return Ok(None),
            }
        }
        Ok(None)
    }

    /// `inHandOrDeck(s, uid, seat)`: another seat's card in its hand or Deck.
    #[must_use]
    pub fn in_hand_or_deck(s: &DuelState, uid: i32, seat: i32) -> bool {
        let Some(c) = s.card(uid) else { return false };
        if c.owner == seat {
            return false;
        }
        s.place_of(uid).is_some_and(|p| p.is_pile(PileKind::Hand) || p.is_pile(PileKind::Deck))
    }
}
