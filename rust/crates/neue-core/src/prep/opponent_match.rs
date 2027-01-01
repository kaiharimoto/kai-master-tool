//! `core/prep/OpponentMatch.kt`: opponents by strategy, not by id. An earlier list of today's opponent is found by its
//! cards, else by the cards it is known by, else by name.

use crate::ai::meta::field_builder::similarity;
use crate::everywhere::ln;
use crate::kotlin;
use crate::kotlin::java_hash_map::JavaHashMap;
use crate::model::card::CardId;
use crate::shootout::{double, double_of};
use crate::stored::generated::TestGame;

/// `Opponent`: today's opponent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opponent {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its distinct cards, in order.
    pub cards: Vec<CardId>,
    /// The cards it is known by.
    pub covers: Vec<CardId>,
}

/// `SAME`: two lists this alike are one strategy.
pub const SAME: f64 = 0.5;

/// `Folded`: the games with each earlier list's under today's opponent, and how many each took.
#[derive(Debug, Clone, PartialEq)]
pub struct Folded {
    /// The games.
    pub games: Vec<TestGame>,
    /// By today's id, in the order first taken (Kotlin's is a hash map's).
    pub earlier: Vec<(String, i32)>,
    /// Whether they were put under today's.
    pub included: bool,
}

impl Folded {
    /// `earlierTotal`.
    #[must_use]
    pub fn earlier_total(&self) -> i32 {
        self.earlier.iter().map(|(_, n)| n).sum()
    }
}

/// `fold(games, current, known, include)`: `known` reads an old opponent's cards when the game did not record them.
pub fn fold(
    games: &[TestGame],
    current: &[Opponent],
    known: impl Fn(&str) -> Option<Vec<CardId>>,
    include: bool,
) -> Folded {
    let mut earlier: Vec<(String, i32)> = Vec::new();
    let weights = weights(current);
    let out = games
        .iter()
        .map(|g| {
            if current.iter().any(|o| o.id == g.opponent) {
                return g.clone();
            }
            let Some(to) = match_game(g, current, &known, &weights) else { return g.clone() };
            let today = || TestGame { opponent: to.id.clone(), opponent_name: to.name.clone(), ..g.clone() };
            // One that says no card, as a deck typed by its name or the Lounge's of a friend, is today's by its name and no earlier list.
            let says = g.opponent_cards.as_ref().is_some_and(|ids| !ids.is_empty());
            if !says && known(&g.opponent).is_none_or(|cards| cards.is_empty()) {
                return today();
            }
            match earlier.iter_mut().find(|(id, _)| *id == to.id) {
                Some((_, n)) => *n += 1,
                None => earlier.push((to.id.clone(), 1)),
            }
            if include { today() } else { g.clone() }
        })
        .collect();
    Folded { games: out, earlier, included: include }
}

fn distinct(cards: impl IntoIterator<Item = CardId>) -> Vec<CardId> {
    let mut out: Vec<CardId> = Vec::new();
    for c in cards {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// `match(game, current, known, weights)`: today's opponent the game was an earlier list of.
pub fn match_game<'o>(
    game: &TestGame,
    current: &'o [Opponent],
    known: impl Fn(&str) -> Option<Vec<CardId>>,
    weights: &JavaHashMap<i32, f64>,
) -> Option<&'o Opponent> {
    let recorded = game.opponent_cards.as_ref().map(|ids| distinct(ids.iter().map(|id| CardId(*id))));
    let cards = recorded.filter(|c| !c.is_empty()).or_else(|| known(&game.opponent).filter(|c| !c.is_empty()));
    if let Some(cards) = cards {
        let mut best: Option<(&Opponent, f64)> = None;
        for o in current.iter().filter(|o| !o.cards.is_empty()) {
            let alike = similarity(&o.cards, &cards, weights);
            if best.is_none_or(|(_, most)| alike > most) {
                best = Some((o, alike));
            }
        }
        if let Some((o, alike)) = best
            && alike >= SAME
        {
            return Some(o);
        }
        let by_covers = |o: &&Opponent| !o.covers.is_empty() && o.covers.iter().all(|c| cards.contains(c));
        if let Some(o) = current.iter().find(by_covers) {
            return Some(o);
        }
    }
    let said = if kotlin::is_blank(&game.opponent_name) { &game.opponent } else { &game.opponent_name };
    let name = folded(said);
    current.iter().find(|o| !name.is_empty() && folded(&o.name) == name)
}

/// `weights(current)`: a card every list plays tells none apart.
#[must_use]
pub fn weights(current: &[Opponent]) -> JavaHashMap<i32, f64> {
    let mut lists: Vec<(CardId, i32)> = Vec::new();
    for c in current.iter().flat_map(|o| &o.cards) {
        match lists.iter_mut().find(|(id, _)| id == c) {
            Some((_, n)) => *n += 1,
            None => lists.push((*c, 1)),
        }
    }
    let n = double_of(current.len());
    let mut weights = JavaHashMap::new();
    for (c, k) in lists {
        let w = ln((n + 1.0) / (double(k) + 0.5));
        weights.put(c.0, if w < 0.01 { 0.01 } else { w });
    }
    weights
}

fn folded(name: &str) -> String {
    kotlin::lowercase(kotlin::trim(name))
}

/// `words(n, included)`: "4 games from earlier lists counted"; none for none.
#[must_use]
pub fn words(n: i32, included: bool) -> Option<String> {
    let games = if n == 1 { "game" } else { "games" };
    let counted = if included { "counted" } else { "left out" };
    (n > 0).then(|| format!("{n} {games} from earlier lists {counted}"))
}
