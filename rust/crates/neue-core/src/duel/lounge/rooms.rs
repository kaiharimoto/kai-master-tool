//! `core/duel/lounge/Lounge.kt`'s classes: who is here, the rooms, and who sits where. Nothing secret lives in them: every
//! guest's browser is sent them whole. The rules are [`super::lounge_rules`].
//!
//! Parity lane: `lounge-rules`.

use super::lounge_match::MatchScore;
use crate::kotlinx_class;

/// `DuelPrefs.FAST`.
pub const FAST: &str = "fast";
/// `DuelPrefs.STRONG`.
pub const STRONG: &str = "strong";
/// `DuelPrefs.MAX`.
pub const MAX: &str = "max";

kotlinx_class! {
    /// `Lounge`.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Lounge {
        /// `members`.
        "members" => pub members: Vec<Member> = Vec::new(),
        /// `rooms`.
        "rooms" => pub rooms: Vec<Room> = Vec::new(),
        /// `aiOff`: why Ai cannot be used at any table here, or none.
        "aiOff" => pub ai_off: Option<String> = None,
    }
}

impl Lounge {
    /// `member(id)`.
    #[must_use]
    pub fn member(&self, id: &str) -> Option<&Member> {
        self.members.iter().find(|m| m.id == id)
    }

    /// `room(id)`.
    #[must_use]
    pub fn room(&self, id: Option<&str>) -> Option<&Room> {
        self.rooms.iter().find(|r| Some(r.id.as_str()) == id)
    }

    /// `seatOf(memberId)`: the room a member sits in, and the seat.
    #[must_use]
    pub fn seat_of(&self, member: &str) -> Option<(&Room, usize)> {
        self.rooms.iter().find_map(|r| r.seated(member).map(|i| (r, i)))
    }
}

kotlinx_class! {
    /// `Member`: someone in the Lounge, by the nickname they chose.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Member {
        /// `id`.
        "id" => pub id: String,
        /// `nick`.
        "nick" => pub nick: String,
        /// `room`: the one they are in, or none in the lobby.
        "room" => pub room: Option<String> = None,
        /// `online`.
        "online" => pub online: bool = true,
        /// `host`: kai, at the computer the Lounge runs on.
        "host" => pub host: bool = false,
    }
}

kotlinx_class! {
    /// `Seat`: one of a room's two places: a person's, Ai's, or no one's.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Seat {
        /// `member`.
        "member" => pub member: Option<String> = None,
        /// `ai`.
        "ai" => pub ai: bool = false,
        /// `deck`.
        "deck" => pub deck: Option<String> = None,
        /// `deckName`.
        "deckName" => pub deck_name: String = String::new(),
        /// `ready`.
        "ready" => pub ready: bool = false,
        /// `heldUntil`: a dropped player's seat, kept for them until then.
        "heldUntil" => pub held_until: Option<i64> = None,
        /// `aiDeckOf`: whose kept deck Ai plays here.
        "aiDeckOf" => pub ai_deck_of: Option<String> = None,
    }
}

impl Seat {
    /// `empty`.
    #[must_use]
    pub fn empty(&self) -> bool {
        self.member.is_none() && !self.ai
    }
}

kotlinx_class! {
    /// `Room`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Room {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `seats`.
        "seats" => pub seats: Vec<Seat> = vec![Seat::default(), Seat::default()],
        /// `by`: who made it.
        "by" => pub by: String = String::new(),
        /// `ai`: Ai may be asked in this room.
        "ai" => pub ai: bool = false,
        /// `publicOnly`: watchers see only what is face-up.
        "publicOnly" => pub public_only: bool = false,
        /// `playing`.
        "playing" => pub playing: bool = false,
        /// `swapAsk`: who asked to trade seats.
        "swapAsk" => pub swap_ask: Option<String> = None,
        /// `bestOf`.
        "bestOf" => pub best_of: i32 = 1,
        /// `match`.
        "match" => pub score: Option<MatchScore> = None,
        /// `legalOnly`.
        "legalOnly" => pub legal_only: bool = false,
        /// `aiStrength`.
        "aiStrength" => pub ai_strength: String = STRONG.to_string(),
    }
}

impl Room {
    /// `Room(id, name, by = by)`.
    #[must_use]
    pub fn new(id: &str, name: &str, by: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            seats: vec![Seat::default(), Seat::default()],
            by: by.to_string(),
            ai: false,
            public_only: false,
            playing: false,
            swap_ask: None,
            best_of: 1,
            score: None,
            legal_only: false,
            ai_strength: STRONG.to_string(),
        }
    }

    /// `seated(memberId)`.
    #[must_use]
    pub fn seated(&self, member: &str) -> Option<usize> {
        self.seats.iter().position(|s| s.member.as_deref() == Some(member))
    }

    /// `canStart`: both seats filled and ready; between a match's games, siding decides.
    #[must_use]
    pub fn can_start(&self) -> bool {
        !self.playing && !self.siding() && self.seats.iter().all(|s| !s.empty() && (s.ai || s.ready))
    }

    /// `siding`: between two games of a match.
    #[must_use]
    pub fn siding(&self) -> bool {
        self.score.as_ref().is_some_and(|m| m.siding)
    }
}
