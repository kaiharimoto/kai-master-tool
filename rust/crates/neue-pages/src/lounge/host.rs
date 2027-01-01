//! The Lounge on the person's own computer (`LoungeHost.kt`, `docs/LOUNGE.md`): who is here, the rooms, every room's duel, and
//! what each member is sent. The rules are `neue-core`'s ([`lounge_rules`], [`RoomTable`]); this keeps their state, and the
//! members' tokens and decks in the app's folder under `lounge/`.
//!
//! It opens nothing and draws nothing. A connection is a number: what it says is handed to [`LoungeHost::hear`], and what it
//! is to be told waits in [`LoungeHost::told`]. The app's own window is one of them, let in as the host.
//!
//! Ai at a room's table and in its log is `ai`'s, beside this.
//!
//! Where it does better than Kotlin's: whoever has been away for three minutes is let go of, and with them their name (B209);
//! the person's own seat keeps the library deck it was dealt from, so the game counts for that deck (B210); and a game's end
//! stands for ten seconds before it is written down, so a slip of the life points can be taken back (B211).

mod ai;
mod brought;
pub mod guests;
pub mod kept;

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};

use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::lounge::hosts_name;
use neue_core::duel::lounge::lounge_decks::{self, Kept as KeptDeck};
use neue_core::duel::lounge::lounge_match::{self, MatchScore};
use neue_core::duel::lounge::lounge_rules::{self, LoungeAsk, SetRoom};
use neue_core::duel::lounge::lounge_wire::{
    self, Chat, Checked, Deck as DeckSent, DeckList, DeckSave, Hi, LoungeWire, Marked, Refused, Rejected, Said, Seated,
    Side, Siding, State, Table, Welcome,
};
use neue_core::duel::lounge::lounge_words;
use neue_core::duel::lounge::room_table::{self, RoomTable, Viewer};
use neue_core::duel::lounge::rooms::{Lounge, NAMELESS, Room, Seat, beginning};
use neue_core::duel::net::duel_host;
use neue_core::duel::net::duel_wire::{self, Wire};
use neue_core::duel::net::net_match;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::record::duel_results::{self, DuelResult};
use neue_core::duel::verbs::{CardKind, DuelCatalog};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::sync::sha256::hex_text;
use neue_profile::DataRoot;
use serde_json::{Value, json};

use self::brought::Listed;
use super::speaker::Players;
use crate::free_id;
use crate::pages::duel::store::{Found, Kept, Store};

/// `HOST`: the person's own id: the computer the Lounge runs on.
pub const HOST: &str = "host";
/// How the line begins that a game's end is not written down yet: of use until it is, and stale in the next game's log.
pub(crate) const SLIP: &str = "The game is over. If that was a slip, take it back";
/// `TABLE`: who the table's own lines in a room are from.
pub const TABLE: &str = "table";
/// `MAX_SAY`: the longest line said.
const MAX_SAY: usize = 500;
/// `CHAT_KEEP`: how many lines a room keeps for whoever arrives.
const CHAT_KEEP: usize = 60;
/// How long somebody away keeps their place: as long as a seat in a duel is held for them.
const AWAY_MS: i64 = 3 * 60_000;
/// `GONE_MS`: how long somebody is away before their place is given to another in a full Lounge: a page whose line blinked is back by
/// then.
const GONE_MS: i64 = 60_000;
/// How long a game's end stands before it is written down.
const ENDS_MS: i64 = 10_000;
/// `SLEPT_MS`: how long without a tick of the door's clock is this computer asleep.
const SLEPT_MS: i64 = 30_000;
/// The most guests whose tokens are kept, for coming back to their decks.
const KNOWN: usize = 200;
const HOUR_MS: i64 = 60 * 60_000;
/// `KEEPS`: the most duels kept of an hour, however fast they are dealt and ended.
const KEEPS: usize = 60;
/// `NEW`: the most guests never seen before let in within an hour.
const NEW: usize = 20;
/// How long the order they were last here in waits to be written.
const STALE_MS: i64 = 60_000;
/// Where they are kept.
const MEMBERS: &str = "members.json";

/// A card by its passcode.
pub type Cards<'a> = &'a dyn Fn(CardId) -> Option<&'a Card>;
/// Rules for a legal deck: in words, and what is wrong with a deck under them.
pub type Rules<'a> = (&'a str, &'a dyn Fn(&Deck) -> Vec<String>);

/// What the host is told with each thing it is asked: the time, the cards, and what makes a deck legal.
pub struct Around<'a> {
    /// The time, in milliseconds.
    pub now: i64,
    /// The cards' names and kinds, for the log's words.
    pub catalog: &'a dyn DuelCatalog,
    /// The cards themselves, for the print of a deck a finished duel was played with; none where there are none.
    pub cards: Option<Cards<'a>>,
    /// The person's rules; none when nothing is checked.
    pub rules: Option<Rules<'a>>,
    /// Another number whenever a deck may check another way than it did.
    pub mark: u64,
    /// The cards that wear a mark by those rules, asked for once for every [`Self::mark`].
    pub marked: &'a dyn Fn() -> Vec<Marked>,
    /// Ai, on the person's own connection; none while Ai is off on their computer.
    pub ai: Option<Players<'a>>,
}

impl Around<'_> {
    fn words(&self) -> String {
        self.rules.map(|(words, _)| words.to_string()).unwrap_or_default()
    }

    fn issues(&self, deck: &Deck) -> Vec<String> {
        self.rules.map(|(_, check)| check(deck)).unwrap_or_default()
    }
}

/// What a connection is told; none lets it go.
pub type Told = (u64, Option<LoungeWire>);

/// A member kept across visits: their token is kept as its hash.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Known {
    id: String,
    nick: String,
    token: String,
    /// When they were last there; none for one kept by a version that did not write it.
    at: Option<i64>,
}

/// A match's decks at a room: as they were registered, and as they were last sided.
struct Decks {
    registered: Vec<Deck>,
    sided: [Option<Deck>; 2],
}

/// A duel's record as the Lounge keeps it: with which game of its match it was, and the decks brought to that (B1801, B1802).
fn of_the_lounge(result: DuelResult, score: Option<&MatchScore>, brought: &[Deck], around: &Around<'_>) -> DuelResult {
    let game = score.map_or(0, |s| s.games).saturating_add(1);
    DuelResult { kind: Some(duel_results::LOUNGE.into()), ..result.of_match(game, brought, around.cards) }
}

