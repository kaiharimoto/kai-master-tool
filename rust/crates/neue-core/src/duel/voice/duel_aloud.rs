//! `core/duel/voice/DuelAloud.kt`: the other player's moves said aloud (*Say the moves aloud*, B617): the log's own lines as the
//! person's seat may see them, so no hidden card is ever named; each once; a run of quick ones shortened to its last few.

use std::collections::{BTreeSet, HashMap};
use std::hash::BuildHasher;

use crate::duel::Thrown;
use crate::duel::action::DuelAction;
use crate::duel::log::{DuelEntry, DuelGame};
use crate::duel::lounge::room_table::PUBLIC;
use crate::duel::net::duel_host;
use crate::duel::net::duel_wire::Line;
use crate::duel::provenance::Provenance;
use crate::duel::state::{DuelState, PileKind};
use crate::duel::verbs::DuelCatalog;
use crate::duel::view::DuelSight;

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

/// `Names`: what the cards of a guest's table are called.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    /// Those the other seat does not see.
    pub hidden: BTreeSet<String>,
    /// Those both do.
    pub seen: BTreeSet<String>,
}

impl Names {
    /// `plus(other)`: `other`'s too: a card that was moved lay hidden before the move, and may not after it.
    pub fn plus(&mut self, other: Names) {
        self.hidden.extend(other.hidden);
        self.seen.extend(other.seen);
    }

    /// `open(text)`: `text` with no hidden name in it. The longest is looked for first, so that a name within a longer one is not
    /// taken for a card of its own.
    #[must_use]
    pub fn open(&self, text: &str) -> String {
        let mut all: Vec<&String> = self.hidden.iter().chain(&self.seen).collect();
        all.sort_by_key(|name| std::cmp::Reverse(name.len()));
        let mut out = String::new();
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let name = all.iter().find(|name| rest.starts_with(name.as_str()));
            match name {
                Some(name) if self.hidden.contains(*name) => out.push_str("a card"),
                Some(name) => out.push_str(name),
                None => out.push(c),
            }
            rest = &rest[name.map_or(c.len_utf8(), |name| name.len())..];
        }
        out
    }
}

/// `names(s, seat, catalog)`: the [`Names`] on the table `s` as `seat`, a guest, sees it. Not those of its Extra Deck: nobody else
/// moves a card there, and two players of one deck would hear half its names as "a card".
#[must_use]
pub fn names(s: &DuelState, seat: i32, catalog: &dyn DuelCatalog) -> Names {
    let mut names = Names::default();
    for uid in s.cards.uids().iter().filter(|uid| DuelSight::sees(s, **uid, Some(seat))) {
        let Some(card) = s.card(*uid) else { continue };
        let name = catalog.info(card.code).map(|info| info.name).unwrap_or_default();
        if name.is_empty() || s.place_of(*uid).is_some_and(|place| place.is_pile(PileKind::Extra)) {
            continue;
        }
        let open = DuelSight::sees(s, *uid, Some(1 - seat));
        if open { &mut names.seen } else { &mut names.hidden }.insert(name);
    }
    names
}

/// `sent(lines, from, seat)`: the same from the lines a host sent a guest at `seat`. They are that seat's to see already;
/// the host may hear them, so they are said by [`Names::open`].
#[must_use]
pub fn sent(lines: &[Line], from: i32, seat: i32) -> Vec<Line> {
    let theirs = lines.iter().filter(|l| l.i >= from && l.seat == Some(1 - seat) && !l.chat);
    theirs.cloned().collect()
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
