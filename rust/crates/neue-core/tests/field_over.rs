//! B1192: a person puts another Field Spell over their own, and the one there goes to its owner's GY, as the rules have it.
//! The app's own players and a match are refused as they were.

use std::rc::Rc;

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::ai::combos::{self, Playing};
use neue_core::duel::drop::{self, DropSpot, Held};
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::text::command::{self, Parsed};
use neue_core::duel::verbs::{self, Cancels, DuelVerb, With};

const GROUNDS: i32 = 900_000_051;
const SPELL: i32 = 900_000_034;

fn fz(seat: i32) -> Zone {
    Zone { seat, kind: ZoneKind::Field, index: 0 }
}

/// Both seats' Field Zones taken, the first seat with `code` as its hand's first card.
fn table(code: i32) -> DuelGame {
    let deck = |code: i32| SeatSetup { main: vec![code; 40], ..SeatSetup::default() };
    let header = DuelHeader { seed: 7, seats: vec![deck(code), deck(GROUNDS)], ..DuelHeader::default() };
    let g = DuelGame::start(&header, 0).expect("a duel");
    let lay = |seat: usize| {
        let to = Place::Zone(fz(i32::from(seat == 1)));
        let uid = g.state.seats[seat].hand[4];
        DuelAction::Move(action::Move { uid, to, pos: Some(CardPosition::FaceUpAtk), how: None, over: false })
    };
    let r = g.act(&[lay(0), lay(1)], None, 0, false, None, &[]).expect("a table that holds");
    assert_eq!(r.problem, None);
    r.game
}

/// The moves made at once by the first seat, and what they leave: the new card up or Set, the old in the GY, the other seat's
/// where it was, and all of it one step of Undo.
fn made(g: &DuelGame, actions: &[DuelAction], new: i32, up: bool, what: &str) {
    let (old, theirs) = (g.state.seats[0].field, g.state.seats[1].field);
    let r = g.act(actions, Some(0), 0, false, None, &[]).expect("a table that holds");
    assert_eq!(r.problem, None, "{what}");
    let s = &r.game.state;
    assert_eq!((s.seats[0].field, s.seats[1].field), (Some(new), theirs), "{what}");
    assert_eq!(s.card(new).map(|c| c.face_up()), Some(up), "{what}");
    assert_eq!(s.seats[0].gy.first().copied(), old, "{what}");
    let groups: Vec<i32> = r.game.entries[g.cursor..].iter().map(|e| e.group).collect();
    assert!(groups.len() >= 2 && groups.iter().all(|x| *x == groups[0]), "{what}: {groups:?}");
}

#[test]
fn a_person_puts_a_field_spell_over_their_own_by_every_way() {
    let g = table(GROUNDS);
    let (s, catalog) = (&g.state, bench::kit().catalog);
    let new = s.seats[0].hand[0];
    for (verb, up) in
        [(DuelVerb::Set, false), (DuelVerb::Activate, true), (DuelVerb::Place, true), (DuelVerb::Default, true)]
    {
        for zone in [None, Some(fz(0))] {
            let with = With { zone, over: true, ..With::default() };
            let r = verbs::actions(s, 0, new, verb, &catalog, &with, &mut Cancels).expect("a card");
            made(&g, &r.actions, new, up, &format!("{verb:?} {zone:?} {:?}", r.problem));
        }
    }
    let lines = [
        ("e h1", false),
        ("a h1", true),
        ("place h1", true),
        ("e h1 fz", false),
        ("place h1 in fz", true),
        ("m h1 fz", true),
        ("h1 to fz", true),
    ];
    for (line, up) in lines {
        let Parsed::Actions(p) = command::parse(line, s, 0, &catalog, 7, false).expect("read") else {
            panic!("{line} is read")
        };
        made(&g, &p.actions, new, up, line);
    }
    for alt in [false, true] {
        let held = Held { alt, ..Held::default() };
        let intent = drop::intent(s, new, Some(DropSpot::Zone(fz(0))), &catalog, held).expect("a drop");
        made(&g, &intent.actions, new, !alt, &intent.label);
    }
    let chain = drop::intent(s, new, Some(DropSpot::Chain), &catalog, Held::default()).expect("a drop");
    made(&g, &chain.actions, new, true, "on the chain");
}

