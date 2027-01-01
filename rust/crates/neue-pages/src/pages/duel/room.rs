//! A room of the Lounge as this window plays it (`LoungeTableNet.kt`): the person's own computer holds the duel, and this side
//! is sent its own view and asks for its moves, as a guest at a networked table is. The same in a friend's browser and in the
//! app's own window: the host is a guest of the room too. With no seat it is watched: the table is drawn as it was sent, and
//! every move is refused.

use std::rc::Rc;

use neue_core::duel::battle_sent::BattleSent;
use neue_core::duel::lounge::lounge_wire::{AskAi, Enter, LoungeWire, Say, Table, TalkEntry};
use neue_core::duel::net::duel_wire::{SetWindows, Wire};
use neue_core::kotlin;
use neue_kit::kit::Kit;
use neue_kit::layout::Node;
use neue_kit::press::Press;

use super::duels::Duels;
use super::net::{Net, Role};
use crate::shell::App;

/// Whose cards a watcher looks at (`watchSight`), each with its words.
pub(crate) const SIGHTS: [(&str, &[i32]); 4] =
    [("Both hands", &[0, 1]), ("Seat 1's", &[0]), ("Seat 2's", &[1]), ("Neither", &[])];

/// What is said of a room's table where a table of one's own would be opened or joined.
pub(super) const ROOMS_OWN: &str = "This table is a Lounge room's: tables are opened and joined in the lobby";

/// `LoungeAiHears`: who hears what a player types to Ai: everyone in the room, or themselves alone, answered with their seat's
/// eyes.
const HEARS: &str = "duel:hears:";

/// A room's conversation with Ai, as this member may read it (`LoungeTableAi`): what is typed in the log goes to Ai alone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Talk {
    /// Each line of it, by when it was said: Ai's, or somebody's to it.
    pub lines: Vec<(i64, bool, String)>,
    /// Ai is answering in it, and its answer as far as it is written.
    pub thinking: bool,
    pub writing: String,
}

impl Talk {
    /// `talk()`: what everyone asked and Ai answered, and this member's own private asks, said to be so.
    pub(crate) fn of(entries: &[TalkEntry], thinking: bool, writing: &str) -> Self {
        let line = |e: &TalkEntry| {
            let text = match (e.ai, e.to.is_some()) {
                (true, true) => format!("(to you) {}", e.text),
                (true, false) => e.text.clone(),
                (false, true) => format!("{} (just Ai): {}", e.who, e.text),
                (false, false) => format!("{}: {}", e.who, e.text),
            };
            (e.at, e.ai, text)
        };
        let writing = if thinking { writing.to_string() } else { String::new() };
        Talk { lines: entries.iter().map(line).collect(), thinking, writing }
    }
}

/// The room this window is at.
pub(super) struct Room {
    /// The seat, or none watching.
    seat: Option<i32>,
    /// A watcher's choice of eyes: a place in [`SIGHTS`].
    sight: usize,
    /// How much of the other player's moves waits, as the room was told; none until it is, as one sits down (B1289).
    windows: Option<String>,
    /// What is asked of the Lounge, for whoever carries it.
    asks: Vec<LoungeWire>,
    /// What was said in the room, by when: the log sets it among the moves.
    said: Vec<(i64, String)>,
    /// Its conversation with Ai; none where Ai is not let in.
    talk: Option<Talk>,
    /// What stands under the end of a duel; and how its match ended, where it was the last of one.
    after: Option<&'static str>,
    won: Option<String>,
    /// What this player is asked before the table is left; none where nothing is lost by leaving.
    asks_first: Option<&'static str>,
    absent: Option<String>,
    /// That was asked, and is not answered yet.
    asked: bool,
    /// The network the table goes back to, and the seat its player had there.
    away: Net,
    came_from: i32,
}

impl Room {
    pub(super) fn asks(&mut self, wire: Wire) {
        self.asks.push(LoungeWire::Table(Table { wire }));
    }

    /// Another link: how much waits is said again.
    pub(super) fn says_again(&mut self) {
        self.windows = None;
    }

