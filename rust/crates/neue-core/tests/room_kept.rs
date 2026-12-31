//! A Lounge's room kept through a crash: what its file gives back, to whom it gives nothing, and the Lounge with the room in it again.

#![allow(clippy::unwrap_used)]

use neue_core::duel::action::{Draw, DuelAction};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::lounge::lounge_match;
use neue_core::duel::lounge::lounge_rules::MAX_MEMBERS;
use neue_core::duel::lounge::room_kept::{self, Cards, KEY, Player, RoomKept};
use neue_core::duel::lounge::rooms::{Lounge, Member, Room, Seat};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;

const OURS: [u8; KEY] = [7; KEY];
const NONCE: [u8; 16] = [1; 16];
/// A room with Ash in it, sealed with those two.
const BEFORE: &str = "\
    neue-room-1.01010101010101010101010101010101.176f51005783afe82ebc6d555542d0e0a4d04b5b9bfcf3309819c21\
    748fcaffb17dfd544a6f7f24ab4334164769481ec549ecc4426969a5729f416ecad6e272abe34e3a91711f75753898e2944a\
    aad393dac52d4ec267529552d995690cea28d8d693bf1db2a050f80c3.5ca1cbfe2a9382c962ec0329eedf6e53dcd424091d\
    f34908cf7ebda3e2646fcd";

fn sits(id: &str) -> Seat {
    Seat { member: Some(id.into()), deck: Some("d1".into()), ready: true, ..Seat::default() }
}

fn player(id: &str, nick: &str) -> Player {
    Player { id: id.into(), nick: nick.into(), host: id == "host" }
}

/// Ash at a table of the host's, with a card drawn since the deal.
fn kept() -> (RoomKept, DuelGame) {
    let seats =
        ["Ash", "kai"].map(|name| SeatSetup { name: name.into(), main: vec![900_000_123; 40], ..SeatSetup::default() });
    let header =
        DuelHeader { id: "lounge-1".into(), seed: 4_242_424_242, seats: seats.to_vec(), ..DuelHeader::default() };
    let game = DuelGame::start(&header, 5).unwrap();
    let game = game.act(&[DuelAction::Draw(Draw { seat: 0, n: 1 })], Some(0), 6, false, None, &[]).unwrap().game;
    let mut room = Room::new("r1-abc", "Locals", "m1");
    room.seats = vec![sits("m1"), sits("host")];
    room.playing = true;
    room.swap_ask = Some("m1".into());
    room.score = Some(lounge_match::start(3));
    room.watched = vec!["m9".into()];
    let deck = Deck { main: vec![CardId(1), CardId(2)], extra: vec![CardId(3)], side: vec![CardId(4)] };
    let kept = RoomKept {
        version: room_kept::VERSION,
        at: 9,
        room,
        players: vec![player("m1", "Ash"), player("host", "kai")],
        duel: Some(game.record("", None, None, 0)),
        recorded: false,
        registered: vec![Cards::from(&deck); 2],
        sided: vec![None, Some(Cards::from(&deck))],
    };
    assert_eq!(Deck::from(&kept.registered[0]), deck, "its Side Deck too, which the next game is sided from");
    (kept, game)
}

#[test]
fn a_file_gives_the_room_back_to_its_own_key_alone() {
    let (kept, game) = kept();
    let file = room_kept::sealed(&kept, &OURS, &NONCE).unwrap();
    let said = |kept: &RoomKept| neue_core::kotlinx::encode(kept, &DuelCodec::JSON).unwrap();
    assert_eq!(room_kept::opened(&file, &OURS).map(|back| said(&back)), Some(said(&kept)));
    let again = DuelGame::of(room_kept::opened(&file, &OURS).unwrap().duel.as_ref().unwrap()).unwrap();
    let table = |g: &DuelGame| neue_core::kotlinx::encode(&*g.state, &DuelCodec::JSON).unwrap();
    assert_eq!((table(&again), again.cursor, again.floor), (table(&game), game.cursor, game.floor));

    assert!(room_kept::opened(&file, &[8; KEY]).is_none(), "another key");
    for at in [0, 12, 20, file.len() / 2, file.len() - 1] {
        let mut other = file.clone().into_bytes();
        other[at] = if other[at] == b'0' { b'1' } else { b'0' };
        assert!(room_kept::opened(&String::from_utf8(other).unwrap(), &OURS).is_none(), "changed at {at}");
    }
    for cut in [0, 1, file.len() / 2, file.len() - 1] {
        assert!(room_kept::opened(&file[..cut], &OURS).is_none(), "cut at {cut}");
    }
    let later = RoomKept { version: room_kept::VERSION + 1, ..kept };
    assert!(
        room_kept::opened(&room_kept::sealed(&later, &OURS, &NONCE).unwrap(), &OURS).is_none(),
        "a later version's"
    );
}

