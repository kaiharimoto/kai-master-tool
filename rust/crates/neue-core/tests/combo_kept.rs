//! `ComboKeptTest`: a line kept from the log as a combo is read back as it was made (B1078, B1079), and so is one kept before that.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use std::rc::Rc;

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::ai::combo_recorder::{self, Reader};
use neue_core::duel::ai::combos::{self, Playing};
use neue_core::duel::log::{DuelGame, DuelHeader, DuelRecord, SeatSetup};
use neue_core::duel::rules;
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::verbs::{self, Cancels, CardKind, DuelCardInfo, DuelCatalog, DuelVerb, With};

/// Seat 0's cards by their numbers at the table: the Lantern, the Kite and two Bells, all in its hand.
const LANTERN: i32 = 1;
const BELL: i32 = 3;
const BELL_TWO: i32 = 4;

struct Paper;

impl DuelCatalog for Paper {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        Some(match code {
            1 => DuelCardInfo::new("Paper Lantern", CardKind::Monster),
            2 => DuelCardInfo::new("Paper Kite", CardKind::Monster),
            3 => DuelCardInfo::new("Quiet Bell", CardKind::Spell),
            _ => DuelCardInfo::new(&format!("Example Card {code}"), CardKind::Trap),
        })
    }
}

fn act(g: &DuelGame, actions: &[DuelAction]) -> DuelGame {
    let r = g.act(actions, Some(0), 0, false, None, &[]).expect("made");
    assert_eq!(r.problem, None, "{actions:?}");
    r.game
}

fn moves(uid: i32, to: Place, pos: Option<CardPosition>, how: Option<&'static str>) -> DuelAction {
    DuelAction::Move(action::Move { uid, to, pos, how: how.map(Into::into), over: false })
}

fn start() -> DuelGame {
    let seat = |name: &str, main: Vec<i32>| SeatSetup { name: name.into(), main, ..SeatSetup::default() };
    let sam = [1, 2, 3, 3].into_iter().chain(10..46).collect();
    let seats = vec![seat("Sam", sam), seat("Lamp", (10..50).collect())];
    let header = DuelHeader { id: "k".into(), seed: 42, seats, ..DuelHeader::default() };
    let g = DuelGame::of(&DuelRecord { header, ..DuelRecord::default() }).expect("a duel");
    (LANTERN..=BELL_TWO).fold(g, |g, uid| act(&g, &[moves(uid, Place::pile(0, PileKind::Hand, None), None, None)]))
}

fn does(g: &DuelGame, uid: i32, verb: DuelVerb, zone: Option<Zone>) -> DuelGame {
    let with = With { zone, ..With::default() };
    let r = verbs::actions(&g.state, 0, uid, verb, &Paper, &with, &mut Cancels).expect("a card");
    assert_eq!(r.problem, None);
    act(g, &r.actions)
}

fn played(on: &DuelGame, steps: &[&str]) -> Rc<DuelState> {
    let steps: Vec<String> = steps.iter().map(ToString::to_string).collect();
    let with = Playing { catalog: &Paper, secret: 0, shortcuts: None, guess: None, over: false };
    let run = combos::plan(&on.state, 0, &steps, with).expect("read");
    assert!(run.ok(), "{:?}", run.problem);
    run.steps.iter().fold(on.state.clone(), |s, (_, made)| {
        rules::apply_all(&s, made, Some(0)).expect("a table that holds").expect("made")
    })
}

/// A table in what a combo makes of it: each card's place and face, and the chain.
fn told(s: &DuelState) -> String {
    let cards: Vec<_> = s.cards.values().map(|c| (c.uid, c.pos)).collect();
    let chain: Vec<_> = s.chain.iter().map(|l| l.uid).collect();
    format!("{:?} {cards:?} {chain:?}", s.seats)
}

fn written(from: &DuelGame, to: &DuelGame) -> Vec<String> {
    let reader = Reader { catalog: &Paper, seat: Some(0), secret: 0 };
    combo_recorder::steps(&from.state, &to.entries[from.cursor..to.cursor], reader).expect("read")
}

/// What `to` came to, written as a combo's steps and played from where it began.
fn again(from: &DuelGame, to: &DuelGame, wrote: &[&str]) {
    assert_eq!(written(from, to), wrote);
    assert_eq!(told(&played(from, wrote)), told(&to.state), "{wrote:?}");
}

fn m(n: i32) -> Zone {
    Zone { seat: 0, kind: ZoneKind::Monster, index: n - 1 }
}

fn s(n: i32) -> Zone {
    Zone { seat: 0, kind: ZoneKind::Spell, index: n - 1 }
}

#[test]
fn a_summon_in_defence_position_is_read_back() {
    let start = start();
    let up = act(&start, &[moves(LANTERN, Place::Zone(m(5)), Some(CardPosition::FaceUpDef), Some("special"))]);
    again(&start, &up, &["ss Paper Lantern def from hand to m5"]);
    // As every release until B1078 wrote it.
    let old = played(&start, &["ss Paper Lantern from hand def to m5"]);
    assert_eq!(old.card(LANTERN).map(|c| c.pos), Some(CardPosition::FaceUpDef));
}

