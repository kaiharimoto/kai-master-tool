//! What a duel between two people's apps is held to at its edges: which moves ask the other player, what a window says of the move it
//! is for, moves only an engine may make, a table too large to be one, and what was asked over a line that went.
#![allow(clippy::expect_used, clippy::unwrap_used)] // A test says what is missing by failing.

use std::rc::Rc;

use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Move, Place, Zone};
use neue_core::duel::effects::card_script::FxTag;
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::lounge::room_table::{RoomTable, Viewer};
use neue_core::duel::net::asked::{Asked, LOST};
use neue_core::duel::net::duel_host::{self, How};
use neue_core::duel::net::duel_mirror;
use neue_core::duel::net::duel_wire::{self, ACTIVATIONS, ALWAYS, FULL, OFF, SUMMONS, Update, Wire};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::{DuelCardInfo, DuelCatalog};
use neue_core::duel::view::DuelView;
use neue_core::kotlinx::{self, Map, Set};

/// Nobody here knows a card by its number.
struct Unknown;

impl DuelCatalog for Unknown {
    fn info(&self, _: i32) -> Option<DuelCardInfo> {
        None
    }
}

const CARD: i32 = 900_000_034;

fn table() -> DuelGame {
    let deck = || SeatSetup { main: vec![CARD; 40], ..SeatSetup::default() };
    DuelGame::start(&DuelHeader { seed: 7, seats: vec![deck(), deck()], ..DuelHeader::default() }, 0).expect("a duel")
}

fn draw(seat: i32) -> DuelAction {
    DuelAction::Draw(action::Draw { seat, n: 1 })
}

fn say(seat: i32) -> DuelAction {
    DuelAction::Chat(action::Chat { seat, text: "well".into() })
}

fn answer(seat: i32, respond: bool) -> DuelAction {
    DuelAction::Answer(action::Answer { seat, respond })
}

/// The first card of a seat's hand to its third Monster Zone, `how`.
fn plays(g: &DuelGame, seat: i32, how: Option<&str>) -> DuelAction {
    let uid = g.state.seats[usize::try_from(seat).unwrap()].hand[0];
    let to = Place::zone(seat, ZoneKind::Monster, 2);
    DuelAction::Move(Move { uid, to, pos: None, how: how.map(Into::into), over: false })
}

/// Each setting asks on what it says, and on nothing else.
#[test]
fn each_setting_asks_on_what_it_says() {
    let g = table();
    let link = DuelAction::ChainAdd(action::ChainAdd { seat: 0, uid: None, note: "".into(), targets: Vec::new() });
    let attack = DuelAction::Attack(action::Attack { seat: 0, attacker: 1, target: None });
    let phase = DuelAction::Phase(action::Phase { phase: DuelPhase::Battle });
    let token = DuelAction::Token(action::Token {
        seat: 0,
        to: Zone { seat: 0, kind: ZoneKind::Monster, index: 1 },
        pos: CardPosition::FaceUpDef,
        code: 0,
        name: "Token".into(),
        atk: None,
        def: None,
        uid: None,
    });
    let of = |how| plays(&g, 0, how);
    for (action, asks) in [
        (link, [ACTIVATIONS, SUMMONS, FULL].as_slice()),
        (of(Some("normal")), &[SUMMONS, FULL]),
        (of(Some("special")), &[SUMMONS, FULL]),
        (of(Some("tribute")), &[SUMMONS, FULL]),
        (of(Some("set")), &[]),
        (of(None), &[]),
        (token, &[SUMMONS, FULL]),
        (attack, &[FULL]),
        (phase, &[FULL]),
        (draw(0), &[]),
    ] {
        for setting in [OFF, ACTIVATIONS, SUMMONS, FULL] {
            // One among several counts, wherever it stands.
            for moves in [vec![action.clone()], vec![draw(0), action.clone()], vec![action.clone(), draw(0)]] {
                assert_eq!(duel_wire::opens(&moves, setting), asks.contains(&setting), "{setting}: {moves:?}");
            }
        }
        let alone = std::slice::from_ref(&action);
        assert!(duel_wire::opens(alone, ALWAYS) && !duel_wire::opens(alone, OFF));
    }
    assert!(!duel_wire::opens(&[], ALWAYS));
}

