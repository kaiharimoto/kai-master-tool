//! `core/duel/lounge/LoungeWire.kt`: the Lounge's messages, between a friend's browser and kai's computer: who is here, the
//! rooms, the decks kept, and a room's duel inside [`Table`] as the two players' own [`Wire`], so the table's rules for
//! hidden cards are the same ones.
//!
//! Parity lane: `lounge-wire`.

use super::rooms::Lounge;
use crate::duel::net::duel_wire::{self, Wire};
use crate::kotlin;
use crate::kotlinx::{self, Failure};
use crate::{kotlinx_class, kotlinx_sealed};

/// `LoungeWire.PROTO`: raised when a message changes shape, so an old page cannot read it.
pub const PROTO: i32 = 2;

kotlinx_class! {
    /// `LoungeWire.Hi`: arrives with a nickname, or comes back under a token.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Hi {
        /// `proto`.
        "proto" => pub proto: i32 = PROTO,
        /// `nick`.
        "nick" => pub nick: String = String::new(),
        /// `token`.
        "token" => pub token: Option<String> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.Create`: a room made.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Create {
        /// `name`.
        "name" => pub name: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.Enter`: into a room, or back to the lobby with none.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Enter {
        /// `room`.
        "room" => pub room: Option<String>,
    }
}

kotlinx_class! {
    /// `LoungeWire.Sit`: down at a seat.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Sit {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `room`: a room to go into with it, from the lobby.
        "room" => pub room: Option<String> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.Ready`: ready to duel with one of the member's own decks.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Ready {
        /// `deck`.
        "deck" => pub deck: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.Swap`: asks the other player to trade seats, or answers such an ask.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Swap {
        /// `yes`.
        "yes" => pub yes: Option<bool> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.AiSeat`: Ai sat down or stood up.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AiSeat {
        /// `seat`.
        "seat" => pub seat: i32,
        /// `on`.
        "on" => pub on: bool = true,
        /// `deck`.
        "deck" => pub deck: Option<String> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.RoomSet`: a room's settings.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RoomSet {
        /// `room`.
        "room" => pub room: String,
        /// `ai`.
        "ai" => pub ai: Option<bool> = None,
        /// `publicOnly`.
        "publicOnly" => pub public_only: Option<bool> = None,
        /// `bestOf`.
        "bestOf" => pub best_of: Option<i32> = None,
        /// `legalOnly`.
        "legalOnly" => pub legal_only: Option<bool> = None,
        /// `aiStrength`.
        "aiStrength" => pub ai_strength: Option<String> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.Close`: a room closed.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Close {
        /// `room`.
        "room" => pub room: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.Kick`: someone sent away.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Kick {
        /// `who`.
        "who" => pub who: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.Say`: a word in the lobby, or in the room the member is in.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Say {
        /// `text`.
        "text" => pub text: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.DeckGet`: one of the member's decks, whole, to edit.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DeckGet {
        /// `id`.
        "id" => pub id: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.DeckSave`: a deck saved; a new one without an id.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DeckSave {
        /// `id`.
        "id" => pub id: Option<String> = None,
        /// `name`.
        "name" => pub name: String,
        /// `text`.
        "text" => pub text: String,
        /// `library`: kai's library deck it was brought from.
        "library" => pub library: Option<String> = None,
        /// Where a friend's page has it from, `file` or `code`; none for one built here, and from an older page.
        "from" => pub from: Option<String> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.Check`: is this deck legal under kai's rules?
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Check {
        /// `text`.
        "text" => pub text: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.DeckDelete`: a deck deleted.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DeckDelete {
        /// `id`.
        "id" => pub id: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.Side`: the deck sided for a match's next game.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Side {
        /// `main`.
        "main" => pub main: Vec<i32>,
        /// `extra`.
        "extra" => pub extra: Vec<i32>,
        /// `side`.
        "side" => pub side: Vec<i32>,
        /// `first`: from the player who chooses, whether they go first.
        "first" => pub first: Option<bool> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.Table`: the duel's own messages, both ways, for the room the member is in.
    #[derive(Debug, Clone)]
    pub struct Table {
        /// `wire`.
        "wire" => pub wire: Wire,
    }
}

kotlinx_class! {
    /// `LoungeWire.AskAi`: words to Ai in the room's log.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AskAi {
        /// `text`.
        "text" => pub text: String,
        /// `private`.
        "private" => pub private: bool = false,
    }
}

kotlinx_class! {
    /// `LoungeWire.Welcome`: who the member is here, and the token to come back with.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Welcome {
        /// `you`.
        "you" => pub you: String,
        /// `token`.
        "token" => pub token: String,
        /// `proto`.
        "proto" => pub proto: i32 = PROTO,
    }
}

kotlinx_class! {
    /// `LoungeWire.State`: the Lounge now: sent to everyone after every change.
    #[derive(Debug, Clone, PartialEq)]
    pub struct State {
        /// `lounge`.
        "lounge" => pub lounge: Lounge,
    }
}

kotlinx_class! {
    /// `LoungeWire.Seated`: where the member is at the table they are in: a seat, or watching with none.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Seated {
        /// `room`.
        "room" => pub room: Option<String>,
        /// `seat`.
        "seat" => pub seat: Option<i32>,
        /// `publicOnly`.
        "publicOnly" => pub public_only: bool = false,
    }
}

kotlinx_class! {
    /// `LoungeWire.Refused`: what was asked is not done, and why.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Refused {
        /// `reason`.
        "reason" => pub reason: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.Rejected`: turned away for good.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Rejected {
        /// `reason`.
        "reason" => pub reason: String,
    }
}

kotlinx_class! {
    /// `LoungeWire.Said`: a word someone said.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Said {
        /// `from`.
        "from" => pub from: String,
        /// `nick`.
        "nick" => pub nick: String,
        /// `text`.
        "text" => pub text: String,
        /// `room`.
        "room" => pub room: Option<String> = None,
        /// `at`.
        "at" => pub at: i64 = 0,
    }
}

kotlinx_class! {
    /// `LoungeWire.Chat`: what was said lately where the member has just arrived.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Chat {
        /// `room`.
        "room" => pub room: Option<String>,
        /// `lines`.
        "lines" => pub lines: Vec<Said>,
    }
}

kotlinx_class! {
    /// `LoungeWire.Talk`: the room's conversation with Ai as this member may read it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Talk {
        /// `room`.
        "room" => pub room: String,
        /// `entries`.
        "entries" => pub entries: Vec<TalkEntry>,
        /// `thinking`.
        "thinking" => pub thinking: bool = false,
        /// `streaming`: Ai's answer as far as it is written.
        "streaming" => pub streaming: Option<String> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.Siding`: side for a game of the match: the deck registered for it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Siding {
        /// `room`.
        "room" => pub room: String,
        /// `game`.
        "game" => pub game: i32,
        /// `main`.
        "main" => pub main: Vec<i32>,
        /// `extra`.
        "extra" => pub extra: Vec<i32>,
        /// `side`.
        "side" => pub side: Vec<i32>,
        /// `choose`.
        "choose" => pub choose: bool = false,
    }
}

kotlinx_class! {
    /// `LoungeWire.DeckList`: the member's decks, each checked against kai's rules.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DeckList {
        /// `decks`.
        "decks" => pub decks: Vec<DeckInfo>,
        /// `rules`.
        "rules" => pub rules: String = String::new(),
        /// What the cards wear by these rules, sent where it is not as this connection was last told; an older page reads past it.
        "marked" => pub marked: Option<Vec<Marked>> = None,
    }
}

kotlinx_class! {
    /// A card with a mark by the host's rules, by its own passcode: the copies their list allows, or its Genesys points.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Marked {
        /// Its passcode.
        "card" => pub card: i32,
        /// The copies the list allows, where it allows fewer than three.
        "copies" => pub copies: Option<i32> = None,
        /// Its points, where points are counted.
        "points" => pub points: Option<i32> = None,
    }
}

kotlinx_class! {
    /// `LoungeWire.Checked`: a deck being edited, and what is wrong with it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Checked {
        /// `issues`.
        "issues" => pub issues: Vec<String>,
        /// `rules`.
        "rules" => pub rules: String = String::new(),
    }
}

kotlinx_class! {
    /// `LoungeWire.Deck`: a deck, whole.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Deck {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `text`.
        "text" => pub text: String,
        /// What became of it where it was brought and something of it was here.
        "said" => pub said: Option<String> = None,
    }
}

kotlinx_sealed! {
    /// `LoungeWire`.
    #[derive(Debug, Clone)]
    #[allow(clippy::large_enum_variant)]
    pub enum LoungeWire {
        /// Guest to host.
        Hi(Hi) = "hi",
        /// Guest to host.
        Create(Create) = "create",
        /// Guest to host.
        Enter(Enter) = "enter",
        /// Guest to host.
        Sit(Sit) = "sit",
        /// Guest to host.
        Stand = "stand",
        /// Guest to host.
        Ready(Ready) = "ready",
        /// Guest to host.
        Swap(Swap) = "swap",
        /// Guest to host.
        AiSeat(AiSeat) = "ai-seat",
        /// Guest to host.
        RoomSet(RoomSet) = "room",
        /// Guest to host.
        Close(Close) = "close",
        /// Guest to host.
        Kick(Kick) = "kick",
        /// Guest to host.
        Say(Say) = "say",
        /// Guest to host.
        Decks = "decks",
        /// Guest to host.
        DeckGet(DeckGet) = "deck-get",
        /// Guest to host.
        DeckSave(DeckSave) = "deck-save",
        /// Guest to host.
        Check(Check) = "check",
        /// Guest to host.
        DeckDelete(DeckDelete) = "deck-delete",
        /// Guest to host.
        Side(Side) = "side",
        /// Guest to host.
        End = "end",
        /// Both ways.
        Table(Table) = "table",
        /// Guest to host.
        AskAi(AskAi) = "ask-ai",
        /// Guest to host.
        Bye = "bye",
        /// Both ways: a page asks whether its line still carries anything, and the host says the same back at once.
        Beat = "beat",
        /// Host to guest.
        Welcome(Welcome) = "welcome",
        /// Host to guest.
        State(State) = "state",
        /// Host to guest.
        Seated(Seated) = "seated",
        /// Host to guest.
        Refused(Refused) = "refused",
        /// Host to guest.
        Rejected(Rejected) = "rejected",
        /// Host to guest.
        Said(Said) = "said",
        /// Host to guest.
        Chat(Chat) = "chat",
        /// Host to guest.
        Talk(Talk) = "talk",
        /// Host to guest.
        Siding(Siding) = "siding",
        /// Host to guest.
        DeckList(DeckList) = "deck-list",
        /// Host to guest.
        Checked(Checked) = "checked",
        /// Host to guest.
        Deck(Deck) = "deck",
    }
}

kotlinx_class! {
    /// `TalkEntry`: a line of a room's conversation with Ai.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TalkEntry {
        /// `at`.
        "at" => pub at: i64,
        /// `who`: the member's nickname, or Ai's name.
        "who" => pub who: String,
        /// `ai`.
        "ai" => pub ai: bool,
        /// `text`.
        "text" => pub text: String,
        /// `to`: asked or answered for one member alone, and never sent to anyone else.
        "to" => pub to: Option<String> = None,
    }
}

kotlinx_class! {
    /// `DeckInfo`: a deck kept for a member, to choose from.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DeckInfo {
        /// `id`.
        "id" => pub id: String,
        /// `name`.
        "name" => pub name: String,
        /// `main`.
        "main" => pub main: i32,
        /// `extra`.
        "extra" => pub extra: i32,
        /// `side`.
        "side" => pub side: i32,
        /// `legal`.
        "legal" => pub legal: bool = true,
        /// `issues`.
        "issues" => pub issues: Vec<String> = Vec::new(),
        /// Beside one of its name that was changed here, when this one was brought.
        "brought" => pub brought: Option<i64> = None,
        /// Beside one of its name that is as it was brought, whether this one was changed here.
        "changed" => pub changed: bool = false,
    }
}

/// `LoungeCodec.MAX_IN`: the most a guest may send in one message.
pub const MAX_IN: usize = 256 * 1024;

/// `LoungeCodec.encode(w)`.
///
/// # Errors
///
/// A number that is not finite in a throw of the dice.
pub fn encode(w: &LoungeWire) -> Result<String, Failure> {
    kotlinx::encode(w, &duel_wire::JSON)
}

/// `LoungeCodec.decode(text)`: none for what is no message, or too long for one.
#[must_use]
pub fn decode(text: &str) -> Option<LoungeWire> {
    if kotlin::length(text) > MAX_IN { None } else { kotlinx::decode(text, &duel_wire::JSON).ok() }
}