#[test]
fn a_card_banished_face_down_from_the_gy_is_read_back() {
    let gone = does(&start(), LANTERN, DuelVerb::Grave, None);
    again(&gone, &does(&gone, LANTERN, DuelVerb::BanishDown, None), &["bfd Paper Lantern from graveyard"]);
    assert_eq!(*played(&gone, &["bfd Paper Lantern from gy"]).seats[0].banished, [LANTERN]);
}

#[test]
fn an_activated_spell_goes_on_the_chain_once() {
    let start = start();
    let on = does(&start, BELL, DuelVerb::Activate, Some(s(3)));
    again(&start, &on, &["activate Quiet Bell from hand to s3"]);
    // Kept until B1079 with its link said again.
    assert_eq!(played(&start, &["activate Quiet Bell from hand to s3", "link Quiet Bell"]).chain.len(), 1);
}

#[test]
fn its_next_effect_and_another_copy_still_go_on_the_chain() {
    const FIRST: &str = "activate Quiet Bell from hand to s3";
    const OTHER: &str = "activate Quiet Bell from hand to s4";
    let start = start();
    let on = does(&start, BELL, DuelVerb::Activate, Some(s(3)));
    let link = action::ChainAdd { seat: 0, uid: Some(BELL), note: "".into(), targets: Vec::new() };
    again(&start, &act(&on, &[DuelAction::ChainAdd(link)]), &[FIRST, "chain Quiet Bell from field"]);
    let links = |on: &DuelGame, steps: &[&str]| played(on, steps).chain.iter().map(|l| l.uid).collect::<Vec<_>>();
    // With no copy in the hand, as it was kept before: its second effect is its own.
    let one = act(&start, &[moves(BELL_TWO, Place::pile(0, PileKind::Banished, None), None, None)]);
    assert_eq!(links(&one, &[FIRST, "link Quiet Bell", "link Quiet Bell"]), [Some(BELL), Some(BELL)]);
    assert_eq!(links(&start, &[FIRST, "link Quiet Bell", "link Quiet Bell"]).len(), 2);
    // The other copy, activated after it, and one that stood there before.
    again(&start, &does(&on, BELL_TWO, DuelVerb::Activate, Some(s(4))), &[FIRST, OTHER]);
    assert_eq!(links(&start, &[FIRST, "link Quiet Bell", OTHER, "link Quiet Bell"]).len(), 2);
    let placed = does(&start, BELL_TWO, DuelVerb::Place, Some(s(1)));
    assert_eq!(links(&placed, &["link Quiet Bell"]).len(), 1);
    let link = action::ChainAdd { seat: 0, uid: Some(BELL_TWO), note: "".into(), targets: Vec::new() };
    let beside = act(&does(&placed, BELL, DuelVerb::Activate, Some(s(3))), &[DuelAction::ChainAdd(link)]);
    assert_eq!(written(&placed, &beside), [FIRST, "link s1"]);
    assert_eq!(links(&placed, &[FIRST, "link s1"]), [Some(BELL), Some(BELL_TWO)]);
    // Something between them, or an activation that is not on the chain any more: the link is a link of its own.
    assert_eq!(links(&start, &[FIRST, "lp -100", "link Quiet Bell"]).len(), 2);
    assert_eq!(links(&on, &["clear chain", "link Quiet Bell"]).len(), 1);
}

#[test]
fn a_flip_summon_comes_up_in_attack() {
    let start = start();
    let set = does(&start, LANTERN, DuelVerb::Set, Some(m(2)));
    again(&set, &does(&set, LANTERN, DuelVerb::Summon, None), &["summon Paper Lantern from field"]);
    // Turned up in Defence, as an effect does, and a Spell that was Set, are flipped.
    let up = DuelAction::Position(action::Position { uid: LANTERN, pos: CardPosition::FaceUpDef });
    again(&set, &act(&set, &[up]), &["flip Paper Lantern"]);
    // Its other copy is in the hand.
    let laid = does(&start, BELL, DuelVerb::Set, Some(s(2)));
    again(&laid, &does(&laid, BELL, DuelVerb::Activate, None), &["flip Quiet Bell", "chain Quiet Bell from field"]);
}

#[test]
fn a_card_of_the_field_is_not_taken_for_its_copy() {
    let start = start();
    let on = does(&start, BELL, DuelVerb::Place, Some(s(3)));
    let on = act(&on, &[moves(BELL_TWO, Place::pile(0, PileKind::Deck, Some(0)), None, None)]);
    again(&on, &does(&on, BELL, DuelVerb::Hand, None), &["Quiet Bell from field to hand"]);
    again(&on, &does(&on, BELL, DuelVerb::Move, Some(s(1))), &["move Quiet Bell from field to s1"]);
    again(&on, &does(&on, BELL, DuelVerb::Grave, None), &["Quiet Bell from field to gy"]);
    // With no copy elsewhere it is said as ever.
    let one = does(&start, LANTERN, DuelVerb::Summon, Some(m(1)));
    again(&one, &does(&one, LANTERN, DuelVerb::Hand, None), &["Paper Lantern to hand"]);
}

