//! `core/duel/mapper/stress/StressDeal.kt`: a stress test's table, the mapper's deal for seat 0 and the interruptions
//! under test in seat 1's hand, a two-player table.
//!
//! Parity lane: `mapper-stress`.

use crate::duel::effects::fx_state::FxTable;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::log::{DuelGame, DuelHeader, SeatSetup};

use super::super::map_deal::{self, MapDeal};

/// `StressDeal.THEM`: the other seat's name on a stress table.
pub const THEM: &str = "Interruptions";

/// `StressDeal(deal, against)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StressDeal {
    /// `deal`.
    pub deal: MapDeal,
    /// `against`.
    pub against: Vec<i32>,
}

impl StressDeal {
    /// `game(main, extra, name)`: the deal as a duel at seat 0's Main Phase 1, both hands drawn.
    ///
    /// # Errors
    ///
    /// The deal could not be made, where Kotlin's `check` throws.
    pub fn game(&self, main: &[i32], extra: &[i32], name: &str) -> Result<DuelGame, String> {
        let mut against = self.against.clone();
        against.sort_unstable();
        let dealt = self.deal.dealt();
        let join = |v: &[i32]| v.iter().map(i32::to_string).collect::<Vec<_>>().join(".");
        let mut extra = extra.to_vec();
        extra.sort_unstable();
        let header = DuelHeader {
            id: format!("stress-{}-{}-{}", self.deal.seed, join(&dealt), join(&against)),
            seed: self.deal.seed,
            seats: vec![
                SeatSetup { name: name.to_string(), main: self.deal.order(main)?, extra, ..SeatSetup::default() },
                SeatSetup { name: THEM.to_string(), main: against.clone(), ..SeatSetup::default() },
            ],
            first: i32::from(!self.deal.first),
            solo: false,
            hand_size: 0,
            ..DuelHeader::default()
        };
        map_deal::deal(header, self.deal.first, dealt.len(), Some(against.len()), "the stress test's deal was refused")
    }

    /// `table(main, extra, kit)`: the engine's view of the deal.
    ///
    /// # Errors
    ///
    /// The deal could not be made.
    pub fn table(&self, main: &[i32], extra: &[i32], kit: &GoldfishKit) -> Result<FxTable, String> {
        Ok(map_deal::table_of(&self.game(main, extra, "")?, kit))
    }
}
