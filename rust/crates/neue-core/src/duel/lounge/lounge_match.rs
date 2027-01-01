//! `core/duel/lounge/LoungeMatch.kt`: a room's match, one game or the best of three with siding between, and whether a
//! deck sided for the next game is the deck registered for it, card for card.
//!
//! Parity lane: `lounge-rules`.

use std::collections::HashMap;

use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::Deck;

kotlinx_class! {
    /// `MatchScore`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MatchScore {
        /// `bestOf`.
        "bestOf" => pub best_of: i32 = 1,
        /// `wins`, by seat.
        "wins" => pub wins: Vec<i32> = vec![0, 0],
        /// `games` played, draws included.
        "games" => pub games: i32 = 0,
        /// `siding`: between games.
        "siding" => pub siding: bool = false,
        /// `sided`: which seats have, for the next game.
        "sided" => pub sided: Vec<bool> = vec![false, false],
        /// `chooser`: the seat that chooses to go first or second.
        "chooser" => pub chooser: Option<i32> = None,
        /// `first`: the seat going first next game, once the chooser has said.
        "first" => pub first: Option<i32> = None,
    }
}

/// `LoungeMatch.BEST_OF`.
pub const BEST_OF: [i32; 2] = [1, 3];

/// `LoungeMatch.need(bestOf)`.
#[must_use]
pub fn need(best_of: i32) -> i32 {
    (best_of / 2).wrapping_add(1)
}

impl MatchScore {
    /// `winner`.
    #[must_use]
    pub fn winner(&self) -> Option<i32> {
        (0..).zip(&self.wins).find(|(_, w)| **w >= need(self.best_of)).map(|(i, _)| i)
    }

    /// `over`.
    #[must_use]
    pub fn over(&self) -> bool {
        self.winner().is_some()
    }

    /// `game`: the one being played or sided for, from 1.
    #[must_use]
    pub fn game(&self) -> i32 {
        if self.siding { self.games.wrapping_add(1) } else { self.games.max(1) }
    }

    fn won(&self, seat: usize) -> i32 {
        self.wins.get(seat).copied().unwrap_or(0)
    }
}

/// `LoungeMatch.start(bestOf)`: a new match, game one about to deal.
#[must_use]
pub fn start(best_of: i32) -> MatchScore {
    MatchScore {
        best_of: if BEST_OF.contains(&best_of) { best_of } else { 1 },
        wins: vec![0, 0],
        games: 0,
        siding: false,
        sided: vec![false, false],
        chooser: None,
        first: None,
    }
}

/// `LoungeMatch.after(m, winner, wentFirst)`: the match after a game; the loser chooses who goes first, or after a draw the
/// player who went second.
#[must_use]
pub fn after(m: &MatchScore, winner: Option<i32>, went_first: i32) -> MatchScore {
    let won = |(i, w): (i32, &i32)| if Some(i) == winner { w.wrapping_add(1) } else { *w };
    let done = MatchScore {
        best_of: m.best_of,
        wins: (0..).zip(&m.wins).map(won).collect(),
        games: m.games.wrapping_add(1),
        siding: false,
        sided: vec![false, false],
        chooser: None,
        first: None,
    };
    if done.over() || m.best_of <= 1 {
        return done;
    }
    MatchScore { siding: true, chooser: Some(1_i32.wrapping_sub(winner.unwrap_or(went_first))), ..done }
}

/// `LoungeMatch.sided(m, seat, first)`: a seat has sided, and said who goes first when it is the chooser.
#[must_use]
pub fn sided(m: &MatchScore, seat: i32, first: Option<bool>) -> MatchScore {
    if !m.siding || !(0..=1).contains(&seat) {
        return m.clone();
    }
    let chosen = first.filter(|_| m.chooser == Some(seat)).map(|first| if first { seat } else { 1 - seat });
    MatchScore {
        sided: (0..).zip(&m.sided).map(|(i, s)| *s || i == seat).collect(),
        first: chosen.or(m.first),
        ..m.clone()
    }
}

/// `LoungeMatch.ready(m)`: both seats have sided.
#[must_use]
pub fn ready(m: &MatchScore) -> bool {
    m.siding && m.sided.iter().all(|s| *s)
}

/// `LoungeMatch.firstNext(m)`.
#[must_use]
pub fn first_next(m: &MatchScore) -> i32 {
    m.first.or(m.chooser).unwrap_or(0)
}

/// A game by its number in its match: "2 of 3"; and past the last there should be, after a drawn one, "4, best of three" (B1818).
#[must_use]
pub fn numbered(game: i32, best_of: i32) -> String {
    match best_of {
        3 if game > 3 => format!("{game}, best of three"),
        _ => format!("{game} of {best_of}"),
    }
}

/// `LoungeMatch.words(m, names)`.
#[must_use]
pub fn words(m: &MatchScore, names: &[String]) -> String {
    let name = |i: usize, or: &str| names.get(i).cloned().unwrap_or_else(|| or.to_string());
    let score = format!("{} {} \u{2013} {} {}", name(0, "Seat 1"), m.won(0), m.won(1), name(1, "Seat 2"));
    if m.best_of <= 1 {
        score
    } else if let Some(winner) = m.winner() {
        format!("{} won the match, {score}", name(usize::try_from(winner).unwrap_or(0), "A player"))
    } else if m.siding {
        format!("Siding for game {} \u{b7} {score}", m.game())
    } else {
        format!("Game {} \u{b7} {score}", numbered(m.game(), m.best_of))
    }
}

fn counts(deck: &Deck) -> HashMap<CardId, usize> {
    let mut out = HashMap::new();
    for id in deck.main.iter().chain(&deck.extra).chain(&deck.side) {
        *out.entry(*id).or_insert(0) += 1;
    }
    out
}

/// `LoungeMatch.check(kept, proposed, isExtra)`: why a siding is not legal, or none; a card nobody knows is not judged.
#[must_use]
pub fn check(kept: &Deck, proposed: &Deck, is_extra: &dyn Fn(CardId) -> Option<bool>) -> Option<String> {
    let least = kept.main.len().min(40);
    let any = |ids: &[CardId], extra: bool| ids.iter().any(|id| is_extra(*id) == Some(extra));
    if counts(kept) != counts(proposed) {
        Some("Siding moves cards between your decks: none may come in or go out".to_string())
    } else if proposed.side.len() != kept.side.len() {
        Some(format!("Side card for card: your Side Deck stays at {}", kept.side.len()))
    } else if proposed.main.len() < least {
        Some(format!("Your Main Deck needs at least {least} cards"))
    } else if proposed.main.len() > 60 {
        Some("Your Main Deck holds at most 60 cards".to_string())
    } else if proposed.extra.len() > 15 {
        Some("Your Extra Deck holds at most 15 cards".to_string())
    } else if any(&proposed.main, true) {
        Some("An Extra Deck card cannot go in the Main Deck".to_string())
    } else {
        any(&proposed.extra, false).then(|| "Only Extra Deck cards go in the Extra Deck".to_string())
    }
}