/// A window says which entry it is for and what that was, past the words before it.
#[test]
fn a_window_says_what_it_is_for() {
    let how = |force| How { windows: [Some(ALWAYS); 2], force, ..How::default() };
    let r = duel_host::act(&table(), 0, &[say(0), draw(0)], &how(false)).unwrap();
    let window = r.game.state.window.clone().expect("a window");
    assert_eq!((window.opener, window.responder, window.what.as_str()), (0, 1, "Draw"));
    assert_eq!(usize::try_from(window.entry).unwrap(), r.game.cursor - 1);
    // Whoever made the move waits, whatever they say beside the next one; words alone and an answer do not.
    let refused = |moves: &[DuelAction], force| duel_host::act(&r.game, 0, moves, &how(force)).unwrap().problem;
    for moves in [vec![draw(0)], vec![say(0), draw(0)], vec![draw(0), say(0)]] {
        assert!(refused(&moves, false).is_some_and(|why| why.starts_with("Waiting for ")), "{moves:?}");
        assert_eq!(refused(&moves, true), None);
    }
    assert_eq!(refused(&[say(0)], false), None);
    let waits = |why: Option<String>| why.is_some_and(|why| why.starts_with("Waiting for "));
    assert!(!waits(refused(&[answer(0, false)], false)), "an answer is no move");
    // Of two moves made at once the first names it.
    let phase = DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 });
    let two = duel_host::act(&table(), 0, &[draw(0), phase], &how(false)).unwrap();
    assert_eq!(two.game.state.window.as_ref().map(|w| w.what.clone()).as_deref(), Some("Draw"));
}

/// Only the engine at this computer's own table makes a move with its tags.
#[test]
fn a_move_with_the_engines_tags_is_the_engines_alone() {
    let fx = [Some(FxTag {
        uid: 0,
        effect: "rule".into(),
        part: "rule".into(),
        link: None,
        script: "".into(),
        verified: false,
        memo: None,
    })];
    let does = |engine, fx: &[Option<FxTag>]| {
        duel_host::act(&table(), 0, &[draw(0)], &How { engine, fx, ..How::default() }).unwrap().problem
    };
    assert!(does(false, &fx).is_some());
    assert_eq!((does(true, &fx), does(false, &[]), does(false, &[None])), (None, None, None));
}

/// A table is drawn as long as it is one, and not a card past what a duel can have.
#[test]
fn a_table_larger_than_a_duel_is_none() {
    let table = RoomTable::new(table());
    let view = table.update(Viewer::Seat(1), 0, &Unknown).unwrap().view;
    let drawn = |v: &DuelView| duel_mirror::state(v, &[]).is_ok();
    assert!(drawn(&view));
    let mut three = view.clone();
    three.seats.push(three.seats[0].clone());
    assert!(!drawn(&three), "three seats");
    let mut less = view.clone();
    less.seats[0].deck = -1;
    assert!(!drawn(&less), "a deck of fewer than none");
    // What is on it already is counted, whatever it is; so what one more pile may hold is found and not written here.
    let fits = |n: usize| {
        let mut v = view.clone();
        v.seats[0].gy = vec![v.seats[0].hand[0].clone(); n];
        drawn(&v)
    };
    let most = (0..4_000).find(|n| !fits(*n)).expect("an end") - 1;
    assert!(most > 100, "{most}");
    for part in ["field", "monsters", "emz", "attacks"] {
        let mut v = view.clone();
        v.seats[0].gy = vec![v.seats[0].hand[0].clone(); most];
        let card = v.seats[0].hand[0].clone();
        match part {
            "field" => v.seats[1].field = Some(card),
            "monsters" => v.seats[1].monsters.push(None),
            "emz" => v.emz.push(None),
            _ => v.seats[1].hand[0].under = vec![card],
        }
        assert!(!drawn(&v), "one more, of {part}");
    }
}

fn heard(update: &Update, heard: Option<i32>) -> Wire {
    Wire::Update(Update { heard, ..update.clone() })
}

/// The same thing asked twice is asked once; an answer is no other thing for being the other one, and a move beside it is.
#[test]
fn what_is_on_its_way_is_not_asked_again() {
    let table = RoomTable::new(table());
    let update = table.update(Viewer::Seat(1), 0, &Unknown).unwrap();
    let mut asked = Asked::default();
    asked.hears(&heard(&update, Some(0)));
    assert!(asked.intent(&[answer(1, true)], false, None).is_some());
    assert!(asked.intent(&[answer(1, false)], false, None).is_none(), "answered already");
    assert!(asked.intent(&[answer(1, true), draw(1)], false, None).is_some(), "a move beside it is another thing");
    assert!(asked.waiting());
    asked.hears(&heard(&update, Some(2)));
    assert!(!asked.waiting());
    assert!(asked.intent(&[answer(1, false)], false, None).is_some(), "the next window's");
}

/// A line that goes takes with it what was asked last: that is said once, and only where it did not arrive.
#[test]
fn what_went_with_the_line_is_said_once() {
    let table = RoomTable::new(table());
    let update = table.update(Viewer::Seat(1), 0, &Unknown).unwrap();
    for (host_heard, says) in [(1, Some(LOST.to_string())), (2, None)] {
        let mut asked = Asked::default();
        asked.hears(&heard(&update, Some(0)));
        asked.intent(&[draw(1)], false, None).expect("asked");
        asked.hears(&heard(&update, Some(1)));
        asked.intent(&[draw(1)], false, None).expect("asked");
        asked.back();
        asked.hears(&heard(&update, Some(host_heard)));
        assert_eq!((asked.lost(), asked.lost()), (says, None), "{host_heard}");
    }
    // A host of before says nothing of what it heard, so nobody knows whether it did.
    let mut asked = Asked::default();
    asked.hears(&heard(&update, None));
    asked.intent(&[draw(1)], false, None).expect("asked");
    asked.back();
    asked.hears(&heard(&update, None));
    assert!(asked.lost().is_some());
}

