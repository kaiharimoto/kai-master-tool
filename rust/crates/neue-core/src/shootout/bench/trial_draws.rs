//! `core/shootout/bench/TrialDraws.kt`: what a trial shows beyond its hands, the turn's draw marked and the cards an
//! effect turns up, each from a shuffle seeded by the situation.

use crate::kotlin::random::Random;
use crate::shootout::fnv;
use crate::shootout::select::proposal::Proposal;

/// `OPENING`: cards in an opening hand before the turn's draw.
pub const OPENING: usize = 5;
/// `MINE`.
pub const MINE: &str = "mine";
/// `THEIRS`.
pub const THEIRS: &str = "theirs";
/// `MY_DRAWS`.
pub const MY_DRAWS: &str = "my-draws";
/// `THEIR_DRAWS`.
pub const THEIR_DRAWS: &str = "their-draws";

/// `Ordered`: a hand with its turn's draw put last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ordered {
    /// The five.
    pub opening: Vec<i32>,
    /// The sixth.
    pub draw: Option<i32>,
}

/// `ordered(ids, seed)`: the turn's draw of six chosen by the seed; a hand of any other size has none.
#[must_use]
pub fn ordered(ids: &[i32], seed: i64) -> Ordered {
    let mut opening = ids.to_vec();
    if ids.len() != OPENING + 1 {
        return Ordered { opening, draw: None };
    }
    let at = Random::new(seed).next_int_until(6);
    let draw = opening.remove(usize::try_from(at).expect("one of six"));
    Ordered { opening, draw: Some(draw) }
}

/// `Shown`: one side's cards after some draws by effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The five.
    pub opening: Vec<i32>,
    /// Taken off the top, in order.
    pub drawn: Vec<i32>,
    /// The turn's draw, now the next card down.
    pub draw: Option<i32>,
    /// An effect took the card the turn would have drawn.
    pub shifted: bool,
}

/// `shown(hand, rest, n, seed)`: after `n` draws by effects, the first of them the marked sixth.
#[must_use]
pub fn shown(hand: &Ordered, rest: &[i32], n: i32, seed: i64) -> Shown {
    let mut deck: Vec<i32> = hand.draw.into_iter().collect();
    deck.extend(drawn(rest, i32::try_from(rest.len()).unwrap_or(i32::MAX), seed));
    let k = usize::try_from(n.max(0)).unwrap_or(0).min(deck.len());
    Shown {
        opening: hand.opening.clone(),
        drawn: deck[..k].to_vec(),
        draw: hand.draw.and_then(|_| deck.get(k).copied()),
        shifted: hand.draw.is_some() && k > 0,
    }
}

/// `deckSize(hand, rest)`: how many cards an effect can draw.
#[must_use]
pub fn deck_size(hand: &Ordered, rest: &[i32]) -> usize {
    rest.len() + usize::from(hand.draw.is_some())
}

/// `drawn(rest, n, seed)`: the first `n` of one shuffle, so a longer ask extends a shorter.
#[must_use]
pub fn drawn(rest: &[i32], n: i32, seed: i64) -> Vec<i32> {
    let n = usize::try_from(n.max(0)).unwrap_or(0);
    if n == 0 || rest.is_empty() {
        return Vec::new();
    }
    let mut out = Random::new(seed).shuffled(rest);
    out.truncate(n);
    out
}

/// `seed(p, what)`: one seed a situation and purpose, so a hand shown again is the same situation.
#[must_use]
pub fn seed_for(p: &Proposal, what: &str) -> i64 {
    let stratum = p.stratum().name();
    let situation = match (what, p) {
        (THEIRS | THEIR_DRAWS, _) => {
            format!(
                "{stratum}|{}",
                p.opponent().map_or_else(|| "null".to_string(), super::super::model::hand::Hand::to_text)
            )
        }
        (_, Proposal::Rate(r)) => format!("{stratum}|{}", r.hand.to_text()),
        (_, Proposal::Compare(c)) => format!("{stratum}|{}|{}", c.left.to_text(), c.right.to_text()),
    };
    seed(&situation, what)
}

/// `seed(trialId, what)`.
#[must_use]
pub fn seed(trial: &str, what: &str) -> i64 {
    fnv(&format!("{trial}/{what}"))
}

/// `SeenDraws`: what a trial showed beyond its hands, kept with the answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeenDraws {
    /// Your turn's draw as shown.
    pub turn_draw: Option<i32>,
    /// Theirs.
    pub their_turn_draw: Option<i32>,
    /// Cards you turned up for your draws by effects.
    pub drew: Vec<i32>,
    /// For theirs.
    pub they_drew: Vec<i32>,
}
