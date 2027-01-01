//! What an attack comes to at a table that is only seen: each side's own part of it, once.

#![allow(clippy::unwrap_used)]

use std::rc::Rc;

use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::battle::DuelBattle;
use neue_core::duel::battle_sent::BattleSent;
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::duel::word::Word;

/// A card's number is its ATK.
struct Numbers;

impl DuelCatalog for Numbers {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        let mut info = DuelCardInfo::new(&format!("Made up {code}"), CardKind::Monster);
        (info.atk, info.def) = (Some(code), Some(code));
        Some(info)
    }
}

fn act(game: &DuelGame, seat: i32, action: DuelAction) -> DuelGame {
    let made = game.act(&[action], Some(seat), 1, false, None, &[]).unwrap();
    assert_eq!(made.problem, None);
    made.game
}

/// One monster of `atk` each, the first seat's turn, in its Battle Phase, its monster attacking the other's.
fn attacked(atk: [i32; 2]) -> (DuelGame, DuelGame, [i32; 2]) {
    let seats =
        atk.map(|code| SeatSetup { name: format!("Player {code}"), main: vec![code; 10], ..SeatSetup::default() });
    let mut game = DuelGame::start(&DuelHeader { seats: seats.to_vec(), ..DuelHeader::default() }, 0).unwrap();
    let mut uids = [0; 2];
    for seat in 0..2 {
        let uid = game.state.seat(seat).unwrap().hand[0];
        uids[usize::try_from(seat).unwrap()] = uid;
        let to = Place::zone(seat, ZoneKind::Monster, 2);
        let pos = Some(CardPosition::FaceUpAtk);
        game = act(&game, seat, DuelAction::Move(action::Move { uid, to, pos, how: None, over: false }));
    }
    let before = act(&game, 0, DuelAction::Phase(action::Phase { phase: DuelPhase::Battle }));
    let attack = action::Attack { seat: 0, attacker: uids[0], target: Some(uids[1]) };
    (before.clone(), act(&before, 0, DuelAction::Attack(attack)), uids)
}

fn words(s: &DuelState, battle: Option<&BattleSent>, seat: i32) -> Vec<String> {
    battle.and_then(|b| b.part(s, seat)).map(|part| DuelBattle::words(s, &part, &Numbers)).unwrap_or_default()
}

fn does(game: &DuelGame, battle: &BattleSent, seat: i32) -> DuelGame {
    let part = battle.part(&game.state, seat).unwrap();
    DuelBattle::actions(&game.state, &part).into_iter().fold(game.clone(), |game, action| act(&game, seat, action))
}

fn next(before: &DuelGame, now: &DuelGame, was: Option<&BattleSent>) -> Option<BattleSent> {
    BattleSent::at(Some(&before.state), &now.state, was, &Numbers)
}

#[test]
fn whoever_loses_does_it_once_and_the_other_has_nothing_to_press() {
    let (before, now, _) = attacked([1900, 500]);
    let battle = next(&before, &now, None);
    assert_eq!(words(&now.state, battle.as_ref(), 1), ["Apply 1400 to Player 500", "Destroy Made up 500"]);
    assert_eq!(words(&now.state, battle.as_ref(), 0), Vec::<String>::new());
    let done = does(&now, battle.as_ref().unwrap(), 1);
    assert_eq!(done.state.seats[1].lp, 6600);
    let after = next(&now, &done, battle.as_ref());
    assert_eq!(words(&done.state, after.as_ref(), 1), Vec::<String>::new(), "nothing is left of it");
}