/// `LoungeHost`.
pub struct LoungeHost {
    files: Store,
    /// Numbers nobody can tell beforehand: a duel's seed and a member's token are made of them.
    chance: fn() -> u64,
    /// Who is here and the rooms.
    pub lounge: Lounge,
    tables: HashMap<String, RoomTable>,
    /// Each connection with the member it is, once it said hi.
    sessions: Vec<(u64, String)>,
    /// The place at a table each member was last told.
    seen: HashMap<String, Seated>,
    /// How much of the log each was sent.
    sent_to: HashMap<String, usize>,
    /// Whoever has their own Deck open on their screen: the duel and the seat it is open at, and nothing at any other.
    looks: HashMap<String, (String, i32)>,
    /// How much waits for each member, as their page says when they sit down: theirs at whatever seat they are, and kept while they are
    /// away. None for the default.
    windows: HashMap<String, String>,
    /// The last move each member asked for that was answered: kept while they are away, so that their page knows what was lost.
    heard: HashMap<String, i32>,
    /// Why that move was not made, where it was refused: the answer goes with a line that dies.
    unmade: HashMap<String, String>,
    /// When this computer was last known to be awake.
    awake: Option<i64>,
    /// The rooms whose table changed since everyone was told.
    dirty: BTreeSet<String>,
    known: Vec<Known>,
    /// Since when they stand in another order, or a name in it is another, than the file has: nothing anybody waits for.
    stale: Option<i64>,
    /// The file of them is there and is not one this version reads: it is left as it is.
    unread: bool,
    chats: HashMap<String, VecDeque<Said>>,
    decks: HashMap<String, Decks>,
    /// What each member's list last said of their decks, by member and by deck.
    infos: HashMap<String, HashMap<String, Listed>>,
    /// The cards that wear a mark, and by which rules; and by which each connection was last told of them.
    marked: Option<(u64, Vec<Marked>)>,
    marks_told: HashMap<u64, u64>,
    /// Duels written down already, by id.
    recorded: HashSet<String>,
    /// The duel at a room that has ended, and since when.
    ended: HashMap<String, (String, i64)>,
    /// Since when each member has been away.
    away: HashMap<String, i64>,
    /// When each guest never seen before was let in, for as long as an hour.
    new_lately: VecDeque<i64>,
    /// The duels kept within the hour, each with when; and whether it was said that no more are.
    kept_lately: VecDeque<(i64, String)>,
    keeps_none: bool,
    rooms_made: u32,
    told: Vec<Told>,
    /// Whom a connection's browser names by its cookie (B1474).
    came: HashMap<u64, String>,
    /// Whether the list of those known has changed since it was last asked for.
    known_anew: bool,
    ai: ai::RoomsAi,
    rooms: kept::RoomsKept,
    /// Duels put away, by the name they are kept under: for the replays.
    pub kept: Vec<(String, DuelGame)>,
    /// Duels that have ended: for the records.
    pub results: Vec<DuelResult>,
    /// What could not be kept, in words.
    pub unsaid: Vec<String>,
}

fn refused(reason: impl Into<String>) -> LoungeWire {
    LoungeWire::Refused(Refused { reason: reason.into() })
}

fn rejected(reason: &str) -> LoungeWire {
    LoungeWire::Rejected(Rejected { reason: reason.into() })
}

/// The table's own refusal, as the duel page hears it.
fn no_move(seq: i32, reason: impl Into<String>) -> LoungeWire {
    LoungeWire::Table(Table { wire: Wire::Refused(duel_wire::Refused { seq, reason: reason.into() }) })
}

fn codes(ids: &[CardId]) -> Vec<i32> {
    ids.iter().map(|id| id.0).collect()
}

fn cards(codes: &[i32]) -> Vec<CardId> {
    codes.iter().map(|code| CardId(*code)).collect()
}

/// A number in letters, as short as `toString(36)` makes it.
fn letters(mut n: u64) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[usize::try_from(n % 36).unwrap_or(0)]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    out.iter().rev().map(|b| char::from(*b)).collect()
}