    pub(super) fn seat(&self) -> Option<i32> {
        self.seat
    }

    pub(super) fn said(&self) -> &[(i64, String)] {
        &self.said
    }

    pub(super) fn talk(&self) -> Option<&Talk> {
        self.talk.as_ref()
    }

    pub(super) fn after(&self) -> Option<&'static str> {
        self.after
    }

    pub(super) fn won(&self) -> Option<&str> {
        self.won.as_deref()
    }

    /// The table left for the lobby, and with it the seat: a player in a duel is asked first.
    pub(super) fn leaves(&mut self) {
        if self.asks_first.is_some() {
            self.asked = true;
        } else {
            self.goes();
        }
    }

    fn goes(&mut self) {
        self.asks.push(LoungeWire::Enter(Enter { room: None }));
    }
}

impl Duels {
    /// The table is a room's from now on: at a seat, or watched with none.
    pub(crate) fn enters_room(&mut self, seat: Option<i32>, name: &str) {
        self.leaves_room();
        self.replay = None;
        let (away, came_from) = (std::mem::take(&mut self.net), self.bottom);
        self.net.role = Some(Role::Guest);
        self.net.peer = Some(name.to_string());
        self.net.room = Some(Box::new(Room {
            seat,
            sight: 0,
            windows: None,
            asks: Vec::new(),
            said: Vec::new(),
            talk: None,
            after: None,
            won: None,
            asks_first: None,
            absent: None,
            asked: false,
            away,
            came_from,
        }));
        // A pile left open was another table's, and the life points' pad another seat's.
        (self.strip, self.lp_pad) = (None, None);
        // One's own seat at the bottom; a watcher starts with the first there, and can turn the table.
        self.bottom = seat.unwrap_or(0);
        self.selection = Vec::new();
        (self.attacking, self.attaching, self.link_target) = (None, None, None);
        self.turned();
    }

