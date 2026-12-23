//! `core/duel/replay/Past.kt`: what a move put into a phase gone by leaves to chance, and why it may not be put there. The
//! log's own [`super::replays::insert`] puts it in, and everything after it folds on top: a later entry it makes impossible
//! is struck through, never refused. Finding the place from Ai's words (`parse`, `indexOf`) is R7.8's.
//!
//! Parity lane: `duel-past`.

use std::collections::HashSet;
use std::rc::Rc;

use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::log::{DuelEntry, DuelHeader, DuelSetup};
use crate::duel::rules::{self, DuelRandom, Outcome};
use crate::duel::state::{DuelState, index_of};

/// `PAST_ROLLS`: where a move put into the past takes its dice from, far from any roll the duel makes in play.
const PAST_ROLLS: i32 = 1_000_000;

/// `at.coerceIn(0, size)`.
fn within(at: i32, size: usize) -> usize {
    usize::try_from(at.max(0)).expect("not below 0").min(size)
}

/// `Past.stamp(header, played, at, actions)`: what `actions` put in after `at` entries leave to chance, stamped from the
/// duel's own dice for that place in the log: keyed to how many rolls came before it, never to the log's length, so taking
/// the move back and putting it in again comes out the same.
#[must_use]
pub fn stamp(header: &DuelHeader, played: &[DuelEntry], at: i32, actions: &[DuelAction]) -> Vec<DuelAction> {
    let mut roll =
        index_of(played[..within(at, played.len())].iter().filter(|e| DuelRandom::rolls(&e.action)).count());
    let mut out = Vec::with_capacity(actions.len());
    for a in actions {
        if DuelRandom::rolls(a) {
            out.push(DuelRandom::stamp(a, &mut DuelRandom::for_roll(header.seed, PAST_ROLLS.wrapping_add(roll))));
            roll = roll.wrapping_add(1);
        } else {
            out.push(a.clone());
        }
    }
    out
}

/// `Past.redeals(header, played, at, added, seat)`: why putting `added` in after `at` entries would re-deal what chance gave
/// later, a later draw or random pick taking other cards; none when every one comes out the same, and when `added` does not
/// fit the table there, which the caller says itself.
pub fn redeals(
    header: &DuelHeader,
    played: &[DuelEntry],
    at: i32,
    added: &[DuelAction],
    seat: Option<i32>,
) -> Result<Option<String>, Thrown> {
    let k = within(at, played.len());
    let mut old = DuelSetup::fold(&played[..k], Rc::new(DuelSetup::initial(header)))?.0;
    let Ok(mut new) = rules::apply_all(&old, added, seat)? else { return Ok(None) };
    for e in &played[k..] {
        let a = &e.action;
        let taken = |s: &Rc<DuelState>| -> Result<Option<Rc<DuelState>>, Thrown> {
            Ok(match rules::apply(s, a, e.seat)? {
                Outcome::Ok(next) => Some(next),
                Outcome::Refused(_) => None,
            })
        };
        let (o, n) = (taken(&old)?, taken(&new)?);
        let was = match &o {
            Some(o) => dealt(&old, o, a)?,
            None => None,
        };
        let is = match &n {
            Some(n) => dealt(&new, n, a)?,
            None => None,
        };
        if was.is_some() && was != is {
            let what = if matches!(a, DuelAction::Draw(_)) { "drawn" } else { "picked at random" };
            return Ok(Some(format!(
                "That would change the cards {what} in turn {} \u{2014} a move in a phase gone by never re-deals what was dealt since",
                old.turn
            )));
        }
        old = o.unwrap_or(old);
        new = n.unwrap_or(new);
    }
    Ok(None)
}

/// `dealt(before, after, a)`: the cards `a` dealt by chance: a draw's, a random pick's; none for anything else.
fn dealt(before: &DuelState, after: &DuelState, a: &DuelAction) -> Result<Option<Vec<i32>>, Thrown> {
    Ok(match a {
        DuelAction::Draw(d) => {
            let Ok(seat) = before.seat(d.seat) else { return Ok(None) };
            let n = usize::try_from(d.n).map_err(|_| Thrown::NEGATIVE)?;
            Some(seat.deck.iter().take(n).copied().collect())
        }
        DuelAction::Pick(p) => {
            let mut out = Vec::new();
            for seat in 0..2 {
                let was: HashSet<i32> = before.seat(seat)?.pile(p.to.kind).iter().copied().collect();
                out.extend(after.seat(seat)?.pile(p.to.kind).iter().copied().filter(|u| !was.contains(u)));
            }
            Some(out)
        }
        _ => None,
    })
}
