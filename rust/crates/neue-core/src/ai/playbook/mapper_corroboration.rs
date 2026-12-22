//! `core/ai/playbook/MapperCorroboration.kt`: a playbook line seen in the Mapper's board library: a board it reached that
//! holds everything the line's end board names, from a starting hand made only of cards the line needs. It corroborates
//! and never contradicts.
//!
//! Parity lane: `ai-line-read`.

use crate::ai::{distinct, first_min};
use crate::duel::effects::goldfish::kit::GoldfishKit;
use crate::duel::mapper::board_library::{BoardEntry, BoardLibrary};
use crate::duel::mapper::board_read::BoardCards;

use super::line_read::{self, BoardCard, Cards, Where};
use super::playbook::{Kind, Play};

/// `Found`: what the library holds for a line: the board and the starting hand the Mapper reached it from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// `board`.
    pub board: String,
    /// `starter`.
    pub starter: Vec<i32>,
}

/// The deck a line is looked up for, and its prints and scripts' as they stand.
pub struct Of<'a> {
    /// `deck`: its Main Deck.
    pub main: &'a [i32],
    /// `extra`.
    pub extra: &'a [i32],
    /// `kit`.
    pub kit: &'a GoldfishKit,
    /// `byName`.
    pub by_name: &'a dyn Fn(&str) -> Option<i32>,
    /// `deckPrint`.
    pub deck_print: &'a str,
    /// `scripts`: the trusted scripts' print.
    pub scripts: &'a str,
}

/// The deck's cards as a line is read against them: canonical passcodes and names, each once.
fn named(main: &[i32], extra: &[i32], kit: &GoldfishKit) -> Vec<(i32, String)> {
    distinct(main.iter().chain(extra).map(|c| kit.canonical(*c))).into_iter().map(|c| (c, kit.name(c))).collect()
}

/// `MapperCorroboration.find(…)`: none when the library is of another deck print or other scripts, the line cannot be read,
/// or no board matches.
#[must_use]
pub fn find(play: &Play, of: &Of<'_>, library: &BoardLibrary) -> Option<Found> {
    if play.kind != Kind::Line
        || library.deck != of.deck_print
        || library.library != of.scripts
        || of.deck_print.is_empty()
    {
        return None;
    }
    let kit = of.kit;
    let read = line_read::read(
        play,
        &Cards {
            deck: &named(of.main, of.extra, kit),
            by_name: &|n| (of.by_name)(n).map(|c| kit.canonical(c)),
            monster: &|c| kit.facts.get(c).is_some_and(|c| c.monster()),
        },
    );
    if !read.outside.is_empty() || !read.unread.is_empty() || read.board.is_empty() {
        return None;
    }
    // Cheapest first: the board with the fewest-card starter inside the needs.
    let meeting = library.boards.iter().filter(|e| !e.stale && meets(&e.cards, &read.board));
    let within = meeting.filter_map(|e| {
        starter_within(e, &read.needs).map(|starter| Found { board: e.key.clone(), starter: starter.clone() })
    });
    first_min(within, |f| f.starter.len())
}

/// `MapperCorroboration.meets(cards, board)`: whether `cards` holds every card of `board` where it says, as many as it
/// says.
#[must_use]
pub fn meets(cards: &BoardCards, board: &[BoardCard]) -> bool {
    board.iter().all(|b| {
        let piles: &[&Vec<i32>] = match b.place {
            Where::Field => &[&cards.monsters, &cards.set_monsters, &cards.spells, &cards.set],
            Where::Set => &[&cards.set, &cards.set_monsters],
            Where::Gy => &[&cards.gy],
            Where::Hand => &[&cards.hand],
            Where::Banished => &[&cards.banished],
        };
        let held = piles.iter().flat_map(|p| p.iter()).filter(|c| **c == b.card).count();
        usize::try_from(b.n).map_or(true, |n| held >= n)
    })
}

/// A starting hand of `e` made only of cards `needs` holds, as many as it holds.
fn starter_within<'a>(e: &'a BoardEntry, needs: &[i32]) -> Option<&'a Vec<i32>> {
    let of = |cards: &[i32], c: i32| cards.iter().filter(|x| **x == c).count();
    e.starters.iter().find(|s| !s.is_empty() && s.iter().all(|c| of(needs, *c) >= of(s, *c)))
}