#[test]
fn a_card_of_the_other_side_is_said_to_be_theirs() {
    let start = start();
    let theirs = start.state.seats[1].deck[0];
    let name = verbs::name_of(&Paper, start.state.card(theirs).expect("a card"));
    let om = |n: i32| Place::zone(1, ZoneKind::Monster, n - 1);
    let gy = |how| moves(theirs, Place::pile(1, PileKind::Gy, None), None, how);
    let there = act(&start, &[moves(theirs, om(2), Some(CardPosition::FaceUpAtk), None)]);
    again(&there, &act(&there, &[gy(Some("send"))]), &[&format!("their {name} to gy")]);
    again(&there, &act(&there, &[moves(theirs, om(4), None, Some("move"))]), &[&format!("move their {name} to om4")]);
    let gone = act(&there, &[gy(None)]);
    let banished = Place::pile(1, PileKind::Banished, None);
    let out = act(&gone, &[moves(theirs, banished, Some(CardPosition::FaceUpAtk), Some("banish"))]);
    again(&gone, &out, &[&format!("their {name} from gy to banished")]);
}

#[test]
fn life_points_are_said_from_the_side_of_who_keeps_them() {
    let start = start();
    let less = |seat| DuelAction::Lp(action::Lp { seat, delta: -400, set: None });
    let set = |seat| DuelAction::Lp(action::Lp { seat, delta: 0, set: Some(7600) });
    let kept = |seat: i32, a: &DuelAction| {
        let made = start.act(std::slice::from_ref(a), Some(seat), 0, false, None, &[]).expect("made").game;
        let reader = Reader { catalog: &Paper, seat: Some(seat), secret: 0 };
        combo_recorder::steps(&start.state, &made.entries[start.cursor..made.cursor], reader).expect("read")
    };
    // The first seat's are the words they were before B1242.
    assert_eq!(kept(0, &less(0)), ["lp -400"]);
    assert_eq!(kept(0, &set(0)), ["lp =7600"]);
    assert_eq!(kept(0, &less(1)), ["lp opp -400"]);
    assert_eq!(kept(0, &set(1)), ["lp opp =7600"]);
    // The second seat's: their own life points, and the first seat's as the other player's.
    assert_eq!(kept(1, &less(1)), ["lp -400"]);
    assert_eq!(kept(1, &set(1)), ["lp =7600"]);
    assert_eq!(kept(1, &less(0)), ["lp opp -400"]);
    assert_eq!(kept(1, &set(0)), ["lp opp =7600"]);
    for (seat, at) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        for a in [less(at), set(at)] {
            let with = Playing { catalog: &Paper, secret: 0, shortcuts: None, guess: None, over: false };
            let run = combos::plan(&start.state, seat, &kept(seat, &a), with).expect("read");
            let after = rules::apply_all(&start.state, &run.steps[0].1, Some(seat)).expect("a table").expect("made");
            let lp: Vec<i32> = after.seats.iter().map(|x| x.lp).collect();
            assert_eq!(lp, if at == 0 { [7600, 8000] } else { [8000, 7600] }, "seat {seat}, {a:?}");
        }
    }
}

#[test]
fn one_of_two_copies_side_by_side_is_named_by_its_zone() {
    let two = does(&does(&start(), BELL, DuelVerb::Place, Some(s(1))), BELL_TWO, DuelVerb::Place, Some(s(3)));
    again(&two, &does(&two, BELL_TWO, DuelVerb::Hand, None), &["s3 to hand"]);
    again(&two, &does(&two, BELL_TWO, DuelVerb::Grave, None), &["s3 to gy"]);
    again(&two, &does(&two, BELL_TWO, DuelVerb::Move, Some(s(5))), &["move s3 to s5"]);
    again(&two, &does(&two, BELL_TWO, DuelVerb::Activate, None), &["link s3"]);
}

#[test]
fn a_card_turned_over_where_it_lies_is_read_back() {
    let start = start();
    let banished = |uid, pos| moves(uid, Place::pile(0, PileKind::Banished, None), Some(pos), None);
    let out = act(&start, &[banished(LANTERN, CardPosition::FaceUpAtk)]);
    let down = does(&out, LANTERN, DuelVerb::Flip, None);
    assert_eq!(down.state.card(LANTERN).map(|c| c.pos), Some(CardPosition::FaceDownDef));
    again(&out, &down, &["flip Paper Lantern from banished"]);
    again(&down, &does(&down, LANTERN, DuelVerb::Flip, None), &["flip Paper Lantern from banished"]);
    // Beside a copy turned otherwise, by its place there.
    let mixed = act(&out, &[banished(BELL, CardPosition::FaceUpAtk), banished(BELL_TWO, CardPosition::FaceDownDef)]);
    for bell in [BELL, BELL_TWO] {
        let at = mixed.state.seats[0].banished.iter().position(|u| *u == bell).expect("there") + 1;
        again(&mixed, &does(&mixed, bell, DuelVerb::Flip, None), &[&format!("flip ban{at}")]);
    }
}