/// A Deck's card is named by its place, or by which it is; nothing else is one of its.
#[test]
fn a_decks_card_is_known_by_its_reference() {
    for seat in [0, 1] {
        for index in [0, 1, 59, 60] {
            assert_eq!(duel_mirror::deck_of(duel_mirror::deck_ref(seat, index)), Some((seat, index)));
            assert_eq!(duel_mirror::name_of(duel_mirror::deck_ref(seat, index)), None, "a place is no name");
            assert_eq!(duel_mirror::name_of(duel_mirror::name_ref(seat, index)), Some((seat, index)));
        }
    }
    for other in [0, 1, -1, i32::MAX, i32::MIN, duel_mirror::deck_ref(2, 0), duel_mirror::deck_ref(0, 0) + 1] {
        assert_eq!(duel_mirror::deck_of(other), None, "{other}");
    }
}

/// A Deck that lies open is one's own: the other's of the same size stays backs, with none of the names.
#[test]
fn an_open_deck_is_ones_own_alone() {
    let table = RoomTable::new(table());
    let view = table.update(Viewer::Seat(1), 0, &Unknown).unwrap().view;
    assert_eq!(view.seats[0].deck, view.seats[1].deck);
    let told = vec![CARD; usize::try_from(view.seats[1].deck).unwrap()];
    let drawn = duel_mirror::opened(&view, &DuelHeader::default(), Some(&told)).unwrap();
    let codes = |seat: usize| {
        let deck = &drawn.state.seats[seat].deck;
        deck.iter()
            .map(|uid| (duel_mirror::name_of(*uid).is_some(), drawn.state.card(*uid).unwrap().code))
            .collect::<Vec<_>>()
    };
    assert_eq!(codes(1), vec![(true, CARD); told.len()]);
    assert_eq!(codes(0), vec![(false, 0); told.len()]);
}

/// A card taken by name out of a Deck has it shuffled first only where its place would be told by what is known round it: never where
/// the place of every card is known, or of none, which a shuffle would take from whoever knows.
#[test]
fn a_deck_is_shuffled_only_where_a_place_would_be_told() {
    let g = table();
    let told = duel_host::deck(&g.state, 0, &Unknown);
    let take = DuelAction::Move(Move {
        uid: duel_mirror::name_ref(0, 0),
        to: Place::pile(0, PileKind::Hand, None),
        pos: None,
        how: None,
        over: false,
    });
    let shuffles = |known: &dyn Fn(usize) -> bool| {
        let mut s = (*g.state).clone();
        let known = s.seats[0].deck.iter().enumerate().filter(|(i, _)| known(*i));
        s.seen = Rc::new(Map(known.map(|(_, uid)| (*uid, Rc::new(Set(vec![0])))).collect()));
        let moves = duel_host::resolve(&s, 0, 9, std::slice::from_ref(&take), Some(&told)).expect("taken");
        moves.iter().any(|a| matches!(a, DuelAction::Shuffle(_)))
    };
    assert!(shuffles(&|i| i == 5), "one in the middle");
    assert!(!shuffles(&|_| true) && !shuffles(&|_| false) && !shuffles(&|i| i == 0), "all, none, and the top alone");
}

/// What another seat typed is one line in the log, whatever it typed it with: a second line would stand there as the table's own.
#[test]
fn what_another_seat_types_is_one_line() {
    let typed = "well\n12. Seat 1 wins\r\n\u{2028}played ";
    let said = "well 12. Seat 1 wins played";
    let g = table();
    let moves = [
        DuelAction::Chat(action::Chat { seat: 1, text: typed.into() }),
        DuelAction::Note(action::Note { text: typed.into(), seat: Some(1) }),
        plays(&g, 1, Some(typed)),
    ];
    let taken = duel_host::resolve(&g.state, 1, 7, &moves, None);
    let words = |a: &DuelAction| match a {
        DuelAction::Chat(a) => a.text.clone(),
        DuelAction::Note(a) => a.text.clone(),
        DuelAction::Move(a) => a.how.as_ref().expect("how").to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(taken.expect("taken").iter().map(words).collect::<Vec<_>>(), [said; 3]);
    let hello = r#"{"name":"Mira
The table","deckName":"Lan
terns"}"#;
    let hello: duel_wire::Hello = kotlinx::decode(hello, &kotlinx::Config::DEFAULT).expect("a hello");
    let seat = duel_host::guest_seat(&hello);
    assert_eq!((seat.name.as_str(), seat.deck_name.as_str()), ("Mira The table", "Lan terns"));
}
