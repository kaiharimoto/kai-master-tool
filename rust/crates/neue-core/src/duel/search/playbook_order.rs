//! `core/duel/search/PlaybookOrder.kt`: a playbook's lines as the search reads them ([`LineHint`]), and the order they give
//! the moves of the seat whose playbook it is ([`PlaybookOrder`]). Only ever a reordering: a line found is the search's.
//!
//! Parity lanes: `ai-playbook`, `search-lines`.

use std::rc::Rc;

use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::fx_state::FxTable;
use crate::duel::mapper::map_search::{self, MovePrior};

/// `LineHint`: the cards a hand must hold to start a line and the cards its steps play, in order, by canonical
/// passcode; sure when a run proved it, never because a model said so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineHint {
    /// The cards the hand must hold.
    pub needs: Vec<i32>,
    /// The cards its steps play, in order.
    pub cards: Vec<i32>,
    /// Whether a run proved it.
    pub sure: bool,
}

/// How a card's passcode is read as its card.
pub type Canonical = Rc<dyn Fn(i32) -> i32>;

const STEPS: usize = 1_000;

/// `PlaybookOrder`: the moves a playbook's lines play first, a proved line's before any other's.
pub struct PlaybookOrder {
    seat: i32,
    hints: Vec<LineHint>,
    canonical: Canonical,
    /// Each card's rank; none until the hand a search starts from is known.
    ranks: Option<Vec<(i32, usize)>>,
}

/// `PlaybookOrder.of(hints, seat, canonical)`: the order of lines already known to be startable.
#[must_use]
pub fn of(hints: &[LineHint], seat: i32, canonical: &Canonical) -> Rc<dyn MovePrior> {
    let mut ranks: Vec<(i32, usize)> = Vec::new();
    for h in hints {
        // Every step of a proved line before any of another's.
        let kind = if h.sure { 0 } else { STEPS };
        for (i, card) in h.cards.iter().enumerate() {
            let key = kind + i.min(STEPS - 1);
            let card = canonical(*card);
            match ranks.iter_mut().find(|(c, _)| *c == card) {
                Some((_, rank)) => *rank = key.min(*rank),
                None => ranks.push((card, key)),
            }
        }
    }
    if ranks.is_empty() {
        return map_search::none();
    }
    Rc::new(PlaybookOrder { seat, hints: hints.to_vec(), canonical: canonical.clone(), ranks: Some(ranks) })
}

/// `PlaybookOrder.lines(hints, seat, canonical)`: the order of the lines each search's own first hand can start.
#[must_use]
pub fn lines(hints: &[LineHint], seat: i32, canonical: &Canonical) -> Rc<dyn MovePrior> {
    if hints.is_empty() {
        return map_search::none();
    }
    Rc::new(PlaybookOrder { seat, hints: hints.to_vec(), canonical: canonical.clone(), ranks: None })
}

/// `PlaybookOrder.live(hints, hand, canonical)`: the lines whose every need this hand holds, copies counted.
#[must_use]
pub fn live(hints: &[LineHint], hand: &[i32], canonical: &dyn Fn(i32) -> i32) -> Vec<LineHint> {
    let held: Vec<i32> = hand.iter().map(|c| canonical(*c)).collect();
    let startable = |h: &&LineHint| {
        let needs: Vec<i32> = h.needs.iter().map(|c| canonical(*c)).collect();
        let count = |among: &[i32], card: i32| among.iter().filter(|c| **c == card).count();
        !needs.is_empty() && needs.iter().all(|c| count(&held, *c) >= count(&needs, *c))
    };
    hints.iter().filter(startable).cloned().collect()
}

/// `PlaybookOrder.handOf(t, seat)`: a seat's hand by passcode.
///
/// # Panics
///
/// Where the table has no such seat.
#[must_use]
pub fn hand_of(t: &FxTable, seat: i32) -> Vec<i32> {
    t.state.seat(seat).expect("a seat of the table").hand.iter().filter_map(|u| t.code(*u)).collect()
}

impl MovePrior for PlaybookOrder {
    fn order(&self, t: &FxTable, seat: i32, moves: &[FxMove], _: i32) -> Vec<FxMove> {
        let mut out = moves.to_vec();
        if let Some(ranks) = self.ranks.as_ref().filter(|_| seat == self.seat) {
            let rank = |card: i32| ranks.iter().find(|(c, _)| *c == card).map(|(_, rank)| *rank);
            out.sort_by_key(|m| {
                let (FxMove::Activate { uid, .. } | FxMove::NormalSummon { uid, .. } | FxMove::Procedure { uid, .. }) =
                    m
                else {
                    return usize::MAX;
                };
                t.code(*uid).and_then(|c| rank((self.canonical)(c))).unwrap_or(usize::MAX)
            });
        }
        out
    }

    fn at(self: Rc<Self>, root: &FxTable, seat: i32) -> Rc<dyn MovePrior> {
        if seat != self.seat {
            map_search::none()
        } else if self.ranks.is_some() {
            self
        } else {
            of(&live(&self.hints, &hand_of(root, seat), &*self.canonical), seat, &self.canonical)
        }
    }
}
