//! `DuelAloudTest`: the other player's moves said aloud (B617): theirs alone, through the person's eyes, the last few of a run.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::log::{DuelGame, DuelHeader, DuelRecord, SeatSetup};
use neue_core::duel::net::duel_wire::Line;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::state::ZoneKind;
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::duel::voice::duel_aloud;

struct Lanterns;

impl DuelCatalog for Lanterns {
    fn info(&self, _: i32) -> Option<DuelCardInfo> {
        Some(DuelCardInfo::new("Paper Lantern", CardKind::Spell))
    }
}

fn by(game: &DuelGame, who: &str, action: DuelAction) -> DuelGame {
    let by = Provenance { by: who.into(), ai_seat: Some(1), ..Provenance::default() };
    let acted = game.act(&[action], Some(1), 0, false, Some(&by), &[]).expect("made");
    assert_eq!(acted.problem, None);
    acted.game
}

fn lp(delta: i32) -> DuelAction {
    DuelAction::Lp(action::Lp { seat: 1, delta, set: None })
}

#[test]
fn only_the_other_players_moves_and_never_a_hidden_card() {
    let seat = |name: &str| SeatSetup { name: name.into(), main: vec![900_000_001; 40], ..SeatSetup::default() };
    let header =
        DuelHeader { id: "t".into(), seed: 42, seats: vec![seat("Sam"), seat("Lamp")], ..DuelHeader::default() };
    let dealt = DuelGame::of(&DuelRecord { header, ..DuelRecord::default() }).expect("a duel");
    let g = by(&dealt, Provenance::TABLE, DuelAction::Draw(action::Draw { seat: 1, n: 1 }));
    let uid = g.state.seat(1).expect("a seat").hand[0];
    let to = Place::Zone(Zone { seat: 1, kind: ZoneKind::Spell, index: 0 });
    let laid = action::Move { uid, to, pos: Some(CardPosition::FaceDownAtk), how: Some("set".into()), over: false };
    let g = by(&g, Provenance::AI, DuelAction::Move(laid));
    let g = by(&g, Provenance::AI, DuelAction::Chat(action::Chat { seat: 1, text: "Well played".into() }));
    let g = by(&g, Provenance::PERSON, lp(-500));
    let g = by(&g, Provenance::GUEST, lp(-700));
    let said = duel_aloud::moves(&g, 0, 0, &Lanterns).expect("read");
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("sets a card") && !said[0].contains("Lantern"), "{}", said[0]);
    assert!(said[1].contains("700"), "{}", said[1]);
    assert_eq!(duel_aloud::moves(&g, g.cursor - 1, 0, &Lanterns).expect("read").len(), 1, "from where it was told");
    assert!(duel_aloud::moves(&g, g.cursor + 9, 0, &Lanterns).expect("read").is_empty());
}

#[test]
fn a_guest_is_read_what_it_was_sent() {
    let line =
        |i: i32, text: &str, seat: Option<i32>, chat: bool| Line { i, text: text.into(), seat, chat, turn: 0, at: 0 };
    let lines = [
        line(3, "Before.", Some(0), false),
        line(4, "Host summons a lantern.", Some(0), false),
        line(5, "Mine.", Some(1), false),
        line(6, "Hello", Some(0), true),
        line(7, "The table's.", None, false),
    ];
    assert_eq!(duel_aloud::sent(&lines, 4, 1), ["Host summons a lantern."]);
}

#[test]
fn a_run_is_shortened_to_its_last_few() {
    let run = |all: &[&str]| duel_aloud::words(&all.iter().map(ToString::to_string).collect::<Vec<_>>());
    assert_eq!(run(&[]), "");
    assert_eq!(run(&["One.", "Two"]), "One. Two.");
    assert_eq!(run(&["A", "B", "C", "D"]), "One move before. B. C. D.");
    assert_eq!(run(&["A", "B", "C", "D", "E"]), "2 moves before. C. D. E.");
    assert_eq!((duel_aloud::LAST, duel_aloud::SETTLE_MS), (3, 700));
}
