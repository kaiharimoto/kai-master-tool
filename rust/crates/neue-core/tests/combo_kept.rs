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
    assert_eq!(written(&placed, &beside), [FIRST, "chain Quiet Bell from field"]);
    assert_eq!(links(&placed, &[FIRST, "chain Quiet Bell from field"]).len(), 2);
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
