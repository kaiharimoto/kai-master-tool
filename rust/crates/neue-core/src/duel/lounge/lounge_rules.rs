//! `core/duel/lounge/Lounge.kt`'s `LoungeRules`: every change to the Lounge is one of [`LoungeAsk`], made or refused in
//! words. The door fills in who is asking; these decide.
//!
//! Parity lane: `lounge-rules`.

use super::hosts_name;
use super::lounge_match::{self, BEST_OF, MatchScore};
use super::lounge_words::{self, TABLE};
use super::rooms::{FAST, Lounge, MAX, Member, Room, SEEN, STRONG, Seat};
use crate::kotlin;

/// `HOLD_MS`: how long a dropped player's seat waits for them in a duel.
const HOLD_MS: i64 = 3 * 60_000;
/// `MAX_ROOMS`.
pub(super) const MAX_ROOMS: usize = 8;
/// `MAX_MEMBERS`.
pub const MAX_MEMBERS: usize = 16;
/// `NICK_MAX`.
pub(super) const NICK_MAX: usize = 20;
/// `ROOM_NAME_MAX`.
const ROOM_NAME_MAX: usize = 30;
/// `STRENGTHS`: how hard Ai may think at a room's table.
const STRENGTHS: [&str; 3] = [FAST, STRONG, MAX];

const JOIN_FIRST: &str = "Join the Lounge first";
const NO_ROOM: &str = "There is no such room";
const NO_SEAT: &str = "There is no such seat";
const SIT_FIRST: &str = "Sit down first";
const GO_IN_FIRST: &str = "Go into a room first";

/// `LoungeAsk.SetRoom`: what of a room's settings to change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetRoom {
    /// `by`.
    pub by: String,
    /// `room`.
    pub room: String,
    /// `ai`.
    pub ai: Option<bool>,
    /// `publicOnly`.
    pub public_only: Option<bool>,
    /// `bestOf`.
    pub best_of: Option<i32>,
    /// `legalOnly`.
    pub legal_only: Option<bool>,
    /// `aiStrength`.
    pub ai_strength: Option<String>,
}

/// `LoungeAsk.SeatAi`: Ai sat down with a member's kept deck, or stood up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeatAi {
    /// `by`.
    pub by: String,
    /// `seat`.
    pub seat: i32,
    /// `on`.
    pub on: bool,
    /// `deck`.
    pub deck: Option<String>,
    /// `deckName`.
    pub deck_name: String,
}

/// `LoungeAsk`: a change someone asks for. `by` is who asks, `id` who it is about.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub enum LoungeAsk {
    Join {
        id: String,
        nick: String,
        host: bool,
    },
    Drop {
        id: String,
        now: i64,
    },
    Leave {
        id: String,
    },
    Create {
        by: String,
        room_id: String,
        name: String,
    },
    Enter {
        by: String,
        room: Option<String>,
    },
    /// Down at a seat of the room they are in, or, from the lobby, of `room`: in and at the seat at once, no hand shown between.
    Sit {
        by: String,
        seat: i32,
        now: i64,
        room: Option<String>,
    },
    Stand {
        by: String,
    },
    Ready {
        by: String,
        deck: String,
        deck_name: String,
    },
    AskSwap {
        by: String,
    },
    AnswerSwap {
        by: String,
        yes: bool,
    },
    SeatAi(SeatAi),
    SetRoom(SetRoom),
    Match {
        room: String,
        score: Option<MatchScore>,
    },
    Sided {
        by: String,
        first: Option<bool>,
    },
    AiSided {
        room: String,
    },
    Close {
        by: String,
        room: String,
    },
    Kick {
        by: String,
        who: String,
    },
    Playing {
        room: String,
        on: bool,
    },
    Tick {
        now: i64,
    },
}

type Answer = Result<Lounge, String>;

fn no(why: impl Into<String>) -> Answer {
    Err(why.into())
}

/// `LoungeRules.nick(raw)`: a nickname, or none when it cannot be one.
#[must_use]
pub fn nick(raw: &str) -> Option<String> {
    let n = lounge_words::plain(raw);
    let length = kotlin::length(&n);
    ((1..=NICK_MAX).contains(&length) && n.encode_utf16().all(in_a_name)).then_some(n)
}

/// What a nickname is made of.
pub(super) fn in_a_name(u: u16) -> bool {
    kotlin::is_letter_or_digit(u) || matches!(u8::try_from(u), Ok(b' ' | b'_' | b'-' | b'.'))
}