/// Both hands are in it, and nobody reads them there: not in words, nor by laying two writes of a duel over each other.
#[test]
fn nothing_of_a_duel_is_read_in_its_file() {
    let (kept, _) = kept();
    let one = room_kept::sealed(&kept, &OURS, &NONCE).unwrap();
    let two = room_kept::sealed(&kept, &OURS, &[2; 16]).unwrap();
    let body = |file: &str| file.split('.').nth(2).unwrap().to_string();
    let bytes = |hex: &str| -> Vec<u8> {
        (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap()).collect()
    };
    for file in [&one, &two] {
        let words = String::from_utf8_lossy(&bytes(&body(file))).into_owned();
        for hidden in ["900000123", "4242424242", "Ash", "shuffle", "seats"] {
            assert!(!file.contains(hidden) && !words.contains(hidden), "{hidden}");
        }
    }
    let (a, b) = (bytes(&body(&one)), bytes(&body(&two)));
    let alike = a.iter().zip(&b).filter(|(a, b)| a == b).count();
    assert!(a.len() > 1_000 && alike * 50 < a.len(), "{alike} of {} bytes alike", a.len());
    // Nor does a stretch of it repeat, as forty copies of a card do in the words.
    let parts: std::collections::HashSet<&[u8]> = a.chunks(KEY).collect();
    assert_eq!(parts.len(), a.len().div_ceil(KEY));
}

#[test]
fn a_rooms_file_is_named_by_nothing_that_leads_elsewhere() {
    assert_eq!(room_kept::file("r1-abc").as_deref(), Some("rooms/r1-abc.room"));
    assert!(room_kept::file("r1-abc").unwrap().ends_with(room_kept::ENDS));
    for plain in ["r", &"r".repeat(64)] {
        assert_eq!(room_kept::file(plain), Some(format!("rooms/{plain}.room")));
    }
    for odd in ["", "../r1", "r1/x", "R1", "r1.x", "r1 ", &"r".repeat(65)] {
        assert_eq!(room_kept::file(odd), None, "{odd}");
    }
}

/// Long enough to look at a page, find the passcode and type it; and an evening's duel is no longer one the next day.
#[test]
fn how_long_a_seat_and_a_room_wait() {
    assert_eq!((room_kept::HOLD_MS, room_kept::LATE_MS), (900_000, 43_200_000));
    assert_eq!(room_kept::KEY, 32, "as long as the seal's own");
}

#[test]
fn the_room_stands_again_with_its_seats_held() {
    let (kept, _) = kept();
    let all = |_: &str| true;
    let l = room_kept::again(&Lounge::default(), &kept, &all, 1_000).unwrap();
    let room = &l.rooms[0];
    assert_eq!((room.id.as_str(), room.name.as_str(), room.playing), ("r1-abc", "Locals", true));
    assert_eq!((&room.score, &room.watched, &room.swap_ask), (&kept.room.score, &kept.room.watched, &None));
    assert!(room.seats.iter().all(|s| s.held_until == Some(1_000) && s.ready), "{:?}", room.seats);
    let who = |m: &Member| (m.id.clone(), m.nick.clone(), m.room.clone(), m.online, m.host);
    let there = Some("r1-abc".to_string());
    assert_eq!(
        l.members.iter().map(who).collect::<Vec<_>>(),
        [("m1".into(), "Ash".into(), there.clone(), false, false), ("host".into(), "kai".into(), there, false, true)]
    );
    assert_eq!(room_kept::again(&l, &kept, &all, 1_000), None, "once");

    // Somebody let go of since has no seat to come back to, and the match is over; the duel goes on.
    let l = room_kept::again(&Lounge::default(), &kept, &|id| id != "m1", 1_000).unwrap();
    assert!(l.member("m1").is_none() && l.rooms[0].seats[0] == Seat::default() && l.rooms[0].score.is_none());
    assert_eq!(l.rooms[0].seats[1].member.as_deref(), Some("host"));
}

