//! `core/duel/voice/DuelAloud.kt`: the other player's moves said aloud (*Say the moves aloud*, B617): the log's own lines as the
//! person's seat may see them, so no hidden card is ever named; each once; a run of quick ones shortened to its last few.

use std::collections::HashMap;
use std::hash::BuildHasher;

use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::log::{DuelEntry, DuelGame};
use crate::duel::lounge::room_table::PUBLIC;
use crate::duel::net::duel_host;
use crate::duel::net::duel_wire::Line;
use crate::duel::provenance::Provenance;
use crate::duel::state::DuelState;
use crate::duel::verbs::DuelCatalog;
use crate::duel::view::DuelSight;
use crate::kotlin;

/// `LAST`: the most moves of one run that are said.
pub const LAST: usize = 3;
/// `SETTLE_MS`: how long the table is still before a run of moves is taken for whole.
pub const SETTLE_MS: i64 = 700;

/// `BACK`: how many entries before the first that is read are known for old: taken back and made again, they are not new.
pub const BACK: usize = 20;

/// `moves(game, from, seat, catalog, heard)`: what somebody else at the table did from entry `from` on, as `seat` saw it: Ai's
/// moves, or another player's. With `heard`, another player may hear it: what only one of the two saw is said as anybody could
/// see it.
///
/// # Errors
///
/// A seat or a card the table does not hold.
pub fn moves(
    game: &DuelGame,
    from: usize,
    seat: i32,
    catalog: &dyn DuelCatalog,
    heard: bool,
) -> Result<Vec<Line>, Thrown> {
    let at = from.clamp(game.floor.min(game.cursor), game.cursor);
    let of = |sight: i32| duel_host::lines(game, at, Some(sight), catalog);
    let mut lines = of(seat)?;
    if heard {
        for ((mine, theirs), open) in lines.iter_mut().zip(of(1 - seat)?).zip(of(PUBLIC)?) {
            if mine.text != theirs.text {
                *mine = open;
            }
        }
    }
    Ok(lines.into_iter().zip(&game.entries[at..]).filter(|(_, e)| theirs(e)).map(|(line, _)| line).collect())
}

/// `sent(lines, from, seat, hidden)`: the same from the lines a host sent a guest at `seat`. They are that seat's to see already;
/// the host may hear them, so a card of the guest's that lies `hidden` is not named.
#[must_use]
pub fn sent(lines: &[Line], from: i32, seat: i32, hidden: &[String]) -> Vec<Line> {
    let theirs = lines.iter().filter(|l| l.i >= from && l.seat == Some(1 - seat) && !l.chat);
    let open = |text: &str| hidden.iter().fold(text.to_string(), |text, name| text.replace(name, "a card"));
    theirs.map(|l| Line { text: open(&l.text), ..l.clone() }).collect()
}

/// `hidden(s, seat, catalog)`: the names of `seat`'s cards in its hand and on its field that the other seat does not see, the
/// longest first.
#[must_use]
pub fn hidden(s: &DuelState, seat: i32, catalog: &dyn DuelCatalog) -> Vec<String> {
    let Some(of) = usize::try_from(seat).ok().and_then(|n| s.seats.get(n)) else { return Vec::new() };
    let laid = of.monsters.iter().chain(of.spells.iter()).chain([&of.field]).chain(s.emz.iter()).filter_map(|uid| *uid);
    let mut names: Vec<String> = Vec::new();
    for uid in of.hand.iter().copied().chain(laid) {
        let Some(card) = s.card(uid).filter(|c| c.controller == seat) else { continue };
        let name = catalog.info(card.code).map(|info| info.name).unwrap_or_default();
        if !name.is_empty() && !names.contains(&name) && !DuelSight::sees(s, uid, Some(1 - seat)) {
            names.push(name);
        }
    }
    names.sort_by_key(|name| std::cmp::Reverse(kotlin::length(name)));
    names
}

/// `fresh(moves, said)`: those of `moves` not in `said` yet, by entry, and put there: a move taken back and made again is not
/// news.
pub fn fresh<S: BuildHasher>(moves: Vec<Line>, said: &mut HashMap<i32, Line, S>) -> Vec<Line> {
    moves.into_iter().filter(|line| said.insert(line.i, line.clone()).as_ref() != Some(line)).collect()
}

/// Never the person's own, whichever seat's cards they moved; nor the table's draw for a turn, nor talk.
fn theirs(e: &DuelEntry) -> bool {
    let talk = matches!(e.action, DuelAction::Chat(_));
    e.by.as_ref().is_some_and(|by| !talk && !by.peek && (by.by_ai() || by.by == Provenance::GUEST))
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