/// `LoungeRules.again(l, id, raw)`: the name a guest known here comes back under: `raw`, unless it is one that was let through
/// before and is not now, the table's own, the host's, the app's or one that shows nothing. That one has a number after it, so nobody loses their seat
/// or their decks by it.
#[must_use]
pub fn again(l: &Lounge, id: &str, raw: &str) -> String {
    let shown = lounge_words::plain(raw);
    let hosts = hosts_name::reads_as_host(&shown) || hosts_name::reads_as_app(&shown);
    if !shown.is_empty() && !hosts && !kotlin::equals_ignore_case(&shown, TABLE) {
        return raw.to_string();
    }
    // The host's with a number after it would still be taken for theirs.
    let base = if hosts || shown.is_empty() { "Guest" } else { &shown };
    let taken = |name: &str| l.members.iter().any(|m| m.id != id && kotlin::equals_ignore_case(&m.nick, name));
    (2..=MAX_MEMBERS + 1).map(|n| format!("{base} {n}")).find(|name| !taken(name)).unwrap_or_default()
}

/// `LoungeRules.apply(l, ask)`: the lounge after it.
///
/// # Errors
///
/// Why it is refused, in words.
pub fn apply(l: &Lounge, ask: &LoungeAsk) -> Answer {
    let mut after = step(l, ask)?;
    // A match is between the people at its seats: someone else sitting down gives it up.
    let who = |r: &Room| r.seats.iter().map(|s| (s.member.clone(), s.ai)).collect::<Vec<_>>();
    for r in after.rooms.iter_mut().filter(|r| r.score.is_some()) {
        if l.room(Some(&r.id)).is_some_and(|was| who(was) != who(r)) {
            r.score = None;
        }
    }
    after.rooms.iter_mut().for_each(|r| watches(&after.members, r));
    Ok(after)
}

/// Whoever is in the room of a duel and at no seat of it sees it as a watcher does: where that is both hands, it is kept.
fn watches(members: &[Member], r: &mut Room) {
    if !r.playing || r.public_only {
        return;
    }
    for m in members.iter().filter(|m| m.online && m.room.as_ref() == Some(&r.id)) {
        if r.seated(&m.id).is_none() && !r.barred(&m.id) {
            r.watched.push(m.id.clone());
        }
    }
}

/// The lounge with one room changed, if there is such a room.
fn in_room(l: &Lounge, id: &str, change: impl FnOnce(&mut Room)) -> Answer {
    let mut next = l.clone();
    change(next.rooms.iter_mut().find(|r| r.id == id).ok_or(NO_ROOM)?);
    Ok(next)
}

/// Every seat `member` holds let go, and any swap they asked for forgotten.
fn free(l: &Lounge, member: &str) -> Lounge {
    let mut next = l.clone();
    for r in &mut next.rooms {
        r.seats.iter_mut().filter(|s| s.member.as_deref() == Some(member)).for_each(|s| *s = Seat::default());
        forget_swap(r, member);
    }
    next
}

fn forget_swap(r: &mut Room, member: &str) {
    if r.swap_ask.as_deref() == Some(member) {
        r.swap_ask = None;
    }
}

fn without(l: &Lounge, member: &str) -> Lounge {
    let mut next = free(l, member);
    next.members.retain(|m| m.id != member);
    next
}

fn step(l: &Lounge, ask: &LoungeAsk) -> Answer {
    match ask {
        LoungeAsk::Join { id, nick, host } => join(l, id, nick, *host),
        LoungeAsk::Drop { id, now } => Ok(dropped(l, id, *now)),
        LoungeAsk::Leave { id } => Ok(without(l, id)),
        LoungeAsk::Create { by, room_id, name } => create(l, by, room_id, name),
        LoungeAsk::Enter { by, room } => enter(l, by, room.as_deref()),
        LoungeAsk::Sit { by, seat, now, room } => {
            let there = l.member(by).ok_or(JOIN_FIRST)?.room == *room;
            let went = if room.is_none() || there { l } else { &enter(l, by, room.as_deref())? };
            sit(went, by, usize::try_from(*seat).ok(), *now)
        }
        LoungeAsk::Stand { by } => stand(l, by),
        LoungeAsk::Ready { by, deck, deck_name } => ready(l, by, deck, deck_name),
        LoungeAsk::AskSwap { by } => ask_swap(l, by),
        LoungeAsk::AnswerSwap { by, yes } => answer_swap(l, by, *yes),
        LoungeAsk::SeatAi(a) => seat_ai(l, a),
        LoungeAsk::SetRoom(a) => set_room(l, a),
        LoungeAsk::Close { by, room } => close(l, by, room),
        LoungeAsk::Kick { by, who } => kick(l, by, who),
        LoungeAsk::Playing { room, on } => playing(l, room, *on),
        LoungeAsk::Match { room, score } => in_room(l, room, |r| r.score.clone_from(score)),
        LoungeAsk::Sided { by, first } => sided(l, by, *first),
        LoungeAsk::AiSided { room } => in_room(l, room, |r| {
            for (i, _) in (0..).zip(&r.seats).filter(|(_, s)| s.ai) {
                r.score = r.score.as_ref().map(|m| lounge_match::sided(m, i, Some(true)));
            }
        }),
        LoungeAsk::Tick { now } => Ok(tick(l, *now)),
    }
}