/// A monster that lies face-down says nothing of its numbers until it is turned up, by its own player.
#[test]
fn an_attack_on_a_face_down_monster_is_worked_out_as_it_is_turned_up() {
    for (atk, hers, mine) in
        [([1900, 500], vec!["Destroy Made up 500"], vec![]), ([500, 700], vec![], vec!["Apply 200 to Player 500"])]
    {
        let (before, _, uids) = attacked(atk);
        let set =
            act(&before, 1, DuelAction::Position(action::Position { uid: uids[1], pos: CardPosition::FaceDownDef }));
        let attack = action::Attack { seat: 0, attacker: uids[0], target: Some(uids[1]) };
        let now = act(&set, 0, DuelAction::Attack(attack));
        let battle = next(&set, &now, None);
        assert_eq!(battle, None);
        let up = act(&now, 1, DuelAction::Position(action::Position { uid: uids[1], pos: CardPosition::FaceUpDef }));
        let battle = next(&now, &up, battle.as_ref());
        assert_eq!(
            (words(&up.state, battle.as_ref(), 1), words(&up.state, battle.as_ref(), 0)),
            (hers.iter().map(ToString::to_string).collect(), mine.iter().map(ToString::to_string).collect())
        );
    }
}

/// Both monsters go: each side has its own, and one's press leaves the other's box standing.
#[test]
fn both_sides_do_their_own_part_in_any_order() {
    for first in [0, 1] {
        let (before, now, uids) = attacked([1000, 1000]);
        let battle = next(&before, &now, None).unwrap();
        let one = does(&now, &battle, first);
        let after = next(&now, &one, Some(&battle)).unwrap();
        assert_eq!(after.part(&one.state, first), None);
        assert_eq!(words(&one.state, Some(&after), 1 - first), ["Destroy Made up 1000"]);
        let both = does(&one, &after, 1 - first);
        let gone = |seat: i32| both.state.seat(seat).unwrap().pile(PileKind::Gy).to_vec();
        assert_eq!((gone(0), gone(1)), (vec![uids[0]], vec![uids[1]]));
    }
}

#[test]
fn it_is_worked_out_again_while_nothing_is_done_and_is_over_with_its_phase_or_a_chain() {
    let (before, now, uids) = attacked([1900, 500]);
    let battle = next(&before, &now, None);
    // Turned to defence, the same battle does no damage.
    let turned = act(&now, 1, DuelAction::Position(action::Position { uid: uids[1], pos: CardPosition::FaceUpDef }));
    let after = next(&now, &turned, battle.as_ref());
    assert_eq!(words(&turned.state, after.as_ref(), 1), ["Destroy Made up 500"]);
    // The table sent again as it was changes nothing of it.
    assert_eq!(next(&turned, &turned, after.as_ref()), after);
    let ended = act(&now, 0, DuelAction::Phase(action::Phase { phase: DuelPhase::Main2 }));
    assert_eq!(next(&now, &ended, battle.as_ref()), None);
    let mut chained = (*now.state).clone();
    let link = action::ChainAdd { seat: 1, uid: Some(uids[1]), note: Word::default(), targets: vec![] };
    let begun = act(&now, 1, DuelAction::ChainAdd(link));
    chained.chain = Rc::clone(&begun.state.chain);
    assert!(!chained.chain.is_empty());
    assert_eq!(BattleSent::at(Some(&now.state), &chained, battle.as_ref(), &Numbers), None);
    // Taken back, it was never declared.
    assert_eq!(BattleSent::at(Some(&now.state), &before.state, battle.as_ref(), &Numbers), None);
    // Coming to a table in the middle of one, whether it was done is not told, so nothing is said.
    assert_eq!(BattleSent::at(None, &now.state, None, &Numbers), None);
}

/// The monster that fell in a battle is brought back, face-up, in the same Battle Phase, by a card whose chain ended what was worked out: its
/// battle is over and is not worked out again.
#[test]
fn a_monster_brought_back_does_not_bring_its_battle_back() {
    let (before, now, uids) = attacked([1900, 500]);
    let battle = next(&before, &now, None);
    let done = does(&now, battle.as_ref().unwrap(), 1);
    let (to, pos) = (Place::zone(1, ZoneKind::Monster, 3), Some(CardPosition::FaceUpAtk));
    let back = act(&done, 1, DuelAction::Move(action::Move { uid: uids[1], to, pos, how: None, over: false }));
    assert_eq!(next(&done, &back, None), None);
}