/// A deck's id as it may name a file: ours are letters and digits.
fn plain(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl LoungeHost {
    /// A Lounge nobody is in, with the members and decks kept in the app's folder.
    pub fn new(root: Option<DataRoot>, chance: fn() -> u64) -> Self {
        let files = Store::under(root, "lounge");
        let (known, unread) = match files.read(MEMBERS, read_known) {
            Kept::None => (Vec::new(), false),
            Kept::Read(known) => (known, false),
            Kept::Unread => (Vec::new(), true),
        };
        let mut unsaid = Vec::new();
        if unread {
            unsaid.push(
                "The Lounge's list of guests cannot be read by this version. The file is left as it is, in lounge/members.json."
                    .to_string(),
            );
        }
        LoungeHost {
            files,
            chance,
            lounge: Lounge::default(),
            tables: HashMap::new(),
            sessions: Vec::new(),
            seen: HashMap::new(),
            sent_to: HashMap::new(),
            looks: HashMap::new(),
            windows: HashMap::new(),
            heard: HashMap::new(),
            unmade: HashMap::new(),
            awake: None,
            dirty: BTreeSet::new(),
            known,
            came: HashMap::new(),
            known_anew: true,
            stale: None,
            unread,
            chats: HashMap::new(),
            decks: HashMap::new(),
            infos: HashMap::new(),
            marked: None,
            marks_told: HashMap::new(),
            recorded: HashSet::new(),
            ended: HashMap::new(),
            away: HashMap::new(),
            new_lately: VecDeque::new(),
            kept_lately: VecDeque::new(),
            keeps_none: false,
            rooms_made: 0,
            told: Vec::new(),
            ai: ai::RoomsAi::default(),
            rooms: kept::RoomsKept::default(),
            kept: Vec::new(),
            results: Vec::new(),
            unsaid,
        }
    }

    /// What everyone is to be told since this was last asked, in the order it was said.
    pub fn told(&mut self) -> Vec<Told> {
        std::mem::take(&mut self.told)
    }

    /// The duel on a room's table.
    pub fn duel(&self, room: &str) -> Option<&DuelGame> {
        self.tables.get(room).map(|t| &t.game)
    }

    fn send(&mut self, to: u64, wire: LoungeWire) {
        self.told.push((to, Some(wire)));
    }

    fn shut(&mut self, session: u64) {
        self.told.push((session, None));
    }

    fn session_of(&self, member: &str) -> Option<u64> {
        self.sessions.iter().find(|(_, m)| m == member).map(|(s, _)| *s)
    }

    fn member_of(&self, session: u64) -> Option<String> {
        self.sessions.iter().find(|(s, _)| *s == session).map(|(_, m)| m.clone())
    }

    fn tell(&mut self, member: &str, wire: LoungeWire) {
        if let Some(session) = self.session_of(member) {
            self.send(session, wire);
        }
    }

    fn in_room(&self, room: Option<&str>) -> Vec<String> {
        let there = self.lounge.members.iter().filter(|m| m.room.as_deref() == room);
        there.map(|m| m.id.clone()).collect()
    }

    /// `shutdown()`: everyone told, and every room's duel kept.
    pub fn close(&mut self, around: &Around<'_>) {
        if self.stale.is_some() {
            self.write_known();
        }
        let rooms: Vec<String> = self.lounge.rooms.iter().map(|r| r.id.clone()).collect();
        self.close_ai(around);
        for room in rooms {
            self.note_ended(&room, around, true, false);
            self.put_away(&room, around);
        }
        let closed = format!("{} closed the Lounge", beginning(self.lounge.host()));
        for (session, _) in std::mem::take(&mut self.sessions) {
            self.send(session, rejected(&closed));
            self.shut(session);
        }
        self.lounge = Lounge::default();
        self.tables = HashMap::new();
        self.seen = HashMap::new();
        self.sent_to = HashMap::new();
        self.windows = HashMap::new();
        self.heard = HashMap::new();
        self.unmade = HashMap::new();
        self.awake = None;
        self.dirty = BTreeSet::new();
        self.chats = HashMap::new();
        self.decks = HashMap::new();
        self.ended = HashMap::new();
        self.away = HashMap::new();
        // Opened anew, by another passcode perhaps, it counts from nothing.
        self.new_lately.clear();
    }

    /// `after_a_sleep()`: this computer slept, its lid shut. Nobody could come back meanwhile, and the line through the tunnel is only now
    /// being laid again: whoever was away is away from now on, their seat held as long as any, and a game's end stands anew.
    fn after_a_sleep(&mut self, around: &Around<'_>) {
        let slept = self.awake.is_some_and(|at| around.now.saturating_sub(at) >= SLEPT_MS);
        self.awake = Some(around.now);
        if !slept {
            return;
        }
        for (_, since) in self.ended.values_mut() {
            *since = around.now;
        }
        let away: Vec<String> = self.away.keys().cloned().collect();
        for id in away {
            self.change(&LoungeAsk::Drop { id: id.clone(), now: around.now });
            self.away.insert(id, around.now);
        }
        self.waits_anew(around.now);
    }

    /// Time went by: seats held too long are let go of, and whoever has been away as long.
    pub fn tick(&mut self, around: &Around<'_>) {
        self.after_a_sleep(around);
        if self.stale.is_some_and(|since| around.now.saturating_sub(since) >= STALE_MS) {
            self.write_known();
        }
        let was = self.lounge.clone();
        self.change(&LoungeAsk::Tick { now: around.now });
        let late = |since: &i64| around.now.saturating_sub(*since) >= AWAY_MS;
        let gone: Vec<String> = self.away.iter().filter(|(_, since)| late(since)).map(|(id, _)| id.clone()).collect();
        for id in gone {
            // Someone whose seat is still held is not gone yet.
            if self.lounge.seat_of(&id).is_none() {
                self.away.remove(&id);
                self.windows.remove(&id);
                self.heard.remove(&id);
                self.unmade.remove(&id);
                self.change(&LoungeAsk::Leave { id });
            }
        }
        let ended: Vec<String> = self.ended.keys().cloned().collect();
        for room in ended {
            self.note_ended(&room, around, false, true);
        }
        if self.lounge != was || !self.dirty.is_empty() {
            self.push(around);
        }
    }

    // ---- what arrives

    /// `handle(s, w)`: what a connection said.
    pub fn hear(&mut self, session: u64, wire: LoungeWire, around: &Around<'_>) {
        self.after_a_sleep(around);
        if let LoungeWire::Hi(hi) = &wire {
            self.hi(session, hi, around);
            return self.push(around);
        }
        let Some(me) = self.member_of(session) else {
            return self.send(session, refused("Say hi first"));
        };
        if matches!(wire, LoungeWire::Beat) {
            return self.send(session, wire);
        }
        let by = me.clone();
        match wire {
            LoungeWire::Create(w) => {
                self.rooms_made += 1;
                let room_id = format!("r{}-{}", self.rooms_made, letters((self.chance)() >> 40));
                self.act(session, &LoungeAsk::Create { by, room_id, name: w.name });
            }
            LoungeWire::Enter(w) => drop(self.act(session, &LoungeAsk::Enter { by, room: w.room })),
            LoungeWire::Sit(w) => {
                let seat_of = |lounge: &Lounge| lounge.seat_of(&me).map(|(room, seat)| (room.id.clone(), seat));
                let was = seat_of(&self.lounge);
                let sits = self.act(session, &LoungeAsk::Sit { by, seat: w.seat, now: around.now, room: w.room });
                if sits && was != seat_of(&self.lounge) {
                    // Their page says it as they sit down; an older one only where it is not the usual.
                    self.windows.remove(&me);
                }
            }
            LoungeWire::Stand => drop(self.act(session, &LoungeAsk::Stand { by })),
            LoungeWire::Ready(w) => self.ready(session, &me, &w.deck, around),
            LoungeWire::Swap(w) => {
                let ask = match w.yes {
                    Some(yes) => LoungeAsk::AnswerSwap { by, yes },
                    None => LoungeAsk::AskSwap { by },
                };
                self.act(session, &ask);
            }
            LoungeWire::RoomSet(w) => {
                let set = SetRoom {
                    by,
                    room: w.room,
                    ai: w.ai,
                    public_only: w.public_only,
                    best_of: w.best_of,
                    legal_only: w.legal_only,
                    ai_strength: w.ai_strength,
                };
                if self.act(session, &LoungeAsk::SetRoom(set)) {
                    // Whoever watches is shown the table again by the room's new rule.
                    self.sent_to = HashMap::new();
                    self.dirty.extend(self.tables.keys().cloned());
                }
            }
            LoungeWire::Side(w) => self.side(session, &me, &w, around),
            LoungeWire::Close(w) => self.close_room(session, &me, &w.room, around),
            LoungeWire::Kick(w) => self.kick(session, &me, &w.who),
            LoungeWire::Say(w) => self.say(&me, &w.text, around),
            LoungeWire::Decks => self.send_decks(session, &me, around),
            LoungeWire::Check(w) => self.check(session, &me, &w.text, around),
            LoungeWire::DeckGet(w) => {
                let sent = match self.read_deck(&me, &w.id) {
                    Some(kept) => LoungeWire::Deck(DeckSent { id: w.id, name: kept.name, text: kept.text, said: None }),
                    None => refused("That deck is gone"),
                };
                self.send(session, sent);
            }
            LoungeWire::DeckSave(w) => self.save_deck(session, &me, &w, around),
            LoungeWire::DeckDelete(w) => {
                if let Some(Err(why)) = deck_file(&me, &w.id).map(|file| self.files.remove(&file)) {
                    self.send(session, refused(format!("That deck could not be deleted: {why}")));
                }
                self.send_decks(session, &me, around);
            }
            LoungeWire::End => self.end(session, &me, around),
            LoungeWire::AiSeat(w) => self.seat_ai(session, &me, &w, around),
            LoungeWire::AskAi(w) => self.ask_ai(session, &me, &w, around),
            LoungeWire::Table(w) if matches!(w.wire, Wire::Look(_) | Wire::SetWindows(_)) => {
                return self.own_table(session, &me, &w.wire, around);
            }
            LoungeWire::Table(w) => self.table(session, &me, w.wire, around),
            LoungeWire::Bye => return self.gone(session, around),
            _ => {}
        }
        self.push(around);
    }

    fn hi(&mut self, session: u64, w: &Hi, around: &Around<'_>) {
        if w.proto != lounge_wire::PROTO {
            let ours = lounge_wire::PROTO;
            let why =
                format!("This page is another version of the Lounge ({}, the host's {ours}). Reload it.", w.proto);
            self.send(session, rejected(&why));
            return self.shut(session);
        }
        // What the page kept itself goes first: it is the newer.
        let given = w.token.clone().or_else(|| self.came.get(&session).cloned());
        let hash = given.as_deref().map(hex_text);
        let back = self.known.iter().find(|k| Some(&k.token) == hash.as_ref()).cloned();
        let id = match &back {
            Some(back) => back.id.clone(),
            None => format!("m{}", letters((self.chance)() >> 1)),
        };
        if back.is_none() && kotlin::is_blank(&w.nick) {
            return self.send(session, refused("Type a name first"));
        }
        let token = match (&back, &given) {
            (Some(_), Some(token)) => token.clone(),
            _ => letters((self.chance)() >> 1) + &letters((self.chance)() >> 1),
        };
        let was = back.as_ref().map(|k| k.nick.clone()).unwrap_or_default();
        let nick = if kotlin::is_blank(&w.nick) { was } else { w.nick.clone() };
        let nick = if back.is_some() { lounge_rules::again(&self.lounge, &id, &nick) } else { nick };
        while self.new_lately.front().is_some_and(|at| around.now.saturating_sub(*at) >= HOUR_MS) {
            self.new_lately.pop_front();
        }
        if back.is_none() && self.new_lately.len() >= NEW {
            let why =
                "Many new guests came within the hour: try again later. Whoever was here before comes in as ever.";
            return self.send(session, refused(why));
        }
        if back.is_none() && !self.room_for_another() {
            let why = format!("The Lounge keeps no more guests. Ask {} to let someone go.", self.lounge.host());
            return self.send(session, refused(why));
        }
        // A seat whose time ran out this moment is let go before anyone is back in it.
        self.change(&LoungeAsk::Tick { now: around.now });
        self.makes_room(&id, around.now);
        if !self.act(session, &LoungeAsk::Join { id: id.clone(), nick, host: false }) {
            return;
        }
        self.away.remove(&id);
        // The same connection as someone else: whoever it was is away now.
        if let Some(other) = self.member_of(session).filter(|m| *m != id) {
            self.leaves(&other, around);
        }
        // One connection a member: an older one (another tab) is let go of.
        if let Some(older) = self.session_of(&id).filter(|s| *s != session) {
            self.send(older, rejected(super::guest::ELSEWHERE));
            self.shut(older);
        }
        self.sessions.retain(|(s, m)| *m != id && *s != session);
        self.sessions.push((session, id.clone()));
        self.seen.remove(&id);
        let nick = self.lounge.member(&id).map(|m| m.nick.clone()).unwrap_or_default();
        self.known.retain(|k| k.id != id);
        self.known.push(Known { id: id.clone(), nick, token: hex_text(&token), at: Some(around.now) });
        // Someone new is written down before they are told their token. That someone is back is not worth the disk each time
        // they say hi, as often as they like.
        if back.is_some() {
            self.stale = self.stale.or(Some(around.now));
        } else {
            self.new_lately.push_back(around.now);
            self.write_known();
        }
        self.send(session, LoungeWire::Welcome(Welcome { you: id, token, proto: lounge_wire::PROTO }));
    }

    /// In a full Lounge, whoever holds no seat and has been away for longer than a line blinks makes room for `id`: one who keeps
    /// no deck here first, then the longest away.
    fn makes_room(&mut self, id: &str, now: i64) {
        if self.lounge.member(id).is_some() || self.lounge.members.len() < lounge_rules::MAX_MEMBERS {
            return;
        }
        let mut gone: Vec<(&String, &i64)> = self
            .away
            .iter()
            .filter(|(id, since)| now.saturating_sub(**since) >= GONE_MS && self.lounge.seat_of(id).is_none())
            .collect();
        gone.sort_by_key(|(id, since)| (**since, (*id).clone()));
        let none = gone.iter().find(|(id, _)| self.deck_ids(id).is_empty());
        if let Some(id) = none.or(gone.first()).map(|(id, _)| (*id).clone()) {
            self.away.remove(&id);
            self.windows.remove(&id);
            self.heard.remove(&id);
            self.unmade.remove(&id);
            self.change(&LoungeAsk::Leave { id });
        }
    }

    /// `hostJoin(s, nick)`: the app's own window, let in as the host with no token or passcode: it is the person's computer.
    pub fn host_joins(&mut self, session: u64, nick: &str, around: &Around<'_>) {
        // One typed before anybody saw to what fits, or on another device, too.
        let mut nick = hosts_name::fitting(nick);
        if nick.is_empty() {
            nick = NAMELESS.into();
        }
        if self.act(session, &LoungeAsk::Join { id: HOST.into(), nick, host: true }) {
            self.sessions.retain(|(_, m)| m != HOST);
            self.sessions.push((session, HOST.into()));
            self.seen.remove(HOST);
            let welcome = Welcome { you: HOST.into(), token: String::new(), proto: lounge_wire::PROTO };
            self.send(session, LoungeWire::Welcome(welcome));
            self.push(around);
        }
    }

    /// `dropped(s)`: the connection went.
    pub fn gone(&mut self, session: u64, around: &Around<'_>) {
        self.came.remove(&session);
        self.marks_told.remove(&session);
        let Some(id) = self.member_of(session) else { return };
        self.after_a_sleep(around);
        self.leaves(&id, around);
        self.push(around);
    }

    /// A member with no connection any more: away, and a seat of theirs in a duel held.
    fn leaves(&mut self, id: &str, around: &Around<'_>) {
        self.sessions.retain(|(_, m)| m != id);
        self.seen.remove(id);
        self.sent_to.remove(id);
        self.away.insert(id.to_string(), around.now);
        if let Some(known) = self.known.iter_mut().find(|k| k.id == id) {
            known.at = Some(around.now);
            self.stale = self.stale.or(Some(around.now));
        }
        self.change(&LoungeAsk::Drop { id: id.into(), now: around.now });
    }

    /// `act(s, ask)`: made if the rules allow it; else the asker is told why. Whether it was.
    fn act(&mut self, session: u64, ask: &LoungeAsk) -> bool {
        match lounge_rules::apply(&self.lounge, ask) {
            Ok(next) => {
                self.lounge = next;
                true
            }
            Err(why) => {
                self.send(session, refused(why));
                false
            }
        }
    }

    fn change(&mut self, ask: &LoungeAsk) {
        if let Ok(next) = lounge_rules::apply(&self.lounge, ask) {
            self.lounge = next;
        }
    }

    fn kick(&mut self, session: u64, me: &str, who: &str) {
        if !self.act(session, &LoungeAsk::Kick { by: me.into(), who: who.into() }) {
            return;
        }
        self.forgets(who, &format!("{} asked you to leave", beginning(self.lounge.host())));
    }

    /// Nothing kept of somebody any more but their decks: whoever is here is told `why` and sent away.
    fn forgets(&mut self, who: &str, why: &str) {
        if let Some(theirs) = self.session_of(who) {
            self.send(theirs, rejected(why));
            self.shut(theirs);
        }
        self.sessions.retain(|(_, m)| m != who);
        self.seen.remove(who);
        self.away.remove(who);
        self.windows.remove(who);
        self.heard.remove(who);
        self.unmade.remove(who);
        self.known.retain(|k| k.id != who);
        self.write_known();
    }

    fn close_room(&mut self, session: u64, me: &str, room: &str, around: &Around<'_>) {
        let was = self.lounge.clone();
        if !self.act(session, &LoungeAsk::Close { by: me.into(), room: room.into() }) {
            return;
        }
        // The duel is kept under the room's name, so while there is one.
        let without = std::mem::replace(&mut self.lounge, was);
        self.stop_ai(room);
        self.note_ended(room, around, true, false);
        self.put_away(room, around);
        self.stop_talk(room);
        self.lounge = without;
        self.chats.remove(room);
        self.decks.remove(room);
    }

    fn say(&mut self, me: &str, text: &str, around: &Around<'_>) {
        let text: String = lounge_words::plain(text).chars().take(MAX_SAY).collect();
        let Some(m) = self.lounge.member(me).filter(|_| !text.is_empty()) else { return };
        self.post(&Said { from: me.into(), nick: m.nick.clone(), text, room: m.room.clone(), at: around.now });
    }

    /// `post(said)`: to everyone where it was said, and kept for whoever comes after.
    fn post(&mut self, said: &Said) {
        let kept = self.chats.entry(said.room.clone().unwrap_or_default()).or_default();
        kept.push_back(said.clone());
        while kept.len() > CHAT_KEEP {
            kept.pop_front();
        }
        for member in self.in_room(said.room.as_deref()) {
            self.tell(&member, LoungeWire::Said(said.clone()));
        }
    }

    /// `roomSay(roomId, text)`: a line from the table to everyone in a room.
    fn room_says(&mut self, room: &str, text: String, around: &Around<'_>) {
        let (from, nick) = (TABLE.into(), lounge_words::TABLE.into());
        self.post(&Said { from, nick, text, room: Some(room.into()), at: around.now });
    }
}

/// The rooms' duels.
impl LoungeHost {
    fn ready(&mut self, session: u64, me: &str, deck: &str, around: &Around<'_>) {
        let Some(kept) = self.read_deck(me, deck) else { return self.send(session, refused("That deck is gone")) };
        let read = lounge_decks::read(&kept.text);
        let why = match &read {
            None => Some("That deck could not be read".to_string()),
            Some(d) if d.main.is_empty() => Some("Bring a deck with a Main Deck".to_string()),
            Some(d) => lounge_decks::too_large(d).or_else(|| self.not_legal_here(me, d, around)),
        };
        if let Some(why) = why {
            return self.send(session, refused(why));
        }
        if self.act(session, &LoungeAsk::Ready { by: me.into(), deck: deck.into(), deck_name: kept.name }) {
            let room = self.lounge.seat_of(me).filter(|(room, _)| room.can_start()).map(|(room, _)| room.id.clone());
            if let Some(room) = room {
                self.start(&room, around);
            }
        }
    }

    /// `start(roomId)`: the room's next duel dealt.
    fn start(&mut self, room_id: &str, around: &Around<'_>) {
        let Some(room) = self.lounge.room(Some(room_id)).cloned() else { return };
        let plays = room.seats.iter().any(|seat| seat.ai);
        if let Some(why) = plays.then(|| self.ai_unavailable(around)).flatten() {
            return self.room_says(room_id, format!("Ai cannot sit down to play: {why}"), around);
        }
        // A match's later games deal the decks as sided, the loser's choice going first; game one reads the kept decks.
        let score = room.score.clone().filter(lounge_match::ready);
        let mut seats = Vec::new();
        let mut registered = Vec::new();
        for (i, seat) in room.seats.iter().enumerate() {
            // Ai plays the deck of whoever sat it down.
            let of_ai = seat.ai_deck_of.as_deref().filter(|_| seat.ai);
            let Some(member) = seat.member.as_deref().or(of_ai) else { return };
            let kept = seat.deck.as_deref().and_then(|deck| self.read_deck(member, deck));
            let sided =
                self.decks.get(room_id).filter(|_| score.is_some()).and_then(|decks| {
                    decks.sided.get(i).cloned().flatten().or_else(|| decks.registered.get(i).cloned())
                });
            let read = || lounge_decks::read(&kept.as_ref()?.text).filter(|d| lounge_decks::too_large(d).is_none());
            let Some(deck) = sided.or_else(read) else {
                return self.room_says(room_id, format!("The deck at seat {} could not be read", i + 1), around);
            };
            seats.push(SeatSetup {
                name: match &around.ai {
                    Some(players) if seat.ai => players.name().to_string(),
                    _ => self.lounge.member(member).map_or("Player".to_string(), |m| m.nick.clone()),
                },
                main: codes(&deck.main),
                extra: codes(&deck.extra),
                // Only the person's own: no one else has a library here.
                deck_id: kept.and_then(|kept| kept.library).filter(|_| seat.member.as_deref() == Some(HOST)),
                deck_name: seat.deck_name.clone(),
            });
            registered.push(deck);
        }
        if score.is_none() && self.not_dealt(&room, &registered, around) {
            return;
        }
        let header = DuelHeader {
            // Its record is a file of this name: two rooms dealt in one millisecond have one each (B1271).
            id: free_id::at(
                around.now,
                |id| self.tables.values().any(|t| t.game.header.id == id),
                |at| format!("lounge-{at}"),
            ),
            seed: (self.chance)().cast_signed(),
            seats,
            created: around.now,
            first: score.as_ref().map_or(0, lounge_match::first_next),
            opening_roll: score.is_none(),
            ..DuelHeader::default()
        };
        let table = match RoomTable::start(&header, around.now) {
            Ok(table) => table,
            Err(thrown) => {
                return self.room_says(room_id, format!("The duel could not be dealt: {}", thrown.what), around);
            }
        };
        self.stop_ai(room_id);
        self.tables.insert(room_id.into(), table);
        self.ended.remove(room_id);
        if let Some(score) = score {
            let first = usize::try_from(header.first).ok().and_then(|i| header.seats.get(i));
            let first = first.map(|s| s.name.clone()).unwrap_or_default();
            let game = score.games + 1;
            let next = MatchScore { siding: false, sided: vec![false, false], ..score };
            self.change(&LoungeAsk::Match { room: room_id.into(), score: Some(next) });
            self.room_says(room_id, format!("Game {game}: {first} goes first"), around);
        } else {
            // The decks registered for the match: what each player sides from.
            self.decks.insert(room_id.into(), Decks { registered, sided: [None, None] });
        }
        self.change(&LoungeAsk::Playing { room: room_id.into(), on: true });
        for member in self.in_room(Some(room_id)) {
            self.sent_to.remove(&member);
        }
        self.dirty.insert(room_id.into());
    }

    /// The room's rule once more, on the very decks to be dealt: a deck may be another since it was readied, or the rule newer. Its
    /// player keeps the seat, and is told alone which deck and why; Ai stands up from one it may not play. Whether any was not
    /// one of the room's.
    fn not_dealt(&mut self, room: &Room, decks: &[Deck], around: &Around<'_>) -> bool {
        let not: Vec<_> = decks.iter().map(|deck| only_legal(room, deck, around)).collect();
        if not.iter().all(Option::is_none) {
            return false;
        }
        for (i, why) in not.into_iter().enumerate() {
            let (Some(why), Some(seat)) = (why, room.seats.get(i)) else { continue };
            if let Some(member) = seat.member.as_ref().or(seat.ai_deck_of.as_ref()) {
                self.tell(member, refused(format!("{}: {why}", seat.deck_name)));
            }
            let theirs = self.lounge.rooms.iter_mut().find(|r| r.id == room.id).and_then(|r| r.seats.get_mut(i));
            if let Some(theirs) = theirs {
                *theirs = if seat.ai { Seat::default() } else { Seat { ready: false, ..seat.clone() } };
            }
        }
        self.room_says(
            &room.id,
            "Not dealt: a deck is not one this room takes. Its player knows which.".into(),
            around,
        );
        true
    }

    fn end(&mut self, session: u64, me: &str, around: &Around<'_>) {
        let Some(m) = self.lounge.member(me).cloned() else { return };
        let Some(room) = self.lounge.room(m.room.as_deref()).cloned() else {
            return self.send(session, refused("Go into a room first"));
        };
        // A table with nobody at it has no player to end its duel: anyone watching may.
        let people = room.seats.iter().any(|s| s.member.is_some());
        if room.seated(me).is_none() && !m.host && people {
            let why = format!("Only a player at the table, or {}, ends the duel", self.lounge.host());
            return self.send(session, refused(why));
        }
        self.stop_ai(&room.id);
        self.note_ended(&room.id, around, true, false);
        self.put_away(&room.id, around);
        // Ending is ending the match too, mid-game or between games.
        let score = room.score.as_ref();
        let in_match = room.siding() || score.is_some_and(|s| s.best_of > 1 && !s.over());
        self.change(&LoungeAsk::Playing { room: room.id.clone(), on: false });
        self.change(&LoungeAsk::Match { room: room.id.clone(), score: None });
        self.decks.remove(&room.id);
        let text = if in_match { "ended the match" } else { "ended the duel" }.to_string();
        self.post(&Said { from: me.into(), nick: m.nick, text, room: Some(room.id), at: around.now });
    }

    /// `notLegalHere(member, deck)`: why a deck cannot be readied in a room that takes only legal ones.
    fn not_legal_here(&self, member: &str, deck: &Deck, around: &Around<'_>) -> Option<String> {
        only_legal(self.lounge.room(self.lounge.member(member)?.room.as_deref())?, deck, around)
    }

    fn check(&mut self, session: u64, me: &str, text: &str, around: &Around<'_>) {
        // By other rules than the list on their page was sent under: what the cards wear goes with it.
        if self.marks_told.get(&session) != Some(&around.mark) {
            self.send_decks(session, me, around);
        }
        let issues = match lounge_decks::read(text) {
            None => vec!["This is not a deck yet".to_string()],
            // One too large for the table is told that alone: its thousands of cards are not gone through on the window's thread.
            Some(deck) => lounge_decks::too_large(&deck).map_or_else(|| around.issues(&deck), |large| vec![large]),
        };
        self.send(session, LoungeWire::Checked(Checked { issues, rules: around.words() }));
    }

    /// `gameOver(roomId, g, winner)`: the match's score moves on, and unless that settles it the table is put away and the
    /// players side for the next game, the loser choosing who goes first.
    fn game_over(&mut self, room_id: &str, winner: Option<i32>, around: &Around<'_>) {
        let Some(game) = self.tables.get(room_id).map(|t| t.game.clone()) else { return };
        let score = self.lounge.room(Some(room_id)).and_then(|r| r.score.clone());
        let Some(score) = score.filter(|s| s.best_of > 1 && !s.over()) else { return };
        let after = lounge_match::after(&score, winner, duel_results::first_seat(&game.header, &game.state));
        self.change(&LoungeAsk::Match { room: room_id.into(), score: Some(after.clone()) });
        let names: Vec<String> = game.header.seats.iter().map(|s| s.name.clone()).collect();
        let words = lounge_match::words(&after, &names);
        if !after.siding {
            return self.room_says(room_id, words, around);
        }
        self.stop_ai(room_id);
        self.put_away(room_id, around);
        self.change(&LoungeAsk::Playing { room: room_id.into(), on: false });
        self.change(&LoungeAsk::AiSided { room: room_id.into() });
        let chooser = after.chooser.and_then(|c| usize::try_from(c).ok()).and_then(|c| names.get(c));
        let chooser = chooser.map_or("the loser", String::as_str);
        self.room_says(room_id, format!("{words}. Side your decks; {chooser} chooses who goes first."), around);
        let seats = self.lounge.room(Some(room_id)).map(|r| r.seats.clone()).unwrap_or_default();
        for (i, seat) in seats.iter().enumerate() {
            if let (Some(member), Some(siding)) = (&seat.member, self.siding_for(room_id, i)) {
                self.tell(member, LoungeWire::Siding(siding));
            }
        }
        // Ai at both seats has nothing to side: the next game is dealt at once.
        let score = self.lounge.room(Some(room_id)).and_then(|r| r.score.as_ref());
        if score.is_some_and(lounge_match::ready) {
            self.start(room_id, around);
        }
    }

    /// `sidingFor(roomId, seat)`: what a seat sides from for the next game; none when it is not siding, or has.
    fn siding_for(&self, room_id: &str, seat: usize) -> Option<Siding> {
        let score = self.lounge.room(Some(room_id))?.score.as_ref()?;
        if !score.siding || score.sided.get(seat).copied().unwrap_or(true) {
            return None;
        }
        let decks = self.decks.get(room_id)?;
        let deck = decks.sided.get(seat).and_then(Option::as_ref).or_else(|| decks.registered.get(seat))?;
        Some(Siding {
            room: room_id.into(),
            game: score.game(),
            main: codes(&deck.main),
            extra: codes(&deck.extra),
            side: codes(&deck.side),
            choose: score.chooser.and_then(|c| usize::try_from(c).ok()) == Some(seat),
        })
    }

    fn side(&mut self, session: u64, me: &str, w: &Side, around: &Around<'_>) {
        let Some((room, seat)) = self.lounge.seat_of(me).map(|(room, seat)| (room.clone(), seat)) else {
            return self.send(session, refused("Sit down first"));
        };
        if !room.siding() {
            return self.send(session, refused("Siding is between the games of a match"));
        }
        let Some(kept) = self.decks.get(&room.id).and_then(|d| d.registered.get(seat)) else {
            return self.send(session, refused("This match's decks are gone: end it and start again"));
        };
        let proposed = Deck { main: cards(&w.main), extra: cards(&w.extra), side: cards(&w.side) };
        let extra = |id: CardId| around.catalog.info(id.0).map(|info| info.kind == CardKind::ExtraMonster);
        if let Some(why) = net_match::check(kept, &proposed, &extra) {
            return self.send(session, refused(why));
        }
        if !self.act(session, &LoungeAsk::Sided { by: me.into(), first: w.first }) {
            return;
        }
        if let Some(theirs) = self.decks.get_mut(&room.id).and_then(|d| d.sided.get_mut(seat)) {
            *theirs = Some(proposed);
        }
        let score = self.lounge.room(Some(&room.id)).and_then(|r| r.score.as_ref());
        if score.is_some_and(lounge_match::ready) {
            self.start(&room.id, around);
        }
    }

    /// `noteEnded(roomId, moveOn)`: a room's duel written down once it has ended: once its end has stood for a while, or at
    /// once when somebody put it away (`now`).
    fn note_ended(&mut self, room_id: &str, around: &Around<'_>, now: bool, move_on: bool) {
        let Some(game) = self.tables.get(room_id).map(|t| &t.game) else {
            self.ended.remove(room_id);
            return;
        };
        let id = game.header.id.clone();
        if self.recorded.contains(&id) {
            return;
        }
        let Some(result) = duel_results::of(game, around.now, &id, false, None, around.cards) else {
            // Taken back, or not over yet.
            self.ended.remove(room_id);
            return;
        };
        let since = self.ended.get(room_id).filter(|(ended, _)| *ended == id).map(|(_, since)| *since);
        match since {
            _ if now => {}
            None => {
                self.ended.insert(room_id.into(), (id, around.now));
                let seconds = ENDS_MS / 1000;
                let text = format!("{SLIP} within {seconds} seconds: Ctrl Z, or /undo in the log.");
                return self.room_says(room_id, text, around);
            }
            Some(since) if around.now.saturating_sub(since) < ENDS_MS => return,
            Some(_) => {}
        }
        self.ended.remove(room_id);
        self.recorded.insert(id.clone());
        self.room_changed(room_id);
        let winner = result.winner;
        if self.keeps(&id, around.now) {
            let score = self.lounge.room(Some(room_id)).and_then(|r| r.score.as_ref());
            let brought = self.decks.get(room_id).map(|d| d.registered.as_slice()).unwrap_or_default();
            self.results.push(of_the_lounge(result, score, brought, around));
        }
        if move_on {
            self.game_over(room_id, winner, around);
        }
    }

    /// `keeps(id)`: whether a duel is kept, as a record and as a replay: both or neither.
    fn keeps(&mut self, id: &str, now: i64) -> bool {
        if self.kept_lately.iter().any(|(_, kept)| kept == id) {
            return true;
        }
        while self.kept_lately.front().is_some_and(|(at, _)| now.saturating_sub(*at) >= HOUR_MS) {
            self.kept_lately.pop_front();
        }
        let kept = self.kept_lately.len() < KEEPS;
        if kept {
            self.kept_lately.push_back((now, id.to_string()));
        } else if !self.keeps_none {
            self.unsaid.push(format!(
                "More than {KEEPS} duels were played in the Lounge within an hour: the rest of them are not kept among your \
                 replays and records."
            ));
        }
        self.keeps_none = !kept;
        kept
    }

    /// `keepGame(roomId, t)`: a room's table put away, and its duel kept when anything was done in it.
    fn put_away(&mut self, room_id: &str, around: &Around<'_>) {
        self.ended.remove(room_id);
        let Some(RoomTable { game, .. }) = self.tables.remove(room_id) else { return };
        if game.cursor <= game.floor {
            return;
        }
        if !self.keeps(&game.header.id, around.now) {
            let words = format!("This duel is not kept: more than {KEEPS} were played here within an hour.");
            return self.room_says(room_id, words, around);
        }
        let room = self.lounge.room(Some(room_id)).map_or("room", |r| r.name.as_str());
        self.kept.push((kept::replay_name(room, &game), game));
    }

    /// Every seat of a duel is asked about as much as whoever sits there chose: a seat may be another's since.
    fn asks_as_chosen(&mut self) {
        for (room, t) in &mut self.tables {
            let Some(room) = self.lounge.room(Some(room.as_str())) else { continue };
            for (seat, was) in room.seats.iter().zip(t.windows.iter_mut()) {
                let theirs = seat.member.as_ref().and_then(|member| self.windows.get(member));
                let theirs = theirs.map_or(duel_wire::ACTIVATIONS, String::as_str);
                if was != theirs {
                    *was = theirs.to_string();
                }
            }
        }
    }

    /// What a player sets for their own screen alone: how much waits for them, which nobody is sent, and their own Deck laid open
    /// or shut, which they are answered. Said again, it is nothing: nobody has the table worked out for them by it.
    fn own_table(&mut self, session: u64, me: &str, wire: &Wire, around: &Around<'_>) {
        // Said as they sit down, before there is a duel (B1289).
        if let Wire::SetWindows(w) = wire {
            if duel_wire::ALL.contains(&w.windows.as_str()) {
                self.windows.insert(me.into(), w.windows.clone());
            }
            return self.asks_as_chosen();
        }
        // A Deck shut where no duel is on is nothing to refuse.
        let shut = matches!(wire, Wire::Look(look) if !look.open);
        let Some((room, seat)) = self.lounge.seat_of(me).map(|(room, seat)| (room.id.clone(), seat)) else {
            return if shut { drop(self.looks.remove(me)) } else { self.send(session, no_move(0, "Sit down to play")) };
        };
        let Some(t) = self.tables.get(&room) else {
            if shut {
                return drop(self.looks.remove(me));
            }
            let why = "No duel is on at this table yet: both players get ready";
            return self.send(session, no_move(0, why));
        };
        let seat = i32::try_from(seat).unwrap_or(0);
        let look = match wire {
            Wire::Look(look) => look.open.then(|| (t.game.header.id.clone(), seat)),
            _ => return,
        };
        if self.looks.get(me) != look.as_ref() {
            match look {
                Some(at) => drop(self.looks.insert(me.to_string(), at)),
                None => drop(self.looks.remove(me)),
            }
            self.send_table(&room, around, Some(me));
        }
    }

    /// A move of theirs refused, and why: kept, to be said again to whoever's line died before it came.
    fn no(&mut self, session: u64, me: &str, number: i32, why: &str) {
        if number > 0 {
            self.unmade.insert(me.into(), why.into());
        }
        self.send(session, no_move(number, why));
    }

    fn table(&mut self, session: u64, me: &str, wire: Wire, around: &Around<'_>) {
        // Answered, whichever way: a move refused here can be asked again.
        let number = if let Wire::Intent(w) = &wire { w.seq } else { 0 };
        if number > 0 {
            self.heard.insert(me.to_string(), number);
            self.unmade.remove(me);
        }
        let Some((room, seat)) = self.lounge.seat_of(me).map(|(room, seat)| (room.clone(), seat)) else {
            return self.no(session, me, number, "Sit down to play");
        };
        let Some(t) = self.tables.get(&room.id) else {
            let why = "No duel is on at this table yet: both players get ready";
            return self.no(session, me, number, why);
        };
        let before = t.game.cursor;
        // Ai's move is being made on this table this moment: a person's waits for it, so neither is lost.
        if self.ai_moving(&room.id) {
            let name = around.ai.as_ref().map_or("Ai", |players| players.name());
            return self.no(session, me, number, &format!("A moment: {name} is moving"));
        }
        let seat = i32::try_from(seat).unwrap_or(0);
        let next = match wire {
            Wire::Intent(w) => {
                let by = Provenance { by: Provenance::GUEST.into(), ..Provenance::default() };
                match t.intent(seat, &w, around.now, &by, Some(around.catalog)) {
                    Ok(made) => {
                        if let Some(why) = made.refused {
                            self.no(session, me, w.seq, &why);
                        }
                        made.table
                    }
                    Err(thrown) => return self.no(session, me, w.seq, thrown.what),
                }
            }
            Wire::TakeBack(w) if w.ask => t.ask_take_back(seat),
            Wire::TakeBack(w) => {
                let asker = t.take_back_from.and_then(|s| usize::try_from(s).ok());
                let made = match t.answer_take_back(seat, w.yes) {
                    Ok(made) => made,
                    Err(thrown) => return self.send(session, no_move(0, thrown.what)),
                };
                // Words said since the move stand before it now: everyone is sent the log from there again.
                let same = made.table.game.shared_with(&t.game);
                for member in self.in_room(Some(&room.id)) {
                    if let Some(sent) = self.sent_to.get_mut(&member) {
                        *sent = same.min(*sent);
                    }
                }
                // Whoever asked hears the no, or why it could not be done; whoever answers knows already.
                let asker = asker.and_then(|i| room.seats.get(i)).and_then(|s| s.member.clone());
                if let (Some(why), Some(asker)) = (made.refused, asker) {
                    self.tell(&asker, no_move(0, why));
                }
                made.table
            }
            _ => return,
        };
        let nearly = before < room_table::NEARLY && next.game.cursor >= room_table::NEARLY;
        self.tables.insert(room.id.clone(), next);
        if nearly {
            self.room_says(&room.id, room_table::NEARLY_WORDS.into(), around);
        }
        self.dirty.insert(room.id);
    }

    // ---- what goes out

    /// `push()`: everyone sent what changed: the Lounge, each member's place at the table, and each room's duel as each member
    /// there may see it: the whole log to whoever just sat down or came back, only the new lines to everyone else.
    fn push(&mut self, around: &Around<'_>) {
        self.see_who_is_back();
        self.asks_as_chosen();
        self.drive_ai(around);
        // A duel the table has ended is written down once, whether or not anyone presses End.
        for room in self.dirty.clone() {
            self.note_ended(&room, around, false, true);
        }
        // Another game of a match may have been dealt by that.
        self.asks_as_chosen();
        self.drive_ai(around);
        // Whether Ai can play here at all, said to everyone: a room that allows it is no use if this computer cannot.
        let lounge = Lounge { ai_off: self.ai_unavailable(around), ..self.lounge.clone() };
        for (session, _) in self.sessions.clone() {
            self.send(session, LoungeWire::State(State { lounge: lounge.clone() }));
        }
        for (session, id) in self.sessions.clone() {
            let Some(member) = self.lounge.member(&id) else { continue };
            let room = self.lounge.room(member.room.as_deref());
            let seat = room.and_then(|r| r.seated(&id));
            let seated = Seated {
                room: room.map(|r| r.id.clone()),
                seat: seat.and_then(|s| i32::try_from(s).ok()),
                public_only: room.is_some_and(|r| r.public_only),
            };
            if self.seen.get(&id) == Some(&seated) {
                continue;
            }
            self.seen.insert(id.clone(), seated.clone());
            let room = seated.room.clone();
            self.send(session, LoungeWire::Seated(seated));
            if let Some(room) = &room {
                let talk = self.talk_for(&id, room);
                self.send(session, LoungeWire::Talk(talk));
                if let Some(siding) = seat.and_then(|seat| self.siding_for(room, seat)) {
                    self.send(session, LoungeWire::Siding(siding));
                }
                self.dirty.insert(room.clone());
            }
            // What was said here lately, so no one walks into a silent room.
            let said = self.chats.get(room.as_deref().unwrap_or_default());
            let lines = said.map(|said| said.iter().cloned().collect()).unwrap_or_default();
            self.send(session, LoungeWire::Chat(Chat { room, lines }));
            self.sent_to.remove(&id);
            self.looks.remove(&id);
        }
        for room_id in std::mem::take(&mut self.dirty) {
            self.room_changed(&room_id);
            self.send_table(&room_id, around, None);
        }
    }

    /// The table sent to everybody at it, or to one of them alone.
    fn send_table(&mut self, room_id: &str, around: &Around<'_>, one: Option<&str>) {
        let (Some(t), Some(room)) = (self.tables.get(room_id), self.lounge.room(Some(room_id))) else { return };
        let mut updates = Vec::new();
        for (session, id) in &self.sessions {
            if one.is_some_and(|one| one != id)
                || self.lounge.member(id).is_none_or(|m| m.room.as_deref() != Some(room_id))
            {
                continue;
            }
            let viewer = match room.seated(id).and_then(|seat| i32::try_from(seat).ok()) {
                Some(seat) => Viewer::Seat(seat),
                None => Viewer::Watcher { public_only: room.public_only },
            };
            let from = self.sent_to.get(id).copied().unwrap_or(0);
            let heard = Some(self.heard.get(id).copied().unwrap_or(0));
            let unmade = self.unmade.get(id).cloned();
            let looks =
                |seat: i32| self.looks.get(id).is_some_and(|(duel, at)| (duel, *at) == (&t.game.header.id, seat));
            let deck = match viewer {
                Viewer::Seat(seat) if looks(seat) => Some(duel_host::deck(&t.game.state, seat, around.catalog)),
                _ => None,
            };
            let update = t.update(viewer, from, around.catalog).map(|u| duel_wire::Update { heard, unmade, deck, ..u });
            updates.push((*session, id.clone(), update));
        }
        let cursor = t.game.cursor;
        for (session, id, update) in updates {
            match update {
                Ok(update) => {
                    self.send(session, LoungeWire::Table(Table { wire: Wire::Update(update) }));
                    self.sent_to.insert(id, cursor);
                }
                Err(thrown) => {
                    self.send(session, no_move(0, format!("The table could not be sent: {}", thrown.what)));
                }
            }
        }
    }
}

/// `onlyLegal(room, why)`: why a deck is not one of a room's that takes only legal ones.
fn only_legal(room: &Room, deck: &Deck, around: &Around<'_>) -> Option<String> {
    let first = Some(room).filter(|r| r.legal_only).and_then(|_| around.issues(deck).into_iter().next())?;
    let words = Some(around.words()).filter(|w| !w.is_empty()).unwrap_or_else(|| "the host's rules".into());
    Some(format!("{} takes only decks legal in {words}: {first}", room.name))
}

/// `deckFile(member, id)`.
fn deck_file(member: &str, id: &str) -> Option<String> {
    (plain(member) && plain(id)).then(|| format!("decks/{member}/{id}.json"))
}

fn deck_id(found: &Found) -> Option<&str> {
    found.name.strip_suffix(".json").filter(|id| plain(id))
}

fn read_kept(text: &str) -> Option<KeptDeck> {
    neue_core::kotlinx::decode(text, &neue_core::duel::net::duel_wire::JSON).ok()
}

/// The members' decks and their tokens, in files.
impl LoungeHost {
    fn read_deck(&self, member: &str, id: &str) -> Option<KeptDeck> {
        match self.files.read(&deck_file(member, id)?, read_kept) {
            Kept::Read(kept) => Some(kept),
            Kept::None | Kept::Unread => None,
        }
    }

    /// A member's decks as files, the last written first.
    fn deck_files(&self, member: &str) -> Vec<Found> {
        let mut found = self.files.list(&format!("decks/{member}"), ".json");
        found.sort_by_key(|f| std::cmp::Reverse(f.modified));
        found
    }

    fn deck_ids(&self, member: &str) -> Vec<String> {
        self.deck_files(member).iter().filter_map(deck_id).map(str::to_string).collect()
    }

    fn send_decks(&mut self, session: u64, me: &str, around: &Around<'_>) {
        let (decks, marked) = (self.listed(me, around), self.marks_for(session, around));
        self.send(session, LoungeWire::DeckList(DeckList { decks, rules: around.words(), marked }));
    }

    /// What the cards wear by the rules in force; none where this connection was told of the same.
    fn marks_for(&mut self, session: u64, around: &Around<'_>) -> Option<Vec<Marked>> {
        if self.marks_told.insert(session, around.mark) == Some(around.mark) {
            return None;
        }
        self.marked.take_if(|(mark, _)| *mark != around.mark);
        Some(self.marked.get_or_insert_with(|| (around.mark, (around.marked)())).1.clone())
    }

    fn save_deck(&mut self, session: u64, me: &str, w: &DeckSave, around: &Around<'_>) {
        let Some(deck) = lounge_decks::read(&w.text) else {
            return self.send(session, refused("That is not a deck: a .ydk file, a .ydkx, or a ydke:// code"));
        };
        if let Some(why) = lounge_decks::too_large(&deck) {
            return self.send(session, refused(why));
        }
        let brought = brought::from(me, w).map(|from| self.settles(me, (&from, &w.name, &deck), around));
        if let Some(id) = brought.as_ref().and_then(|settled| settled.same.clone()) {
            let Some(kept) = self.read_deck(me, &id) else { return self.send(session, refused("That deck is gone")) };
            let said = brought.and_then(|settled| settled.said);
            self.send_decks(session, me, around);
            return self.send(session, LoungeWire::Deck(DeckSent { id, name: kept.name, text: kept.text, said }));
        }
        let instead = brought.as_ref().and_then(|settled| settled.instead.clone());
        let theirs = self.deck_ids(me);
        let id = match w.id.clone().or(instead).filter(|id| theirs.contains(id)) {
            Some(id) => id,
            None if theirs.len() >= lounge_decks::MAX_DECKS => {
                let most = lounge_decks::MAX_DECKS;
                return self.send(session, refused(format!("You keep {most} decks here: delete one first")));
            }
            None => format!("d{}", letters((self.chance)() >> 1)),
        };
        // Only the host's own saves name a library deck; a deck edited here keeps the one it came from.
        let library = w.library.clone().filter(|_| me == HOST);
        let library = library.or_else(|| self.read_deck(me, &id)?.library);
        let written =
            lounge_decks::text(&w.text, &deck).map_err(|_| "it does not write".to_string()).and_then(|text| {
                let name = brought.as_ref().map_or_else(|| lounge_decks::name(&w.name), |settled| settled.name.clone());
                let kept = KeptDeck { name, text, library };
                let file = deck_file(me, &id).ok_or("it has no name")?;
                let words = neue_core::kotlinx::encode(&kept, &duel_wire::JSON).map_err(|_| "it does not write")?;
                self.files.write(&file, &words)?;
                Ok(kept)
            });
        // Written again within the moment its file is dated by, it may be as long as it was.
        self.infos.get_mut(me).and_then(|said| said.remove(&id));
        match written {
            Ok(kept) => {
                let said = brought.as_ref().and_then(|settled| settled.said.clone());
                if let Some(settled) = brought {
                    self.was_brought(me, &id, settled);
                    self.is_called(me, &id, &kept.name);
                }
                self.send_decks(session, me, around);
                self.send(session, LoungeWire::Deck(DeckSent { id, name: kept.name, text: kept.text, said }));
            }
            Err(why) => self.send(session, refused(format!("The deck could not be kept: {why}"))),
        }
    }

    /// Whether another guest can be remembered: the one longest unseen who kept no deck makes room when there are too many.
    fn room_for_another(&mut self) -> bool {
        if self.known.len() < KNOWN {
            return true;
        }
        let unused = |k: &Known| self.lounge.member(&k.id).is_none() && self.deck_ids(&k.id).is_empty();
        let Some(at) = self.known.iter().position(unused) else { return false };
        let gone = self.known.remove(at);
        drop(brought::forget(&self.files, &gone.id));
        true
    }

    /// The browser of a connection that opens now names its friend by a token, which counts where its page says none.
    pub fn came(&mut self, session: u64, token: String) {
        self.came.insert(session, token);
    }

    /// Everybody known, by their tokens' hashes, where that has changed.
    pub fn friends(&mut self) -> Option<HashSet<String>> {
        std::mem::take(&mut self.known_anew).then(|| self.known.iter().map(|k| k.token.clone()).collect())
    }

    fn write_known(&mut self) {
        self.stale = None;
        self.known_anew = true;
        if self.unread {
            return;
        }
        let text = known_text(&self.known);
        if let Err(why) = self.files.write(MEMBERS, &text) {
            self.unsaid.push(format!("The Lounge's list of guests could not be kept: {why}"));
        }
    }
}

/// The list as it is kept: bare, as every version reads it, and what is newer only beside what was there.
fn known_text(known: &[Known]) -> String {
    let one = |k: &Known| {
        let mut one = json!({ "id": k.id, "nick": k.nick, "token": k.token });
        if let Some(at) = k.at {
            one["at"] = at.into();
        }
        one
    };
    Value::Array(known.iter().map(one).collect()).to_string()
}

fn read_known(text: &str) -> Option<Vec<Known>> {
    let all: Value = serde_json::from_str(text).ok()?;
    let word = |v: &Value, key: &str| v.get(key)?.as_str().map(str::to_string);
    let at = |v: &Value| v.get("at").and_then(Value::as_i64);
    let one =
        |v: &Value| Some(Known { id: word(v, "id")?, nick: word(v, "nick")?, token: word(v, "token")?, at: at(v) });
    all.as_array()?.iter().map(one).collect()
}
