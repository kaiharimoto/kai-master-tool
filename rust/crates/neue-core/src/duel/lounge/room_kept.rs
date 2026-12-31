//! A Lounge's room kept on the disk of the computer it runs on, so that an app that crashes or is ended by force loses no more of its
//! duel than the last moves: what is kept, sealed and opened, and the Lounge with such a room in it again.
//!
//! A room's file has both hands in it and the numbers the decks are shuffled by, since the duel cannot go on without them. No player
//! may read the other's there, the one at the computer no more than a friend: it is sealed with a key that lies among the app's
//! others, and it says who sits where by their numbers alone, never by a token.

use super::lounge_auth::{hex, hmac_sha256, same, unhex};
use super::lounge_rules::{MAX_MEMBERS, MAX_ROOMS};
use super::rooms::{Lounge, Member, Room, Seat};
use crate::duel::log::{DuelCodec, DuelRecord};
use crate::kotlinx::{self, Failure};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;

/// What this version writes. A file of a later one is not read, and is left as it is.
pub const VERSION: i32 = 1;
/// How long a player's seat waits for them once the Lounge is open again: they have to look at their page first, and to type the
/// passcode.
pub const HOLD_MS: i64 = 15 * 60_000;
/// How old a room may be and still be gone on with.
pub const LATE_MS: i64 = 12 * 60 * 60_000;

kotlinx_class! {
    /// Somebody at a seat: the number they are known by, and their name.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Player {
        /// Their number.
        "id" => pub id: String,
        /// Their name.
        "nick" => pub nick: String,
        /// They are at the computer the Lounge runs on.
        "host" => pub host: bool = false,
    }
}

kotlinx_class! {
    /// A deck of a match.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Cards {
        /// The Main Deck.
        "main" => pub main: Vec<i32> = Vec::new(),
        /// The Extra Deck.
        "extra" => pub extra: Vec<i32> = Vec::new(),
        /// The Side Deck.
        "side" => pub side: Vec<i32> = Vec::new(),
    }
}

impl From<&Deck> for Cards {
    fn from(deck: &Deck) -> Self {
        let codes = |ids: &[CardId]| ids.iter().map(|id| id.0).collect();
        Cards { main: codes(&deck.main), extra: codes(&deck.extra), side: codes(&deck.side) }
    }
}

impl From<&Cards> for Deck {
    fn from(cards: &Cards) -> Self {
        let ids = |codes: &[i32]| codes.iter().map(|code| CardId(*code)).collect();
        Deck { main: ids(&cards.main), extra: ids(&cards.extra), side: ids(&cards.side) }
    }
}

kotlinx_class! {
    /// A room as it is kept.
    #[derive(Debug, Clone)]
    pub struct RoomKept {
        /// [`VERSION`].
        "version" always => pub version: i32 = 0,
        /// When it was written.
        "at" => pub at: i64 = 0,
        /// The room.
        "room" => pub room: Room,
        /// Who sits there.
        "players" => pub players: Vec<Player> = Vec::new(),
        /// The duel on its table; none between the games of a match.
        "duel" => pub duel: Option<DuelRecord> = None,
        /// The duel's result is among the records.
        "recorded" => pub recorded: bool = false,
        /// The decks the match began with, by seat.
        "registered" => pub registered: Vec<Cards> = Vec::new(),
        /// The decks as they were sided for the next game, by seat.
        "sided" => pub sided: Vec<Option<Cards>> = Vec::new(),
    }
}

/// Whether a room is one to keep: a duel is on in it, or a match is between its games.
#[must_use]
pub fn keeps(room: &Room) -> bool {
    room.playing || room.siding()
}

/// The room's file for a room, a name no room's number can lead out of; none for one that is not as the host makes them.
#[must_use]
pub fn file(room: &str) -> Option<String> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    ((1..=64).contains(&room.len()) && room.bytes().all(plain)).then(|| format!("rooms/{room}{ENDS}"))
}

/// What a room's file ends in.
pub const ENDS: &str = ".room";

const SEAL: &str = "neue-room-1";
/// A key's length, and a seal's.
pub const KEY: usize = 32;