/// What a drop will do says that the old one goes, by its name while it lies face-up.
#[test]
fn a_drop_says_that_the_old_one_goes() {
    let g = table(GROUNDS);
    let catalog = bench::kit().catalog;
    let new = g.state.seats[0].hand[0];
    let old = g.state.seats[0].field.expect("a Field Spell");
    let name = verbs::name_of(&catalog, g.state.card(old).expect("the old one"));
    let said = |g: &DuelGame, spot, alt| {
        let held = Held { alt, ..Held::default() };
        drop::intent(&g.state, new, Some(spot), &catalog, held).expect("a drop").label
    };
    let does = |a: DuelAction| g.act(&[a], Some(0), 0, false, None, &[]).expect("a table that holds").game;
    let here = DropSpot::Zone(fz(0));
    assert_eq!(said(&g, here, false), format!("Activate in the Field Zone, {name} to the GY"));
    assert_eq!(said(&g, here, true), format!("Set in the Field Zone, {name} to the GY"));
    assert_eq!(said(&g, DropSpot::Chain, false), format!("Activate, {name} to the GY"));
    let down = does(DuelAction::Position(action::Position { uid: old, pos: CardPosition::FaceDownAtk }));
    assert_eq!(said(&down, here, true), "Set in the Field Zone, the Set card to the GY");
    let empty = does(verbs::replaced(&g.state, 0, &fz(0)).expect("a table that holds").expect("its way out"));
    assert_eq!(
        [said(&empty, here, false), said(&empty, DropSpot::Chain, false)],
        ["Activate in the Field Zone", "Activate"]
    );
}

/// The other seat's Field Zone, a card nobody was shown, and a card that is no Field Spell are as they were.
#[test]
fn nothing_else_goes_over_a_field_spell() {
    let g = table(GROUNDS);
    let (s, catalog) = (&g.state, bench::kit().catalog);
    let new = s.seats[0].hand[0];
    let unseen = Held { unseen: true, ..Held::default() };
    for (zone, held) in [(fz(1), Held::default()), (fz(0), unseen)] {
        assert!(drop::intent(s, new, Some(DropSpot::Zone(zone)), &catalog, held).expect("a drop").none());
    }
    let g = table(SPELL);
    let new = g.state.seats[0].hand[0];
    assert!(
        drop::intent(&g.state, new, Some(DropSpot::Zone(fz(0))), &catalog, Held::default()).expect("a drop").none()
    );
}

/// The road the app's search, a match and the ladder type their moves by, and the verbs asked as they always were.
#[test]
fn the_apps_players_are_refused_as_they_were() {
    let g = table(GROUNDS);
    let catalog = bench::kit().catalog;
    let new = g.state.seats[0].hand[0];
    let plan = |over: bool| {
        let with = Playing { catalog: &catalog, secret: 7, shortcuts: None, guess: None, over };
        combos::plan(&g.state, 0, &["e h1".to_string()], with).expect("a table that holds")
    };
    assert!(plan(false).problem.is_some_and(|p| p.contains("The Field Zone is taken")));
    let ai = plan(true);
    made(&g, &ai.steps[0].1, new, false, "Ai's own line");
    let r = verbs::actions(&Rc::clone(&g.state), 0, new, DuelVerb::Set, &catalog, &With::default(), &mut Cancels);
    assert_eq!(r.expect("a card").problem.as_deref(), Some("The Field Zone is taken"));
    assert_eq!(g.state.seats[0].gy.len(), 0);
    assert!(g.state.seats[0].pile(PileKind::Hand).contains(&new));
}