#[test]
fn what_cannot_be_gone_on_with_does_not_stand_again() {
    let (kept, _) = kept();
    let all = |_: &str| true;
    let idle = RoomKept { room: Room { playing: false, ..kept.room.clone() }, ..kept.clone() };
    assert!(!room_kept::keeps(&idle.room) && room_kept::again(&Lounge::default(), &idle, &all, 1).is_none());
    // Between two games it is the match that goes on, and there is none without both.
    let score = lounge_match::MatchScore { siding: true, ..lounge_match::start(3) };
    let siding = RoomKept { room: Room { playing: false, score: Some(score), ..kept.room.clone() }, ..kept.clone() };
    assert!(room_kept::again(&Lounge::default(), &siding, &all, 1).unwrap().rooms[0].siding());
    assert_eq!(room_kept::again(&Lounge::default(), &siding, &|id| id == "host", 1), None);
    // A Lounge has only so many rooms.
    let rooms = (0..8).map(|n| Room::new(&format!("r{n}-x"), "Full", "host")).collect();
    assert_eq!(room_kept::again(&Lounge { rooms, ..Lounge::default() }, &kept, &all, 1), None);
    // Nor is one with another number of seats a table.
    let mut three = kept.clone();
    three.room.seats.push(Seat::default());
    assert_eq!(room_kept::again(&Lounge::default(), &three, &all, 1), None);
    // In a full Lounge there is a place for the one, and none for the other.
    let guest = |n: usize| Member { id: format!("g{n}"), nick: format!("G{n}"), room: None, online: true, host: false };
    let near = Lounge { members: (1..MAX_MEMBERS).map(guest).collect(), ..Lounge::default() };
    let l = room_kept::again(&near, &kept, &all, 1).unwrap();
    assert_eq!((l.members.len(), l.rooms[0].seats[0].empty(), l.rooms[0].seats[1].empty()), (MAX_MEMBERS, false, true));
    // Nobody sits in two rooms.
    let other = RoomKept { room: Room { id: "r2-b".into(), ..kept.room.clone() }, ..kept.clone() };
    let l = room_kept::again(&Lounge::default(), &kept, &all, 1).unwrap();
    let l = room_kept::again(&l, &other, &all, 1).unwrap();
    assert_eq!((l.members.len(), &l.rooms[1].seats), (2, &vec![Seat::default(), Seat::default()]));
}

#[test]
fn keys_are_read_as_they_were_kept_and_what_is_none_is_passed_over() {
    let some = [[1; KEY], [0xf0; KEY]];
    let kept = room_kept::keys_text(&some);
    assert_eq!(room_kept::keys(&kept), some);
    assert_eq!(room_kept::keys(&format!("no {} 01 {kept}x", "g".repeat(64))), [some[0]]);
    assert!(room_kept::keys("").is_empty());
}

/// A room kept by this version is opened by every later one: its seal, its cover and its mark stay as they are.
#[test]
fn a_file_of_before_is_opened() {
    let kept = room_kept::opened(BEFORE, &OURS).expect("the same seal");
    assert_eq!((kept.at, kept.room.id.as_str(), kept.players.len()), (9, "r1-abc", 1));
    assert_eq!(room_kept::sealed(&kept, &OURS, &NONCE).unwrap(), BEFORE);
}
