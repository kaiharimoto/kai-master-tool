//! `core/duel/match/SeatDoor.kt`'s `MatchDoor`: the door a seat the app plays is cued through at a match's table. It
//! hands over what the seat has seen, never the duel.
//!
//! Parity lanes: `match-series`, `match-table`.

use crate::duel::ai::brief;
use crate::duel::battle::DuelBattle;
use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::search::seat_door::{Choose, CueKind, SeatDoor};
use crate::duel::search::seen::Seen;
use crate::duel::text::{Eyes, spotlight};
use crate::json::{Element, Object};

use super::match_table::MatchTable;

/// `MatchDoor`.
pub struct MatchDoor<'a> {
    /// The table behind it, which nothing on this side reads.
    table: &'a mut MatchTable,
    seat: i32,
    kind: CueKind,
    kit: GoldfishKit,
}

impl<'a> MatchDoor<'a> {
    /// `table.door(seat, kind, kit)`.
    #[must_use]
    pub fn new(table: &'a mut MatchTable, seat: i32, kind: CueKind, kit: GoldfishKit) -> Self {
        Self { table, seat, kind, kit }
    }
}

impl SeatDoor for MatchDoor<'_> {
    fn seat(&self) -> i32 {
        self.seat
    }

    fn kind(&self) -> CueKind {
        self.kind
    }

    fn kit(&self) -> &GoldfishKit {
        &self.kit
    }

    fn waits_on_other(&self) -> bool {
        self.table.state().window.as_ref().is_some_and(|w| w.opener == self.seat)
    }

    fn seen(&mut self) -> Seen {
        let lines = (self.table.reaches.lines)(self.seat);
        Seen::with_lines(&self.table.game, self.seat, &self.kit, brief::SELF, &lines)
    }

    fn engine(&mut self, m: &FxMove, choose: &mut dyn Choose) -> Option<String> {
        let made = self.table.engine(self.seat, m, &self.kit, choose);
        made.unwrap_or_else(|why| Some(format!("The engine could not make it: {why}")))
    }

    fn ops(&mut self, ops: &[&str]) -> (String, bool) {
        let mut input = Object::default();
        input.push("ops", Element::Array(ops.iter().map(|op| Element::string(*op)).collect()));
        self.table.tool(self.seat, "duel_act", &input).unwrap_or_else(|why| (why.to_string(), true))
    }

    fn settle(&mut self) -> bool {
        let game = &self.table.game;
        let Some(o) = DuelBattle::owed(game, &*self.table.catalog).filter(|o| o.attack.seat == self.seat) else {
            return false;
        };
        if let Some((why, said)) = DuelBattle::held_back(game, &*self.table.catalog, &self.kit.book) {
            if !said {
                let _ = self.table.say(&why);
            }
            return false;
        }
        let eyes = Eyes { seat: self.seat, catalog: &*self.table.catalog, secret: game.header.seed };
        let Some(line) = spotlight::battle_line(&game.state, &o, eyes) else { return false };
        // One with its attack: made whole however few moves of the cue are left, and counted with them after.
        let spent = self.table.counts_anew();
        let made = !self.ops(&[&line]).1;
        self.table.counts_on_from(spent);
        made
    }
}
