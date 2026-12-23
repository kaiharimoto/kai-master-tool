//! `core/duel/replay/Past.kt`: where in the log a move made "in turn 2's End Phase" belongs, its chance taken from dice of
//! its own, and whether it would deal a later card again.
//!
//! Parity lanes: `duel-replays`, `duel-past`.

use std::rc::Rc;
use std::sync::LazyLock;

use crate::board::board_card::DuelPhase;
use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::log::{DuelEntry, DuelHeader, DuelSetup};
use crate::duel::rules::{self, DuelRandom, Outcome};
use crate::duel::state::{DuelState, index_of};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `Past.parse(text)`: "t2 ep", "turn 2 end", "2 bp": a turn and a phase, the End Phase when none is named.
#[must_use]
pub fn parse(text: &str) -> Option<(i32, DuelPhase)> {
    static BREAK: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^a-z0-9]+", false));
    let words = BREAK.split(&kotlin::lowercase(text).replace("turn", "t"));
    let turn = words.iter().find_map(|w| kotlin::to_int_or_null(w.strip_prefix('t').unwrap_or(w)))?;
    Some((turn, words.iter().find_map(|w| phase_of(w)).unwrap_or(DuelPhase::End)))
}

fn phase_of(word: &str) -> Option<DuelPhase> {
    match word {
        "dp" | "draw" => Some(DuelPhase::Draw),
        "sp" | "standby" => Some(DuelPhase::Standby),
        "m1" | "mp1" | "main1" | "main" => Some(DuelPhase::Main1),
        "bp" | "battle" => Some(DuelPhase::Battle),
        "m2" | "mp2" | "main2" => Some(DuelPhase::Main2),
        "ep" | "end" => Some(DuelPhase::End),
        _ => None,
    }
}

fn ordinal(phase: DuelPhase) -> Option<usize> {
    DuelPhase::ENTRIES.iter().position(|p| *p == phase)
}

/// The table after an entry, or none where it is struck through.
fn after(s: &Rc<DuelState>, e: &DuelEntry) -> Result<Option<Rc<DuelState>>, Thrown> {
    Ok(match rules::apply(s, &e.action, e.seat)? {
        Outcome::Ok(next) => Some(next),
        Outcome::Refused(_) => None,
    })
}

/// `Past.indexOf(header, played, turn, phase)`: the log position just after the last entry played in that phase; none when
/// it is not gone by yet.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn index_in(
    header: &DuelHeader,
    played: &[DuelEntry],
    turn: i32,
    phase: DuelPhase,
) -> Result<Option<usize>, Thrown> {
    let mut s = Rc::new(DuelSetup::initial(header));
    let mut at = None;
    for (i, e) in played.iter().enumerate() {
        let next = after(&s, e)?.unwrap_or_else(|| s.clone());
        let in_it = ordinal(next.phase) <= ordinal(phase) && e.action != DuelAction::EndTurn;
        if next.turn == turn && (in_it || (at.is_none() && i + 1 == played.len())) {
            at = Some(i + 1);
        }
        s = next;
    }
    // Still in that turn and phase or before it: that is now, not the past.
    let now = s.turn < turn || (s.turn == turn && ordinal(s.phase) <= ordinal(phase));
    Ok(at.filter(|_| !now))
}

/// `PAST_ROLLS`: where a move put into the past takes its dice from, far from any roll the duel makes in play.
const PAST_ROLLS: i32 = 1_000_000;

/// The entries before a place in the log, the place held to it.
fn split(played: &[DuelEntry], at: i32) -> (&[DuelEntry], &[DuelEntry]) {
    played.split_at(usize::try_from(at).unwrap_or(0).min(played.len()))
}

/// `Past.stamp(header, played, at, actions)`: what they leave to chance, stamped from the duel's own dice for that place in
/// the log: by how many rolls came before it, never by the log's length.
#[must_use]
pub fn stamp(header: &DuelHeader, played: &[DuelEntry], at: i32, actions: &[DuelAction]) -> Vec<DuelAction> {
    let before = split(played, at).0;
    let mut roll = index_of(before.iter().filter(|e| DuelRandom::rolls(&e.action)).count());
    let one = |a: &DuelAction| {
        if !DuelRandom::rolls(a) {
            return a.clone();
        }
        let mut dice = DuelRandom::for_roll(header.seed, PAST_ROLLS.wrapping_add(roll));
        roll = roll.wrapping_add(1);
        DuelRandom::stamp(a, &mut dice)
    };
    actions.iter().map(one).collect()
}

/// `Past.redeals(header, played, at, added, seat)`: why putting them in there would deal a later card again, or none.
///
/// # Errors
///
/// Where Kotlin throws.
pub fn redeals(
    header: &DuelHeader,
    played: &[DuelEntry],
    at: i32,
    added: &[DuelAction],
    seat: Option<i32>,
) -> Result<Option<String>, Thrown> {
    let (before, later) = split(played, at);
    let mut old = DuelSetup::fold_dealt(header, before)?.0;
    let Ok(mut new) = rules::apply_all(&old, added, seat)? else { return Ok(None) };
    for e in later {
        let (o, n) = (after(&old, e)?, after(&new, e)?);
        let was = o.as_ref().map(|o| dealt(&old, o, &e.action)).transpose()?.flatten();
        if was.is_some() && was != n.as_ref().map(|n| dealt(&new, n, &e.action)).transpose()?.flatten() {
            let what = if matches!(e.action, DuelAction::Draw(_)) { "drawn" } else { "picked at random" };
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

/// The cards `a` dealt by chance: a draw's, a random pick's; none for anything else.
fn dealt(before: &DuelState, after: &DuelState, a: &DuelAction) -> Result<Option<Vec<i32>>, Thrown> {
    match a {
        DuelAction::Draw(d) => {
            let n = usize::try_from(d.n).map_err(|_| Thrown::NEGATIVE)?;
            Ok(before.seat(d.seat).ok().map(|s| s.deck.iter().take(n).copied().collect()))
        }
        DuelAction::Pick(p) => {
            let mut out = Vec::new();
            for seat in 0..2 {
                let was = before.seat(seat)?.pile(p.to.kind);
                out.extend(after.seat(seat)?.pile(p.to.kind).iter().filter(|u| !was.contains(u)));
            }
            Ok(Some(out))
        }
        _ => Ok(None),
    }
}
