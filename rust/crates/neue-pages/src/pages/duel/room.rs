//! A room of the Lounge as this window plays it (`LoungeTableNet.kt`): the person's own computer holds the duel, and this side
//! is sent its own view and asks for its moves, as a guest at a networked table is. The same in a friend's browser and in the
//! app's own window: the host is a guest of the room too. With no seat it is watched: the table is drawn as it was sent, and
//! every move is refused.

use neue_core::duel::lounge::lounge_wire::{Enter, LoungeWire, Say, Table};
use neue_core::duel::net::duel_wire::{self, SetWindows, Wire};
use neue_core::kotlin;

use super::duels::Duels;
use super::net::{Net, Role};
use crate::shell::App;

/// Whose cards a watcher looks at (`watchSight`), each with its words.
pub(crate) const SIGHTS: [(&str, &[i32]); 4] =
    [("Both hands", &[0, 1]), ("Seat 1's", &[0]), ("Seat 2's", &[1]), ("Neither", &[])];

/// What is said of a room's table where a table of one's own would be opened or joined.
pub(super) const ROOMS_OWN: &str = "This table is a Lounge room's: tables are opened and joined in the lobby";

/// The room this window is at.
pub(super) struct Room {
    /// The seat, or none watching.
    seat: Option<i32>,
    /// A watcher's choice of eyes: a place in [`SIGHTS`].
    sight: usize,
    /// How much of the other player's moves waits, as the room was last told.
    windows: String,
    /// What is asked of the Lounge, for whoever carries it.
    asks: Vec<LoungeWire>,
    /// What was said in the room, by when: the log sets it among the moves.
    said: Vec<(i64, String)>,
    /// What stands under the end of a duel.
    after: Option<&'static str>,
    /// The network the table goes back to.
    away: Net,
}

impl Room {
    pub(super) fn asks(&mut self, wire: Wire) {
        self.asks.push(LoungeWire::Table(Table { wire }));
    }

    pub(super) fn seat(&self) -> Option<i32> {
        self.seat
    }

    pub(super) fn said(&self) -> &[(i64, String)] {
        &self.said
    }

    pub(super) fn after(&self) -> Option<&'static str> {
        self.after
    }

    /// The table left for the lobby: a seat in a duel waits a while for its player.
    pub(super) fn leaves(&mut self) {
        self.asks.push(LoungeWire::Enter(Enter { room: None }));
    }
}

impl Duels {
    /// The table is a room's from now on: at a seat, or watched with none.
    pub(crate) fn enters_room(&mut self, seat: Option<i32>, name: &str) {
        self.leaves_room();
        self.replay = None;
        let away = std::mem::take(&mut self.net);
        self.net.role = Some(Role::Guest);
        self.net.peer = Some(name.to_string());
        self.net.room = Some(Box::new(Room {
            seat,
            sight: 0,
            windows: duel_wire::ACTIVATIONS.into(),
            asks: Vec::new(),
            said: Vec::new(),
            after: None,
            away,
        }));
        // One's own seat at the bottom; a watcher starts with the first there, and can turn the table.
        self.bottom = seat.unwrap_or(0);
        self.selection = Vec::new();
        self.attacking = None;
        self.turned();
    }

    /// The room's table is let go of, and what was there before it comes back.
    pub(crate) fn leaves_room(&mut self) {
        let Some(room) = self.net.room.take() else { return };
        self.net = room.away;
        self.bottom = 0;
        self.selection = Vec::new();
        self.attacking = None;
        self.read_back();
        self.turned();
    }

    /// Whether the table is a room's.
    pub fn in_room(&self) -> bool {
        self.net.room.is_some()
    }

    /// `watching`: at a room's table with no seat.
    pub fn watching(&self) -> bool {
        self.net.room.as_ref().is_some_and(|room| room.seat.is_none())
    }

    /// What the room is and what was said in it, as the Lounge has it now.
    pub(crate) fn room_is(&mut self, name: &str, said: Vec<(i64, String)>, after: Option<&'static str>) {
        let Some(room) = self.net.room.as_mut() else { return };
        (room.said, room.after) = (said, after);
        self.net.peer = Some(name.to_string());
    }

    /// What the room's table sent.
    pub(crate) fn hears_room(&mut self, app: &App, wire: Wire) {
        if self.net.room.is_none() {
            return;
        }
        match wire {
            Wire::Update(update) => {
                self.shown_by_the_host(update);
                // The other player's to answer, never the asker's or a watcher's.
                let seat = self.net.room.as_ref().and_then(|room| room.seat);
                self.net.asked = self.net.asked.filter(|asker| seat.is_some_and(|seat| seat != *asker));
            }
            Wire::Refused(refused) => self.problem = Some(refused.reason),
            Wire::Rejected(rejected) => self.problem = Some(rejected.reason),
            _ => {}
        }
        self.says_what_waits(app);
    }

    /// The room is told how much of the other player's moves waits, when that is another choice than it was told.
    fn says_what_waits(&mut self, app: &App) {
        let windows = &app.settings().duel.windows;
        if let Some(room) = self.net.room.as_mut().filter(|room| room.seat.is_some() && room.windows != *windows) {
            room.windows.clone_from(windows);
            room.asks(Wire::SetWindows(SetWindows { windows: windows.clone() }));
        }
    }

    /// What the table asks of the Lounge, to be carried there.
    pub(crate) fn asks_of_room(&mut self, app: &App) -> Vec<LoungeWire> {
        self.says_what_waits(app);
        self.net.room.as_mut().map(|room| std::mem::take(&mut room.asks)).unwrap_or_default()
    }

    /// `roomSay(text)`: a watcher's words, who has no seat to chat from, go to the room. Whether they did.
    pub(super) fn says_to_room(&mut self, text: &str) -> bool {
        let text = kotlin::trim(text);
        match self.net.room.as_mut().filter(|room| room.seat.is_none() && !text.is_empty()) {
            Some(room) => {
                room.asks.push(LoungeWire::Say(Say { text: text.to_string() }));
                true
            }
            None => false,
        }
    }

    /// Whose cards a watcher looks at: a place in [`SIGHTS`].
    pub(crate) fn watch_sight(&self) -> usize {
        self.net.room.as_ref().map_or(0, |room| room.sight)
    }

    /// Another choice of them.
    pub(crate) fn watches(&mut self, sight: usize) {
        if let Some(room) = self.net.room.as_mut().filter(|_| sight < SIGHTS.len()) {
            room.sight = sight;
            self.turned();
        }
    }
}
