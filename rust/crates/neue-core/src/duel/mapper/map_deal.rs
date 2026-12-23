//! `core/duel/mapper/MapDeal.kt`: a hand to map, chosen and not dealt: the hand on top of the Main Deck, the rest
//! riffled by the seed, and the fodder dealt beside it. The same deal makes the same uids, so a kept line plays again.
//!
//! Parity lane: `mapper-run`.

use std::rc::Rc;

use crate::board::board_card::DuelPhase;
use crate::duel::action::{self, DuelAction};
use crate::duel::effects::fx_state::{FxState, FxTable};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::log::{DuelGame, DuelHeader, DuelSetup, SeatSetup};
use crate::duel::rules::DuelRandom;
use crate::kotlinx_class;

kotlinx_class! {
    /// `MapDeal`: `hand` on top of the Main Deck (canonical passcodes, in hand order), `fodder` beside it.
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub struct MapDeal {
        /// `hand`.
        "hand" => pub hand: Vec<i32>,
        /// `first`.
        "first" => pub first: bool = true,
        /// `seed`.
        "seed" => pub seed: i64 = 1,
        /// `fodder`: the deck's cards that do nothing, dealt with the hand.
        "fodder" => pub fodder: Vec<i32> = Vec::new(),
    }
}

impl MapDeal {
    /// `MapDeal(hand, first, seed, fodder)`.
    #[must_use]
    pub fn new(hand: Vec<i32>, first: bool, seed: i64, fodder: Vec<i32>) -> Self {
        Self { hand, first, seed, fodder }
    }

    /// `dealt`: every card dealt, the hand then the fodder.
    #[must_use]
    pub fn dealt(&self) -> Vec<i32> {
        let mut out = self.hand.clone();
        out.extend_from_slice(&self.fodder);
        out
    }

    /// `order(main)`: the Main Deck as dealt, the dealt cards first, then the rest sorted and riffled by the seed.
    ///
    /// # Errors
    ///
    /// The hand holds a card the Main Deck does not, where Kotlin's `check` throws.
    pub fn order(&self, main: &[i32]) -> Result<Vec<i32>, String> {
        let mut rest = main.to_vec();
        let dealt = self.dealt();
        for c in &dealt {
            let Some(i) = rest.iter().position(|x| x == c) else {
                return Err(format!("the hand holds a card the Main Deck does not: #{c}"));
            };
            rest.remove(i);
        }
        rest.sort_unstable();
        let mut out = dealt;
        out.extend(DuelRandom::riffle(&rest, self.seed));
        Ok(out)
    }

    /// `fodderUids(t)`: the uids of the fodder in seat 0's hand on `t`, a table this deal made, in hand order.
    #[must_use]
    pub fn fodder_uids(&self, t: &FxTable) -> Vec<i32> {
        let mut want: Vec<(i32, i32)> = Vec::new();
        for c in &self.fodder {
            match want.iter_mut().find(|(k, _)| k == c) {
                Some(w) => w.1 += 1,
                None => want.push((*c, 1)),
            }
        }
        let Ok(side) = t.state.seat(0) else { return Vec::new() };
        side.hand
            .iter()
            .copied()
            .filter(|u| {
                let Some(c) = t.code(*u) else { return false };
                match want.iter_mut().find(|(k, _)| *k == c) {
                    Some(w) if w.1 > 0 => {
                        w.1 -= 1;
                        true
                    }
                    _ => false,
                }
            })
            .collect()
    }

    /// `game(main, extra, name)`: the deal as a one-player duel at seat 0's Main Phase 1, behind undo's reach.
    ///
    /// # Errors
    ///
    /// The deal could not be made, where Kotlin's `check` throws.
    pub fn game(&self, main: &[i32], extra: &[i32], name: &str) -> Result<DuelGame, String> {
        let dealt = self.dealt();
        let mut extra = extra.to_vec();
        extra.sort_unstable();
        let header = DuelHeader {
            id: format!("mapper-{}-{}", self.seed, dealt.iter().map(i32::to_string).collect::<Vec<_>>().join(".")),
            seed: self.seed,
            seats: vec![
                SeatSetup { name: name.to_string(), main: self.order(main)?, extra, ..SeatSetup::default() },
                SeatSetup::default(),
            ],
            first: 0,
            solo: true,
            hand_size: 0,
            ..DuelHeader::default()
        };
        deal(header, self.first, dealt.len(), None, "the mapper's deal was refused")
    }

    /// `table(main, extra, kit)`: the engine's view of the deal.
    ///
    /// # Errors
    ///
    /// The deal could not be made.
    pub fn table(&self, main: &[i32], extra: &[i32], kit: &GoldfishKit) -> Result<FxTable, String> {
        let g = self.game(main, extra, "")?;
        Ok(table_of(&g, kit))
    }
}

/// The engine's view of a dealt game: a fresh engine state at its turn.
#[must_use]
pub fn table_of(g: &DuelGame, kit: &GoldfishKit) -> FxTable {
    FxTable {
        state: g.state.clone(),
        fx: Rc::new(FxState::at(&g.state)),
        book: kit.book.clone(),
        facts: kit.facts.clone(),
        seed: g.header.seed,
    }
}

/// The deal's own entries on a fresh duel of `header`: going second the turn passed once, seat 0 draws `n`, seat 1
/// draws `them` when there are any, and Main Phase 1; then undo's floor at the deal.
pub(crate) fn deal(
    header: DuelHeader,
    first: bool,
    n: usize,
    them: Option<usize>,
    refused: &str,
) -> Result<DuelGame, String> {
    let base =
        DuelGame { state: Rc::new(DuelSetup::initial(&header)), header, entries: Vec::new(), cursor: 0, floor: 0 };
    let mut acts: Vec<DuelAction> = Vec::new();
    if !first {
        acts.push(DuelAction::EndTurn);
    }
    if n > 0 {
        acts.push(DuelAction::Draw(action::Draw { seat: 0, n: i32::try_from(n).expect("a hand") }));
    }
    if let Some(m) = them.filter(|m| *m > 0) {
        acts.push(DuelAction::Draw(action::Draw { seat: 1, n: i32::try_from(m).expect("a hand") }));
    }
    acts.push(DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 }));
    let done = base.act(&acts, None, 0, false, None, &[]).map_err(|e| format!("{refused}: {e}"))?;
    if let Some(problem) = done.problem {
        return Err(format!("{refused}: {problem}"));
    }
    let cursor = done.game.cursor;
    Ok(DuelGame { floor: cursor, ..done.game })
}