/// The keys in `kept`, the newest first; what is none is passed over.
#[must_use]
pub fn keys(kept: &str) -> Vec<[u8; KEY]> {
    let key = |words: &str| unhex(words)?.try_into().ok();
    kept.split(' ').filter_map(key).collect()
}

/// Keys as they are kept, for [`keys`] to read.
#[must_use]
pub fn keys_text(keys: &[[u8; KEY]]) -> String {
    keys.iter().map(|key| hex(key)).collect::<Vec<_>>().join(" ")
}

fn made(key: &[u8; KEY], what: &str) -> Vec<u8> {
    hmac_sha256(key, what.as_bytes())
}

/// `text` or its cover, whichever `bytes` are, turned into the other: over each thirty-two, the HMAC of the nonce and their place.
fn covered(key: &[u8; KEY], nonce: &str, bytes: &[u8]) -> Vec<u8> {
    let key = made(key, "cover");
    let mut out = Vec::with_capacity(bytes.len());
    for (at, part) in bytes.chunks(KEY).enumerate() {
        let cover = hmac_sha256(&key, format!("{nonce}/{at}").as_bytes());
        out.extend(part.iter().zip(cover).map(|(byte, over)| byte ^ over));
    }
    out
}

fn marked(key: &[u8; KEY], nonce: &str, body: &str) -> String {
    hex(&hmac_sha256(&made(key, "mark"), format!("{SEAL}.{nonce}.{body}").as_bytes()))
}

/// A room's file: `kept` sealed with `key`. `nonce` is one no other file was ever sealed with.
///
/// # Errors
///
/// A number in it that is not finite, which kotlinx refuses to write.
pub fn sealed(kept: &RoomKept, key: &[u8; KEY], nonce: &[u8; 16]) -> Result<String, Failure> {
    let text = kotlinx::encode(kept, &DuelCodec::JSON)?;
    let nonce = hex(nonce);
    let body = hex(&covered(key, &nonce, text.as_bytes()));
    let mark = marked(key, &nonce, &body);
    Ok(format!("{SEAL}.{nonce}.{body}.{mark}"))
}

/// The room in a file; none for one another key sealed, one that was changed or cut short, or one of a later version.
#[must_use]
pub fn opened(file: &str, key: &[u8; KEY]) -> Option<RoomKept> {
    let parts: Vec<&str> = file.split('.').collect();
    let [SEAL, nonce, body, mark] = parts[..] else { return None };
    if !same(marked(key, nonce, body).as_bytes(), mark.as_bytes()) {
        return None;
    }
    let text = String::from_utf8(covered(key, nonce, &unhex(body)?)).ok()?;
    kotlinx::decode::<RoomKept>(&text, &DuelCodec::JSON).ok().filter(|kept| kept.version == VERSION)
}

/// The Lounge with a kept room in it again: whoever sat there is away, their seat held for them until `until`. A seat of somebody
/// the Lounge knows no more (`knows`), or who sits in another room already, is empty, as nobody could come back to it, and gives a
/// match up. None where there is no room for one more, it is there already, or nothing is left to go on with.
#[must_use]
pub fn again(l: &Lounge, kept: &RoomKept, knows: &dyn Fn(&str) -> bool, until: i64) -> Option<Lounge> {
    let room = &kept.room;
    if l.rooms.len() >= MAX_ROOMS || l.room(Some(&room.id)).is_some() || room.seats.len() != 2 || !keeps(room) {
        return None;
    }
    let mut next = l.clone();
    let mut room = Room { swap_ask: None, ..room.clone() };
    for seat in &mut room.seats {
        let Some(id) = seat.member.clone() else {
            seat.held_until = None;
            continue;
        };
        let theirs = kept.players.iter().find(|p| p.id == id).filter(|_| knows(&id));
        match theirs {
            Some(p) if next.members.len() < MAX_MEMBERS && next.member(&id).is_none() => {
                next.members.push(Member {
                    id,
                    nick: p.nick.clone(),
                    room: Some(room.id.clone()),
                    online: false,
                    host: p.host,
                });
                seat.held_until = Some(until);
            }
            // A match is between the two who began it.
            _ => (*seat, room.score) = (Seat::default(), None),
        }
    }
    let goes_on = keeps(&room);
    next.rooms.push(room);
    goes_on.then_some(next)
}
