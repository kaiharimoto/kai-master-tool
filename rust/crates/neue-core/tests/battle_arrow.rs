//! B1077: the arrow of an attack stands while its battle is still to come, whatever is played meanwhile, and goes as it is
//! applied, at a table with a log and at a guest's, which has none (`DuelBattleTest.theArrowGoesOnceItsBattleIsApplied`).

use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::battle::DuelBattle;
use neue_core::duel::effects::card_script::FxTag;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::state::{Attack, PileKind, ZoneKind};

fn did(g: &DuelGame, action: DuelAction, seat: i32) -> DuelGame {
    tagged(g, action, seat, &[])
}

fn tagged(g: &DuelGame, action: DuelAction, seat: i32, fx: &[Option<FxTag>]) -> DuelGame {
    let made = g.act(&[action], Some(seat), 0, false, None, fx).expect("a table");
    assert_eq!(made.problem, None);
    made.game
}

/// Two monsters on the first seat's field and one on the other's, in the Battle Phase.
fn battle() -> (DuelGame, [i32; 2], i32) {
    let code = fx_ref::cards()[0].id.0;
    let seat = || SeatSetup { main: vec![code; 40], ..SeatSetup::default() };
    let header = DuelHeader { id: "arrow".into(), seed: 3, seats: vec![seat(), seat()], ..DuelHeader::default() };
    let mut g = DuelGame::start(&header, 0).expect("a duel");
    let put = |g: &DuelGame, seat: i32, index: i32| {
        let uid = g.state.seat(seat).expect("a seat").hand[0];
        let to = Place::zone(seat, ZoneKind::Monster, index);
        let (pos, how) = (Some(CardPosition::FaceUpAtk), Some("special".into()));
        (did(g, DuelAction::Move(action::Move { uid, to, pos, how, over: false }), seat), uid)
    };
    let (one, two, theirs);
    (g, one) = put(&g, 0, 1);
    (g, two) = put(&g, 0, 2);
    (g, theirs) = put(&g, 1, 1);
    let phase = DuelAction::Phase(action::Phase { phase: DuelPhase::Battle });
    (did(&g, phase, 0), [one, two], theirs)
}

#[test]
fn the_arrow_goes_once_its_battle_is_applied() {
    let (start, [beast, spark], theirs) = battle();
    let attack = |attacker, target| Attack { seat: 0, attacker, target };
    let declares =
        |a: &Attack| DuelAction::Attack(action::Attack { seat: a.seat, attacker: a.attacker, target: a.target });
    let lp = |seat, delta, set| DuelAction::Lp(action::Lp { seat, delta, set });
    let sent = |before: Option<&DuelGame>, now: &DuelGame, was: Option<&Attack>| {
        DuelBattle::arrow_sent(before.map(|g| &*g.state), &now.state, was)
    };
    assert_eq!(DuelBattle::arrow(&start), None);
    let standing = attack(beast, None);
    let open = did(&start, declares(&standing), 0);
    let link = action::ChainAdd { seat: 1, uid: Some(theirs), note: "".into(), targets: Vec::new() };
    let answered = did(&did(&open, DuelAction::ChainAdd(link), 1), DuelAction::ChainResolve, 1);
    for g in [&open, &answered] {
        assert_eq!(DuelBattle::arrow(g).as_ref(), Some(&standing));
        assert_eq!(sent(None, g, None), None, "come to in the middle of it, nobody says whether it was applied");
    }
    assert_eq!(sent(Some(&start), &open, None).as_ref(), Some(&standing));
    assert_eq!(sent(Some(&open), &answered, Some(&standing)).as_ref(), Some(&standing));
    for made in [lp(1, -700, None), lp(1, 0, Some(3))] {
        let hit = did(&answered, made, 0);
        assert_eq!((DuelBattle::arrow(&hit), sent(Some(&answered), &hit, Some(&standing))), (None, None));
        let later = did(&hit, lp(0, 100, None), 0);
        assert_eq!((DuelBattle::arrow(&later), sent(Some(&hit), &later, None)), (None, None));
        assert_eq!(hit.state.attacks.iter().collect::<Vec<_>>(), [&standing], "it has attacked");
        let second = attack(spark, Some(theirs));
        let next = did(&hit, declares(&second), 0);
        assert_eq!(DuelBattle::arrow(&next).as_ref(), Some(&second));
        assert_eq!(sent(Some(&hit), &next, None).as_ref(), Some(&second));
        // Its attacker gone by battle, the arrow of the one before does not come back.
        let (to, how) = (Place::pile(0, PileKind::Gy, None), Some(DuelBattle::HOW.into()));
        let gone = DuelAction::Move(action::Move { uid: spark, to, pos: None, how, over: false });
        let lost = did(&next, gone, 0);
        assert_eq!(lost.state.attacks.iter().collect::<Vec<_>>(), [&standing]);
        assert_eq!((DuelBattle::arrow(&lost), sent(Some(&next), &lost, Some(&second))), (None, None));
    }
    // Life points gained, and what an effect takes, are no battle; the phase's end is the arrow's.
    let gained = did(&open, lp(0, 500, None), 0);
    let tag = FxTag::of(beast, "e1", "resolve");
    let burnt = tagged(&open, lp(0, -500, None), 0, &[Some(tag)]);
    for g in [&gained, &burnt] {
        assert_eq!(DuelBattle::arrow(g).as_ref(), Some(&standing));
    }
    let after = did(&open, DuelAction::Phase(action::Phase { phase: DuelPhase::Main2 }), 0);
    assert_eq!((DuelBattle::arrow(&after), sent(Some(&open), &after, Some(&standing))), (None, None));
}
