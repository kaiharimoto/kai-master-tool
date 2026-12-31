//! A message of several moves from another seat is judged one move after the other, and an honest one goes through whole.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{self, DuelAction, Place, Under};
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::lounge::room_table::RoomTable;
use neue_core::duel::net::duel_host::{self, How};
use neue_core::duel::net::duel_wire::Intent;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::reach::DuelReach;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::view::DuelView;

const SEED: i64 = 7;

/// A table of two, three cards in each hand; its other seat is the one that writes.
fn table() -> RoomTable {
    let deck = |from: i32| SeatSetup { main: (from..from + 40).collect(), ..SeatSetup::default() };
    let header = DuelHeader { seed: SEED, seats: vec![deck(900_000_100), deck(900_000_200)], ..DuelHeader::default() };
    let mut game = DuelGame::start(&header, 0).expect("a duel");
    for seat in 0..2 {
        let draw = DuelAction::Draw(action::Draw { seat, n: 3 });
        game = duel_host::act(&game, seat, &[draw], &How::default()).expect("a table that holds").game;
    }
    RoomTable::new(game)
}

fn hand(t: &RoomTable, seat: usize, at: usize) -> i32 {
    t.game.state.seats[seat].hand[at]
}

/// A card as whoever may not see it names it.
fn veil(t: &RoomTable, uid: i32) -> i32 {
    let epoch = t.game.state.epoch.0.iter().find(|(of, _)| *of == uid).map_or(0, |(_, epoch)| *epoch);
    DuelView::veil(SEED, uid, epoch)
}

fn puts(uid: i32, to: Place, pos: CardPosition, over: bool) -> DuelAction {
    DuelAction::Move(action::Move { uid, to, pos: Some(pos), how: None, over })
}

fn asks(t: &RoomTable, moves: Vec<DuelAction>) -> (RoomTable, Option<String>) {
    let by = Provenance { by: Provenance::GUEST.into(), ..Provenance::default() };
    let made = t.intent(1, &Intent::new(1, moves, false), 1, &by, None).expect("answered");
    (made.table, made.refused)
}

const DOWN: CardPosition = CardPosition::FaceDownDef;
const UP: CardPosition = CardPosition::FaceUpAtk;

#[test]
fn what_is_refused_of_two_messages_is_refused_of_one() {
    let t = table();
    let (theirs, own) = (hand(&t, 0, 0), hand(&t, 1, 0));
    let at = Place::zone(0, ZoneKind::Monster, 1);
    let first = puts(veil(&t, theirs), at, DOWN, false);
    let then = puts(own, at, UP, true);
    let (after, refused) = asks(&t, vec![first.clone()]);
    assert_eq!(refused, None);
    let two = asks(&after, vec![then.clone()]).1;
    assert_eq!(two.as_deref(), Some(DuelReach::TAKE));
    // A token has its number of the host only as the message is made: nothing after it is passed over for want of it.
    let token = DuelAction::Token(action::Token {
        seat: 1,
        to: action::Zone { seat: 1, kind: ZoneKind::Monster, index: 4 },
        pos: CardPosition::FaceUpDef,
        code: 0,
        name: "Made-up Moth".into(),
        atk: None,
        def: None,
        uid: None,
    });
    for message in [vec![first.clone(), then.clone()], vec![token, first, then]] {
        let (table, refused) = asks(&t, message);
        assert_eq!(refused, two);
        assert_eq!(table.game.cursor, t.game.cursor, "nothing of it is made");
    }
}

#[test]
fn a_summon_with_its_materials_goes_through_in_one() {
    let t = table();
    let [one, two, top] = [0, 1, 2].map(|i| hand(&t, 1, i));
    let theirs = hand(&t, 0, 0);
    let zone = |i| Place::zone(1, ZoneKind::Monster, i);
    let message = vec![
        puts(one, zone(1), UP, false),
        puts(two, zone(2), UP, false),
        // One laid over a card of its own, the other put under it, and a card of theirs sent where it may be.
        puts(top, zone(1), UP, true),
        DuelAction::Move(action::Move {
            uid: two,
            to: Place::Under(Under { host: top, index: 0 }),
            pos: None,
            how: None,
            over: false,
        }),
        DuelAction::Move(action::Move {
            uid: veil(&t, theirs),
            to: Place::pile(0, PileKind::Gy, None),
            pos: None,
            how: None,
            over: false,
        }),
    ];
    let (after, refused) = asks(&t, message);
    assert_eq!(refused, None);
    let s = &after.game.state;
    assert_eq!(s.card(top).expect("on the table").under.len(), 2);
    assert_eq!(*s.seats[0].gy, [theirs]);
}

/// A pile is its owner's: a card picked at random out of another's hand never comes into the hand that asked for it.
#[test]
fn a_random_pick_brings_nobody_a_card_of_the_other() {
    let t = table();
    let own = action::Pile { seat: 1, kind: PileKind::Hand, at: None };
    let pick = |among: Vec<i32>, from: Option<PileKind>| {
        let from = from.map(|kind| action::Pile { seat: 0, kind, at: None });
        DuelAction::Pick(action::Pick { seat: 1, to: own, from, among, n: 1, pos: None, how: None, salt: 0 })
    };
    let named = (0..3).map(|i| veil(&t, hand(&t, 0, i))).collect();
    let was = t.game.state.seats[1].hand.clone();
    for asked in [pick(named, None), pick(Vec::new(), Some(PileKind::Hand)), pick(Vec::new(), Some(PileKind::Deck))] {
        assert_eq!(asks(&t, vec![asked]).0.game.state.seats[1].hand, was);
    }
}