    /// The room's table is let go of, and what was there before it comes back (`goesHome`).
    pub(crate) fn leaves_room(&mut self) {
        let Some(room) = self.net.room.take() else { return };
        self.net = room.away;
        self.bottom = room.came_from;
        self.selection = Vec::new();
        (self.attacking, self.attaching, self.link_target) = (None, None, None);
        (self.strip, self.lp_pad) = (None, None);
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
    pub(crate) fn room_is(
        &mut self,
        name: &str,
        said: Vec<(i64, String)>,
        (after, won): (Option<&'static str>, Option<String>),
        asks_first: Option<&'static str>,
        absent: Option<String>,
    ) {
        let Some(room) = self.net.room.as_mut() else { return };
        (room.said, room.after, room.won, room.asks_first, room.absent) = (said, after, won, asks_first, absent);
        room.asked &= asks_first.is_some();
        self.net.peer = Some(name.to_string());
    }

    /// The room's conversation with Ai as the Lounge has it now; none where Ai is not let in.
    pub(crate) fn room_talks(&mut self, talk: Option<Talk>) {
        if let Some(room) = self.net.room.as_mut() {
            room.talk = talk;
        }
    }

    /// Whether Ai is let into the room this table is of.
    pub(super) fn ai_in_room(&self) -> bool {
        self.net.room.as_ref().is_some_and(|room| room.talk.is_some())
    }

    /// `asksAi`: a seated player in a room Ai is let into, whose words to it can go to the room or to them alone.
    fn chooses_who_hears(&self) -> bool {
        self.ai_in_room() && !self.watching()
    }

    /// `say(text)`: words typed at a room Ai is let into go to it alone, never across the table. Whether they did.
    pub(super) fn asks_ai_of_room(&mut self, text: &str) -> bool {
        let private = self.asks_alone && self.chooses_who_hears();
        let Some(room) = self.net.room.as_mut().filter(|room| room.talk.is_some()) else { return false };
        room.asks.push(LoungeWire::AskAi(AskAi { text: kotlin::trim(text).to_string(), private }));
        true
    }

    /// `absent`: a player who is not at their seat, and what became of them.
    pub(super) fn absent(&self) -> Option<String> {
        self.net.room.as_ref()?.absent.clone()
    }

    /// `leaving`: what this player is asked, once they pressed Leave and until they answer.
    pub fn leaving(&self) -> Option<&'static str> {
        self.net.room.as_ref().filter(|room| room.asked)?.asks_first
    }

    /// `answerLeaving(yes)`: the table left, or stayed at.
    pub(super) fn answers_leaving(&mut self, yes: bool) {
        let Some(room) = self.net.room.as_mut() else { return };
        if std::mem::take(&mut room.asked) && yes {
            room.goes();
        }
    }

    /// What the room's table sent.
    pub(crate) fn hears_room(&mut self, app: &App, wire: Wire) {
        if self.net.room.is_none() {
            return;
        }
        self.net.asks.hears(&wire);
        if let Some(why) = self.net.asks.lost() {
            self.problem = Some(why);
        }
        match wire {
            Wire::Update(update) => {
                let before = self.net.remote.as_ref().map(|g| Rc::clone(&g.state));
                self.shown_by_the_host(update);
                let now = self.net.remote.as_ref().map(|g| Rc::clone(&g.state));
                let was = self.net.battle.take();
                let pool = self.pool(app);
                self.net.battle = now.and_then(|now| BattleSent::at(before.as_deref(), &now, was.as_ref(), &pool));
                // The other player's to answer, never the asker's or a watcher's.
                let seat = self.net.room.as_ref().and_then(|room| room.seat);
                self.net.asked = self.net.asked.filter(|asker| seat.is_some_and(|seat| seat != *asker));
            }
            Wire::Refused(refused) => {
                if refused.seq == 0 {
                    self.not_told();
                }
                self.problem = Some(refused.reason);
            }
            Wire::Rejected(rejected) => self.problem = Some(rejected.reason),
            _ => {}
        }
        self.says_what_waits(app);
    }

    /// The room is told how much of the other player's moves waits, when that is another choice than it was told.
    fn says_what_waits(&mut self, app: &App) {
        let windows = &app.settings().duel.windows;
        if let Some(room) =
            self.net.room.as_mut().filter(|room| room.seat.is_some() && room.windows.as_ref() != Some(windows))
        {
            room.windows = Some(windows.clone());
            room.asks(Wire::SetWindows(SetWindows { windows: windows.clone() }));
        }
    }

    /// What the table asks of the Lounge, to be carried there.
    pub(crate) fn asks_of_room(&mut self, app: &App) -> Vec<LoungeWire> {
        self.says_what_waits(app);
        self.looks_in_the_deck(app);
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
    pub fn watch_sight(&self) -> usize {
        self.net.room.as_ref().map_or(0, |room| room.sight)
    }

    /// Another choice of them.
    pub(crate) fn sees_as(&mut self, sight: usize) {
        if let Some(room) = self.net.room.as_mut().filter(|_| sight < SIGHTS.len()) {
            room.sight = sight;
            self.turned();
        }
    }
}

/// `LoungeAiHears`: Everyone or Just me, where this player has the choice.
pub(crate) fn who_hears(kit: &Kit, duels: &Duels) -> Vec<Node> {
    if !duels.chooses_who_hears() {
        return Vec::new();
    }
    let one = |(alone, words): (bool, &str)| {
        let chosen = duels.asks_alone == alone;
        kit.chosen_word(words, chosen, chosen).pressing(Press::new(format!("{HEARS}{}", u8::from(alone))))
    };
    let ways = [(false, "Everyone"), (true, "Just me")].map(one);
    vec![kit.label("Ai hears", true), Node::row(0, neue_kit::layout::Bias::CENTER, ways.into())]
}

/// One of them pressed. Whether it was.
pub(crate) fn chose_who_hears(duels: &mut Duels, name: &str) -> bool {
    let Some(alone) = name.strip_prefix(HEARS) else { return false };
    duels.asks_alone = alone == "1";
    true
}
