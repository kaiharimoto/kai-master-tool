//! `core/duel/lounge/RoomTable.kt`: one room's duel on kai's computer: the game, each seat's response windows, and a
//! take-back asked for. Every move is read against what its seat was shown, and each viewer is sent the table as they may
//! see it.
//!
//! Parity lane: `lounge-table`.

use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::log::{DuelGame, DuelHeader};
use crate::duel::net::duel_host::{self, How};
use crate::duel::net::duel_wire::{self, Intent, Line, Update};
use crate::duel::provenance::Provenance;
use crate::duel::verbs::DuelCatalog;

/// `Viewer.PUBLIC`: no seat at all: what is face-up.
pub const PUBLIC: i32 = -1;

/// `MOST`: the moves one duel takes.
pub const MOST: usize = 10_000;
/// `NEARLY`: when it is said that they are nearly spent.
pub const NEARLY: usize = 9_000;
/// `MOST_SAID`: where its log takes no more words either.
pub const MOST_SAID: usize = 12_000;
/// `NEARLY_WORDS`.
pub const NEARLY_WORDS: &str = "This duel has gone on for 9000 moves. It takes 10000: end it before then, or concede.";
/// `TOO_LONG`.
pub const TOO_LONG: &str = "This duel has taken 10000 moves and takes no more: end it, or concede";

/// `Viewer`: who is looking at a room's table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    /// `Seat`: a player, who sees what that seat sees.
    Seat(i32),
    /// `Watcher`: everything, unless the room keeps them to the public table.
    Watcher {
        /// `publicOnly`.
        public_only: bool,
    },
}

impl Viewer {
    /// `sight`: the viewer as a view is made for: a seat, [`PUBLIC`], or none for everything.
    #[must_use]
    pub fn sight(self) -> Option<i32> {
        match self {
            Self::Seat(seat) => Some(seat),
            Self::Watcher { public_only } => public_only.then_some(PUBLIC),
        }
    }
}

/// `RoomTable`.
#[derive(Debug, Clone)]
pub struct RoomTable {
    /// `game`.
    pub game: DuelGame,
    /// `windows`, by seat.
    pub windows: [String; 2],
    /// `takeBackFrom`: the seat that asked to take back its last move.
    pub take_back_from: Option<i32>,
}

/// `RoomTable.Made`: the table after a change, or the same table and why not.
#[derive(Debug, Clone)]
pub struct Made {
    /// `table`.
    pub table: RoomTable,
    /// `refused`.
    pub refused: Option<String>,
}

impl RoomTable {
    /// `RoomTable(game)`.
    #[must_use]
    pub fn new(game: DuelGame) -> Self {
        Self {
            game,
            windows: [duel_wire::ACTIVATIONS, duel_wire::ACTIVATIONS].map(str::to_string),
            take_back_from: None,
        }
    }