/// `tick(l, now)`: the seats whose hold ran out let go. In a duel whose watchers see both hands, whoever sat there is in the
/// lobby when they come back, not in the room: nothing was shown to them, so the seat is theirs to take again while it is empty.
fn tick(l: &Lounge, now: i64) -> Lounge {
    let mut next = l.clone();
    for room in &mut next.rooms {
        let sees = room.playing && !room.public_only;
        for seat in room.seats.iter_mut().filter(|s| s.held_until.is_some_and(|until| until <= now)) {
            let gone = std::mem::take(seat).member.filter(|_| sees);
            next.members.iter_mut().filter(|m| Some(&m.id) == gone.as_ref()).for_each(|m| m.room = None);
        }
    }
    next
}

fn playing(l: &Lounge, room: &str, on: bool) -> Answer {
    in_room(l, room, |r| {
        // A deal starts a match unless one is under way; a game's end leaves the score to the host's word.
        if on && r.score.as_ref().is_none_or(MatchScore::over) {
            r.score = Some(lounge_match::start(r.best_of));
        }
        r.playing = on;
        r.swap_ask = None;
        // Another duel, or none: whoever watched the last one sits down as anyone does.
        r.watched.clear();
        if !on {
            r.seats.iter_mut().for_each(|s| s.ready = false);
        }
    })
}

fn join(l: &Lounge, id: &str, raw: &str, host: bool) -> Answer {
    let Some(nick) = nick(raw) else {
        return no(format!("A nickname is up to {NICK_MAX} letters, digits, spaces, _ - or ."));
    };
    // Its lines stand in a room's log beside everyone's, told apart by their name.
    if kotlin::equals_ignore_case(&nick, TABLE) {
        return no("That name is the table's own: choose another");
    }
    if !host && hosts_name::reads_as_host(&nick) {
        return no("That name is the host's own: choose another");
    }
    if !host && hosts_name::reads_as_app(&nick) {
        return no("That name is the app's own: choose another");
    }
    if l.members.iter().any(|m| m.id != id && kotlin::equals_ignore_case(&m.nick, &nick)) {
        return no(format!("Someone here is already called {nick}"));
    }
    let mut next = l.clone();
    if let Some(back) = next.members.iter_mut().find(|m| m.id == id) {
        // Back after a drop: their seat, if it was held, is theirs again.
        (back.nick, back.online) = (nick, true);
        let theirs = next.rooms.iter_mut().flat_map(|r| &mut r.seats).filter(|s| s.member.as_deref() == Some(id));
        theirs.for_each(|s| s.held_until = None);
        return Ok(next);
    }
    if next.members.len() >= MAX_MEMBERS {
        return no("The Lounge is full");
    }
    next.members.push(Member { id: id.to_string(), nick, room: None, online: true, host });
    Ok(next)
}

fn dropped(l: &Lounge, id: &str, now: i64) -> Lounge {
    let mut next = l.clone();
    let Some(m) = next.members.iter_mut().find(|m| m.id == id) else { return next };
    m.online = false;
    for r in &mut next.rooms {
        // In a duel, or between a match's games, the seat waits for them; otherwise it is simply free.
        let waits = r.playing || r.siding();
        for s in r.seats.iter_mut().filter(|s| s.member.as_deref() == Some(id)) {
            if waits {
                s.held_until = Some(now.wrapping_add(HOLD_MS));
            } else {
                *s = Seat::default();
            }
        }
        forget_swap(r, id);
    }
    next
}

fn create(l: &Lounge, by: &str, id: &str, raw: &str) -> Answer {
    l.member(by).ok_or(JOIN_FIRST)?;
    let name = lounge_words::plain(raw);
    if name.is_empty() || kotlin::length(&name) > ROOM_NAME_MAX {
        return no(format!("A room's name is up to {ROOM_NAME_MAX} characters"));
    }
    if l.rooms.len() >= MAX_ROOMS {
        return no(format!("There are already {MAX_ROOMS} rooms; close one first"));
    }
    if l.room(Some(id)).is_some() {
        return no("That room already exists");
    }
    let mut made = l.clone();
    made.rooms.push(Room::new(id, &name, by));
    enter(&made, by, Some(id))
}

