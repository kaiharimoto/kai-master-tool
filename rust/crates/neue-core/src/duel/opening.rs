//! `core/duel/Opening.kt`: the opening roll. Before turn 1 each seat throws two dice; the higher sum wins, a tie throws
//! again, and the winner chooses to go first or second. Until then the turn does not start.
//!
//! Parity lanes: `duel-rules`, `duel-log`.

use std::rc::Rc;

use crate::kotlinx_class;

use super::action::{self, DuelAction};
use super::dice::throw::DiceThrow;
use super::rules::Outcome;
use super::state::DuelState;
use super::text::words::seat_name;

kotlinx_class! {
    /// `Opening`: each seat's dice and throw this round, which round, a tie standing, the winner and who goes first.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Opening {
        /// `dice`.
        "dice" => pub dice: Vec<Vec<i32>> = vec![Vec::new(), Vec::new()],
        /// `throws`.
        "throws" => pub throws: Vec<Option<DiceThrow>> = vec![None, None],
        /// `round`.
        "round" => pub round: i32 = 1,
        /// `tied`.
        "tied" => pub tied: bool = false,
        /// `winner`.
        "winner" => pub winner: Option<i32> = None,
        /// `first`.
        "first" => pub first: Option<i32> = None,
    }
}

impl Default for Opening {
    fn default() -> Self {
        Self {
            dice: vec![Vec::new(), Vec::new()],
            throws: vec![None, None],
            round: 1,
            tied: false,
            winner: None,
            first: None,
        }
    }
}

impl Opening {
    /// `decided`: the winner has chosen.
    #[must_use]
    pub fn decided(&self) -> bool {
        self.first.is_some()
    }

    pub(crate) fn of(&self, seat: i32) -> &[i32] {
        usize::try_from(seat).ok().and_then(|i| self.dice.get(i)).map_or(&[], Vec::as_slice)
    }

    /// `sum(seat)`: the seat's dice this round added up, 0 before it throws.
    pub(crate) fn sum(&self, seat: i32) -> i32 {
        self.of(seat).iter().fold(0_i32, |sum, d| sum.wrapping_add(*d))
    }

    /// `thrown(seat)`.
    /// `waitsOn(seat)`: whether the roll waits on this seat's dice.
    #[must_use]
    pub fn waits_on(&self, seat: i32) -> bool {
        !self.decided() && self.winner.is_none() && (self.tied || !self.thrown(seat))
    }

    pub(crate) fn thrown(&self, seat: i32) -> bool {
        !self.of(seat).is_empty()
    }
}

/// `Opening.roll(s, a)`: the seat's dice down, and the round settled when both have thrown.
pub(crate) fn roll(s: &DuelState, a: &action::OpeningRoll) -> Result<Outcome, super::Thrown> {
    let refused = |why: String| Ok(Outcome::Refused(why));
    let Some(o) = &s.opening else { return refused("This duel has no opening roll".to_string()) };
    if !(0..=1).contains(&a.seat) {
        return refused("No such seat".to_string());
    }
    if o.decided() || o.winner.is_some() {
        return refused("The roll is over".to_string());
    }
    // Unstamped (a preview): the dice are not known yet.
    let values = if a.values.len() == 2 && a.values.iter().all(|v| (1..=6).contains(v)) {
        a.values.clone()
    } else if a.values.is_empty() {
        vec![0, 0]
    } else {
        return refused("Two dice, 1 to 6 each".to_string());
    };
    // A tie stands until either seat throws again: then a new round, both to throw.
    let start = if o.tied {
        Opening {
            dice: vec![Vec::new(), Vec::new()],
            throws: vec![None, None],
            round: o.round.wrapping_add(1),
            tied: false,
            ..o.clone()
        }
    } else {
        // Two places, whatever a damaged duel holds: a throw with none to go in would never settle (B59).
        let mut o = o.clone();
        o.dice.resize(2, Vec::new());
        o.throws.resize(2, None);
        o
    };
    if start.thrown(a.seat) {
        return refused(format!("{} has thrown: the other seat throws now", seat_name(s, a.seat)));
    }
    let seat = usize::try_from(a.seat).expect("0 or 1");
    let next = Opening {
        dice: start.dice.iter().enumerate().map(|(i, d)| if i == seat { values.clone() } else { d.clone() }).collect(),
        throws: start
            .throws
            .iter()
            .enumerate()
            .map(|(i, t)| if i == seat { a.toss.clone() } else { t.clone() })
            .collect(),
        ..start
    };
    if !next.thrown(0) || !next.thrown(1) {
        return Ok(Outcome::Ok(Rc::new(DuelState { opening: Some(next), ..s.clone() })));
    }
    let (a0, a1) = (next.sum(0), next.sum(1));
    let settled =
        if a0 == a1 { Opening { tied: true, ..next } } else { Opening { winner: Some(i32::from(a1 > a0)), ..next } };
    Ok(Outcome::Ok(Rc::new(DuelState { opening: Some(settled), ..s.clone() })))
}

/// `Opening.choose(s, a)`: the winner's choice made; who goes first has turn 1.
pub(crate) fn choose(s: &DuelState, a: &action::GoFirst) -> Outcome {
    let Some(o) = &s.opening else { return Outcome::Refused("This duel has no opening roll".to_string()) };
    if o.decided() {
        return Outcome::Refused("Who goes first is decided".to_string());
    }
    let Some(w) = o.winner else { return Outcome::Refused("Roll first: the higher roll chooses".to_string()) };
    if a.seat != w {
        return Outcome::Refused(format!("{} won the roll and chooses", seat_name(s, w)));
    }
    let first = if a.first { w } else { 1_i32.wrapping_sub(w) };
    Outcome::Ok(Rc::new(DuelState {
        opening: Some(Opening { first: Some(first), ..o.clone() }),
        active: first,
        ..s.clone()
    }))
}

/// `Opening.waits(s, a)`: why `a` waits for the opening roll, or none when it need not.
pub(crate) fn waits(s: &DuelState, a: &DuelAction) -> Option<String> {
    let o = s.opening.as_ref()?;
    if o.decided() {
        return None;
    }
    match a {
        DuelAction::Phase(_) | DuelAction::EndTurn | DuelAction::Propose(_) | DuelAction::Attack(_) => {
            Some(match o.winner {
                None => "Roll for who goes first: drag your dice onto the field, or type roll".to_string(),
                Some(w) => format!("{} won the roll: go first or second?", seat_name(s, w)),
            })
        }
        _ => None,
    }
}