    /// `RoomTable.start(header, at)`.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn start(header: &DuelHeader, at: i64) -> Result<Self, Thrown> {
        DuelGame::start(header, at).map(Self::new)
    }

    /// `secret`: what keys the veils.
    #[must_use]
    pub fn secret(&self) -> i64 {
        self.game.header.seed
    }

    fn refused(&self, why: impl Into<String>) -> Made {
        Made { table: self.clone(), refused: Some(why.into()) }
    }

    fn forgetting(&self, why: &str) -> Made {
        Self { take_back_from: None, ..self.clone() }.refused(why)
    }

    /// `intent(seat, w, at, by, catalog)`: a seat's moves made on the table, if they can be.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn intent(
        &self,
        seat: i32,
        w: &Intent,
        at: i64,
        by: &Provenance,
        catalog: Option<&dyn DuelCatalog>,
    ) -> Result<Made, Thrown> {
        // Every move costs a little more than the last. Past so many only words and giving up go on, and past more, that alone.
        let cursor = self.game.cursor;
        let goes_on = |a: &DuelAction| matches!(a, DuelAction::Concede(_)) || a.social() && cursor < MOST_SAID;
        if cursor >= MOST && !w.actions().iter().all(goes_on) {
            return Ok(self.refused(TOO_LONG));
        }
        let moves = match duel_host::resolve(&self.game.state, seat, self.secret(), &w.actions(), w.deck.as_deref()) {
            Ok(moves) => moves,
            Err(why) => return Ok(self.refused(why)),
        };
        if let Some(why) = duel_host::late(&self.game, seat, &moves, w.seen)? {
            return Ok(self.refused(why));
        }
        let moves = match catalog {
            Some(catalog) => duel_host::settle(&self.game.state, seat, moves, catalog)?,
            None => moves,
        };
        let by = Provenance { net: true, ..by.clone() };
        let windows = [0, 1].map(|i: usize| Some(self.windows[i].as_str()));
        let how = How { windows, force: w.force, at, by: Some(&by), ..How::default() };
        let r = duel_host::act(&self.game, seat, &moves, &how)?;
        if let Some(why) = r.problem {
            return Ok(self.refused(why));
        }
        if let Some(why) = duel_host::one_after_the_other(&self.game, &r.game, seat)? {
            return Ok(self.refused(why));
        }
        // A move made after asking to take one back: the ask is over.
        let over = moves.iter().any(|a| !a.social());
        let asked = self.take_back_from.filter(|asker| !(*asker == seat && over));
        Ok(Made { table: Self { game: r.game, take_back_from: asked, ..self.clone() }, refused: None })
    }

    /// `setWindows(seat, setting)`: a setting nobody offers changes nothing.
    #[must_use]
    pub fn set_windows(&self, seat: i32, setting: &str) -> Self {
        let mut next = self.clone();
        let theirs = usize::try_from(seat).ok().and_then(|i| next.windows.get_mut(i));
        if let Some(was) = theirs.filter(|_| duel_wire::ALL.contains(&setting)) {
            *was = setting.to_string();
        }
        next
    }

    /// `askTakeBack(seat)`.
    #[must_use]
    pub fn ask_take_back(&self, seat: i32) -> Self {
        Self { take_back_from: Some(seat), ..self.clone() }
    }

    /// `answerTakeBack(seat, yes)`: the other player's answer: yes undoes the asker's last move when it is still
    /// theirs, words said since staying.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn answer_take_back(&self, seat: i32, yes: bool) -> Result<Made, Thrown> {
        let Some(asker) = self.take_back_from else { return Ok(self.refused("No one asked to take a move back")) };
        if asker == seat {
            return Ok(self.refused("The other player answers"));
        }
        if !yes {
            return Ok(self.forgetting("They would rather you did not take it back"));
        }
        let Some(game) = self.game.taken_back(asker)? else {
            return Ok(self.forgetting("The last move is not theirs to take back"));
        };
        let table = Self { game, take_back_from: None, ..self.clone() };
        Ok(Made { table, refused: None })
    }

    /// `lines(viewer, from, catalog)`: the log as a viewer reads it.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn lines(&self, viewer: Viewer, from: usize, catalog: &dyn DuelCatalog) -> Result<Vec<Line>, Thrown> {
        duel_host::lines(&self.game, from, viewer.sight(), catalog)
    }

    /// `update(viewer, from, catalog)`: everything a viewer is sent after a change.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn update(&self, viewer: Viewer, from: usize, catalog: &dyn DuelCatalog) -> Result<Update, Thrown> {
        duel_host::update(&self.game, viewer.sight(), from, self.secret(), catalog, self.take_back_from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::duel::action::{Chat, Concede, Lp};
    use crate::duel::log::SeatSetup;

    /// `aDuelTakesSoManyMovesAndNoMore`: then words, for a while, and giving up always.
    #[test]
    fn a_duel_takes_so_many_moves_and_no_more() {
        let seat = |of: i32| SeatSetup { main: (of..of + 40).collect(), ..SeatSetup::default() };
        let header = DuelHeader { seats: vec![seat(100), seat(200)], ..DuelHeader::default() };
        let table = RoomTable::start(&header, 0).expect("dealt");
        let at = |cursor: usize| {
            let mut t = table.clone();
            let last = t.game.entries.last().expect("the deal").clone();
            t.game.entries.resize(cursor, last);
            t.game.cursor = cursor;
            t
        };
        let lp = || DuelAction::Lp(Lp { seat: 0, delta: -1, set: None });
        let said = || DuelAction::Chat(Chat { seat: 0, text: "well met".into() });
        let gives = || DuelAction::Concede(Concede { seat: 0 });
        let refused = |cursor: usize, moves: Vec<DuelAction>| {
            let by = Provenance { by: Provenance::GUEST.into(), ..Provenance::default() };
            at(cursor).intent(0, &Intent::new(1, moves, false), 1, &by, None).expect("answered").refused
        };
        let long = Some(TOO_LONG.to_string());
        assert_eq!(refused(MOST - 1, vec![lp()]), None);
        assert_eq!(refused(MOST, vec![lp()]), long);
        assert_eq!(refused(MOST, vec![said(), lp()]), long);
        assert_eq!(refused(MOST_SAID - 1, vec![said()]), None);
        assert_eq!(refused(MOST_SAID, vec![said()]), long);
        assert_eq!(refused(MOST_SAID, vec![gives()]), None);
        assert!(NEARLY_WORDS.contains(&NEARLY.to_string()) && NEARLY_WORDS.contains(&MOST.to_string()));
        assert!(TOO_LONG.contains(&MOST.to_string()));
    }
}