fn enter(l: &Lounge, by: &str, room: Option<&str>) -> Answer {
    let m = l.member(by).ok_or(JOIN_FIRST)?;
    if room.is_some() && l.room(room).is_none() {
        return no(NO_ROOM);
    }
    if m.room.as_deref() == room {
        return Ok(l.clone());
    }
    // Walking out of a room gives up its seat; a duel there goes on, and the seat waits for anyone to take it.
    let mut next = free(l, by);
    let theirs = next.members.iter_mut().filter(|m| m.id == by);
    theirs.for_each(|m| m.room = room.map(str::to_string));
    Ok(next)
}

/// The room a member is in, once they are in one.
fn room_of<'a>(l: &'a Lounge, by: &str) -> Result<&'a Room, &'static str> {
    let m = l.member(by).ok_or(JOIN_FIRST)?;
    l.room(m.room.as_deref()).ok_or(GO_IN_FIRST)
}

fn sit(l: &Lounge, by: &str, seat: Option<usize>, now: i64) -> Answer {
    let r = room_of(l, by)?;
    let (at, s) = seat.and_then(|i| r.seats.get(i).map(|s| (i, s))).ok_or(NO_SEAT)?;
    if s.member.as_deref() == Some(by) {
        return Ok(l.clone());
    }
    if s.ai {
        return no("Ai sits there");
    }
    if let Some(sitter) = &s.member {
        let who = l.member(sitter).map(|m| m.nick.as_str());
        match s.held_until {
            None => return no(format!("{} sits there", who.unwrap_or("Someone"))),
            Some(until) if until > now => {
                return no(format!("That seat waits for {} to come back", who.unwrap_or("its player")));
            }
            // A hold run out: the seat, and in a duel the hand with it, is anyone's.
            Some(_) => {}
        }
    }
    let other = r.seated(by);
    // Changing seats mid-duel is a swap (both agree), never a walk across the table.
    if other.is_some() && r.playing {
        return no("Ask the other player to swap seats");
    }
    if r.barred(by) {
        return no(SEEN);
    }
    in_room(l, &r.id, |r| {
        if let Some(s) = other.and_then(|i| r.seats.get_mut(i)) {
            *s = Seat::default();
        }
        r.seats[at] = Seat { member: Some(by.to_string()), ..Seat::default() };
        r.swap_ask = None;
    })
}

fn stand(l: &Lounge, by: &str) -> Answer {
    let Some((r, i)) = l.seat_of(by) else { return Ok(l.clone()) };
    in_room(l, &r.id, |r| {
        r.seats[i] = Seat::default();
        forget_swap(r, by);
    })
}

fn ready(l: &Lounge, by: &str, deck: &str, deck_name: &str) -> Answer {
    let (r, i) = l.seat_of(by).ok_or(SIT_FIRST)?;
    if r.playing {
        return no("A duel is on: the decks are dealt");
    }
    if r.siding() {
        return no("Side your deck for the next game");
    }
    in_room(l, &r.id, |r| {
        let s = &mut r.seats[i];
        (s.deck, s.deck_name, s.ready) = (Some(deck.to_string()), deck_name.to_string(), true);
    })
}

fn traded(l: &Lounge, room: &str) -> Answer {
    in_room(l, room, |r| {
        r.seats.reverse();
        r.swap_ask = None;
    })
}

fn ask_swap(l: &Lounge, by: &str) -> Answer {
    let (r, i) = l.seat_of(by).ok_or(SIT_FIRST)?;
    let other = r.seats.get(1 - i.min(1)).ok_or(NO_SEAT)?;
    if other.empty() {
        return if r.playing {
            no("The other seat is empty: no one to swap with")
        } else {
            sit(l, by, Some(1 - i.min(1)), 0)
        };
    }
    // Ai never says no: trading with it is a move across the table.
    if other.ai {
        return traded(l, &r.id);
    }
    in_room(l, &r.id, |r| r.swap_ask = Some(by.to_string()))
}

fn answer_swap(l: &Lounge, by: &str, yes: bool) -> Answer {
    let (r, _) = l.seat_of(by).ok_or(SIT_FIRST)?;
    let asker = r.swap_ask.as_deref().ok_or("No one asked to swap")?;
    if asker == by {
        return no("You asked: the other player answers");
    }
    if yes { traded(l, &r.id) } else { in_room(l, &r.id, |r| r.swap_ask = None) }
}

