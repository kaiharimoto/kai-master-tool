//! `core/duel/voice/DuelAloud.kt`: the other player's moves said aloud (*Say the moves aloud*, B617): the log's own lines as the
//! person's seat may see them, so no hidden card is ever named; each once; a run of quick ones shortened to its last few.

use crate::duel::Thrown;
use crate::duel::log::{DuelEntry, DuelGame};
use crate::duel::net::duel_host;
use crate::duel::net::duel_wire::Line;
use crate::duel::provenance::Provenance;
use crate::duel::verbs::DuelCatalog;

/// `LAST`: the most moves of one run that are said.
pub const LAST: usize = 3;
/// `SETTLE_MS`: how long the table is still before a run of moves is taken for whole.
pub const SETTLE_MS: i64 = 700;

/// `moves(game, from, seat, catalog)`: what somebody else at the table did from entry `from` on, as `seat` saw it: Ai's moves, or
/// another player's.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn moves(game: &DuelGame, from: usize, seat: i32, catalog: &dyn DuelCatalog) -> Result<Vec<String>, Thrown> {
    let at = from.clamp(game.floor.min(game.cursor), game.cursor);
    let lines = duel_host::lines(game, at, Some(seat), catalog)?;
    Ok(lines.into_iter().zip(&game.entries[at..]).filter(|(_, e)| theirs(e)).map(|(line, _)| line.text).collect())
}

/// `sent(lines, from, seat)`: the same from the lines a host sent a guest at `seat`: they are that seat's to see already.
#[must_use]
pub fn sent(lines: &[Line], from: i32, seat: i32) -> Vec<String> {
    let theirs = lines.iter().filter(|l| l.i >= from && l.seat == Some(1 - seat) && !l.chat);
    theirs.map(|l| l.text.clone()).collect()
}

/// Never the person's own, whichever seat's cards they moved; nor the table's draw for a turn, nor talk.
fn theirs(e: &DuelEntry) -> bool {
    e.by.as_ref().is_some_and(|by| !e.action.social() && !by.peek && (by.by_ai() || by.by == Provenance::GUEST))
}

/// `words(moves)`: them as they are said: the last [`LAST`], and how many went before them. Empty for none.
#[must_use]
pub fn words(moves: &[String]) -> String {
    let before = moves.len().saturating_sub(LAST);
    let first = match before {
        0 => None,
        1 => Some("One move before".to_string()),
        many => Some(format!("{many} moves before")),
    };
    let last = moves[before..].iter().map(|m| m.trim_end_matches('.').to_string());
    first.into_iter().chain(last).map(|m| format!("{m}.")).collect::<Vec<_>>().join(" ")
}
