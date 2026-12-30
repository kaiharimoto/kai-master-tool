//! B1258: with every move waiting, an answer is no move: a Pass asks nobody again, and whoever responds may go on to.
#![allow(clippy::expect_used)] // A test says what is missing by failing.

use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::net::duel_host::{self, How};
use neue_core::duel::net::duel_wire::{self, ALWAYS};

const EVERY: [Option<&str>; 2] = [Some(ALWAYS), Some(ALWAYS)];

fn table() -> DuelGame {
    let deck = || SeatSetup { main: vec![900_000_034; 40], ..SeatSetup::default() };
    DuelGame::start(&DuelHeader { seed: 7, seats: vec![deck(), deck()], ..DuelHeader::default() }, 0).expect("a duel")
}

fn does(g: &DuelGame, seat: i32, a: DuelAction, windows: [Option<&str>; 2]) -> DuelGame {
    let r = duel_host::act(g, seat, &[a], &How { windows, ..How::default() }).expect("a table that holds");
    assert_eq!(r.problem, None);
    r.game
}

fn draw(seat: i32) -> DuelAction {
    DuelAction::Draw(action::Draw { seat, n: 1 })
}

fn answer(seat: i32, respond: bool) -> DuelAction {
    DuelAction::Answer(action::Answer { seat, respond })
}

fn holds(g: &DuelGame) -> Option<i32> {
    g.state.window.as_ref().map(|w| w.responder)
}

/// Whoever holds a window passes, as one that passes by itself does.
#[test]
fn one_pass_and_it_is_over() {
    let mut g = does(&table(), 0, draw(0), EVERY);
    assert_eq!(holds(&g), Some(1));
    let mut passes = 0;
    while let Some(seat) = holds(&g).filter(|_| passes < 20) {
        g = does(&g, seat, answer(seat, false), EVERY);
        passes += 1;
    }
    assert_eq!(passes, 1);
}

#[test]
fn who_responds_makes_their_move_and_does_not_wait() {
    let asked = does(&table(), 0, draw(0), EVERY);
    let responds = does(&asked, 1, answer(1, true), EVERY);
    assert_eq!(holds(&responds), None);
    let uid = Some(responds.state.seats[1].hand[0]);
    let link = action::ChainAdd { seat: 1, uid, note: "".into(), targets: Vec::new() };
    let made = does(&responds, 1, DuelAction::ChainAdd(link), EVERY);
    assert_eq!(holds(&made), Some(0), "and that is a move, which is asked about");
    let with = |a| duel_wire::opens(&[answer(1, true), a], ALWAYS);
    assert!(with(draw(1)));
    assert!(!with(DuelAction::Decline(action::Decline { seat: 1 })));
}

/// The dice and who goes first are no moves of the duel: whoever has every move wait is asked nothing before it begins.
#[test]
fn the_opening_waits_for_nobody() {
    let roll = DuelAction::OpeningRoll(action::OpeningRoll { seat: 0, values: vec![], toss: None });
    let first = DuelAction::GoFirst(action::GoFirst { seat: 0, first: true });
    assert!(!duel_wire::opens(std::slice::from_ref(&roll), ALWAYS));
    assert!(!duel_wire::opens(std::slice::from_ref(&first), ALWAYS));
    assert!(duel_wire::opens(&[first, draw(0)], ALWAYS));
}