fn seat_ai(l: &Lounge, a: &SeatAi) -> Answer {
    let host = l.member(&a.by).is_some_and(|m| m.host);
    let r = room_of(l, &a.by)?;
    let (at, s) = usize::try_from(a.seat).ok().and_then(|i| r.seats.get(i).map(|s| (i, s))).ok_or(NO_SEAT)?;
    if !a.on {
        if !s.ai {
            return Ok(l.clone());
        }
        if r.playing {
            return no("A duel is on: Ai stands up after it");
        }
        if r.siding() && !host && s.ai_deck_of.as_ref() != Some(&a.by) && r.seated(&a.by).is_none() {
            return no("A match is on: its players, or whoever sat Ai down, stand it up");
        }
        return in_room(l, &r.id, |r| r.seats[at] = Seat::default());
    }
    if !r.ai {
        return no(format!("Ai is not on in this room: {} turns it on", l.host()));
    }
    if !s.empty() {
        return no("That seat is taken");
    }
    if r.playing {
        return no("A duel is on: Ai sits down before it starts");
    }
    let deck = a.deck.clone().ok_or("Choose the deck Ai plays")?;
    let seat = Seat {
        ai: true,
        ready: true,
        deck: Some(deck),
        deck_name: a.deck_name.clone(),
        ai_deck_of: Some(a.by.clone()),
        ..Seat::default()
    };
    in_room(l, &r.id, |r| r.seats[at] = seat)
}

fn set_room(l: &Lounge, a: &SetRoom) -> Answer {
    let m = l.member(&a.by).ok_or(JOIN_FIRST)?;
    let r = l.room(Some(&a.room)).ok_or(NO_ROOM)?;
    // The room's maker chooses how many games; everything else is the host's.
    let kais = a.ai.is_some() || a.public_only.is_some() || a.legal_only.is_some() || a.ai_strength.is_some();
    if kais && !m.host {
        return no(format!("Only {} changes a room's settings", l.host()));
    }
    if let Some(best_of) = a.best_of {
        if !m.host && r.by != m.id {
            return no(format!("Only the room's maker or {} chooses how many games", l.host()));
        }
        if !BEST_OF.contains(&best_of) {
            return no("A match here is one game or the best of three");
        }
        if best_of != r.best_of && (r.playing || r.siding()) {
            return no("A match is on: choose after it");
        }
    }
    if a.ai_strength.as_ref().is_some_and(|s| !STRENGTHS.contains(&s.as_str())) {
        return no("Ai thinks fast, strong or as hard as it can");
    }
    in_room(l, &r.id, |r| {
        r.ai = a.ai.unwrap_or(r.ai);
        r.public_only = a.public_only.unwrap_or(r.public_only);
        r.best_of = a.best_of.unwrap_or(r.best_of);
        r.legal_only = a.legal_only.unwrap_or(r.legal_only);
        if let Some(strength) = &a.ai_strength {
            r.ai_strength.clone_from(strength);
        }
        // Ai turned off stands it up from its seats too.
        if !r.ai {
            r.seats.iter_mut().filter(|s| s.ai).for_each(|s| *s = Seat::default());
        }
    })
}

fn sided(l: &Lounge, by: &str, first: Option<bool>) -> Answer {
    let (r, i) = l.seat_of(by).ok_or(SIT_FIRST)?;
    let m = r.score.as_ref().filter(|m| m.siding).ok_or("Siding is between the games of a match")?;
    let next = lounge_match::sided(m, i32::try_from(i).unwrap_or(i32::MAX), first);
    in_room(l, &r.id, |r| r.score = Some(next))
}

fn close(l: &Lounge, by: &str, room: &str) -> Answer {
    let m = l.member(by).ok_or(JOIN_FIRST)?;
    let r = l.room(Some(room)).ok_or(NO_ROOM)?;
    if !m.host && r.by != m.id {
        return no(format!("Only the room's maker or {} closes it", l.host()));
    }
    if r.playing && !m.host {
        return no("A duel is on in it");
    }
    let mut next = l.clone();
    next.rooms.retain(|r| r.id != room);
    next.members.iter_mut().filter(|m| m.room.as_deref() == Some(room)).for_each(|m| m.room = None);
    Ok(next)
}

fn kick(l: &Lounge, by: &str, who: &str) -> Answer {
    let m = l.member(by).ok_or(JOIN_FIRST)?;
    if !m.host {
        return no(format!("Only {} sends people away", l.host()));
    }
    if who == m.id {
        return no("You cannot send yourself away");
    }
    Ok(without(l, who))
}
