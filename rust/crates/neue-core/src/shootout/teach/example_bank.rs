//! `core/shootout/teach/ExampleBank.kt`: how alike two hands are for judging, the very same hand told from a like one,
//! and the person's judged hands most like a new one.

use crate::shootout::model::trial::Stratum;
use crate::shootout::store::shootout_log::{COMPARE, PERSON, RATE, StoredTrial, TrialNote};
use crate::shootout::{double, double_of};

/// `Situation`: a hand in its situation, cards one a copy; a comparison's right hand is `other`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Situation {
    /// The stratum.
    pub stratum: Stratum,
    /// The hand, a comparison's left.
    pub hand: Vec<i32>,
    /// The opponent's.
    pub opponent: Option<Vec<i32>>,
    /// The hand's turn's draw, when it names one.
    pub draw: Option<i32>,
    /// A comparison's right hand.
    pub other: Option<Vec<i32>>,
    /// Its draw.
    pub other_draw: Option<i32>,
}

fn sorted(cards: &[i32]) -> Vec<i32> {
    let mut out = cards.to_vec();
    out.sort_unstable();
    out
}

/// The same copies, and the same draw where both name one.
fn alike(a: (&[i32], Option<i32>), b: (&[i32], Option<i32>)) -> bool {
    sorted(a.0) == sorted(b.0) && (a.1.is_none() || b.1.is_none() || a.1 == b.1)
}

impl Situation {
    /// `same(o)`: this very hand shown again, a comparison's two in either order.
    #[must_use]
    pub fn same(&self, o: &Self) -> bool {
        if self.stratum != o.stratum || self.opponent.as_deref().map(sorted) != o.opponent.as_deref().map(sorted) {
            return false;
        }
        let (mine, theirs) = ((&self.hand[..], self.draw), (&o.hand[..], o.draw));
        match (&self.other, &o.other) {
            (None, None) => alike(mine, theirs),
            (Some(a), Some(b)) => {
                let (a, b) = ((&a[..], self.other_draw), (&b[..], o.other_draw));
                (alike(mine, theirs) && alike(a, b)) || (alike(mine, b) && alike(a, theirs))
            }
            _ => false,
        }
    }

    /// `of(t)`: a kept trial's; none when its stratum is not one this build knows.
    #[must_use]
    pub fn of(t: &StoredTrial) -> Option<Self> {
        let stratum = Stratum::ENTRIES.into_iter().find(|s| s.name() == t.stratum)?;
        let compare = t.kind == COMPARE;
        Some(Self {
            stratum,
            hand: if compare { t.left.clone() } else { t.hand.clone() },
            opponent: t.opponent.clone(),
            draw: if compare { t.left_sixth } else { t.sixth },
            other: compare.then(|| t.right.clone()),
            other_draw: if compare { t.right_sixth } else { None },
        })
    }
}

/// `Repeats.of(trials)`: the person's answers whose hand they had answered before, by id.
#[must_use]
pub fn repeats(trials: &[StoredTrial]) -> Vec<&str> {
    let mut mine: Vec<&StoredTrial> = trials.iter().filter(|t| t.judge == PERSON && t.given().is_some()).collect();
    mine.sort_by_key(|t| t.at);
    let mut seen: Vec<(Situation, i64)> = Vec::new();
    let mut out: Vec<&str> = Vec::new();
    for t in mine {
        let Some(s) = Situation::of(t) else { continue };
        if seen.iter().any(|(earlier, at)| *at < t.at && s.same(earlier)) && !out.contains(&t.id.as_str()) {
            out.push(&t.id);
        }
        seen.push((s, t.at));
    }
    out
}

/// `Similarity`: by cards, roles, turn and the opponent's interaction, from 0 to 1.
pub struct Similarity<'c> {
    /// A card's role.
    pub role_of: &'c dyn Fn(i32) -> Option<String>,
    /// The opponent's cards that stop a play.
    pub interaction: &'c [i32],
}

/// `Similarity.CARDS`.
pub const CARDS: f64 = 0.4;
/// `Similarity.ROLES`.
pub const ROLES: f64 = 0.2;
/// `Similarity.TURN`.
pub const TURN: f64 = 0.2;
/// `Similarity.OPPONENT`.
pub const OPPONENT: f64 = 0.2;

/// `groupingBy { }.eachCount()`: in the order first seen.
fn counted<K: PartialEq>(keys: impl Iterator<Item = K>) -> Vec<(K, i32)> {
    let mut out: Vec<(K, i32)> = Vec::new();
    for key in keys {
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => out.push((key, 1)),
        }
    }
    out
}

/// Each key of the two, the first's before the second's own, with its count in both.
fn both<K: PartialEq + Clone>(a: &[(K, i32)], b: &[(K, i32)]) -> Vec<(i32, i32)> {
    let of = |list: &[(K, i32)], key: &K| list.iter().find(|(k, _)| k == key).map_or(0, |(_, n)| *n);
    let mut out: Vec<(i32, i32)> = a.iter().map(|(k, n)| (*n, of(b, k))).collect();
    out.extend(b.iter().filter(|(k, _)| of(a, k) == 0).map(|(_, n)| (0, *n)));
    out
}

/// `Similarity.jaccard(a, b)`: the copies in common over the copies in either.
#[must_use]
pub fn jaccard(a: &[i32], b: &[i32]) -> f64 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let pairs = both(&counted(a.iter()), &counted(b.iter()));
    let least: i32 = pairs.iter().map(|(x, y)| x.min(y)).sum();
    let most: i32 = pairs.iter().map(|(x, y)| x.max(y)).sum();
    if most == 0 { 0.0 } else { double(least) / double(most) }
}

/// `Similarity.turn(a, b)`: the same stratum, the same turn in the other game, or the other turn.
#[must_use]
pub fn turn(a: Stratum, b: Stratum) -> f64 {
    if a == b {
        1.0
    } else if a.going_first() == b.going_first() && a.alone() == b.alone() {
        0.7
    } else {
        0.0
    }
}

impl Similarity<'_> {
    /// `of(a, b)`.
    #[must_use]
    pub fn of(&self, a: &Situation, b: &Situation) -> f64 {
        CARDS * jaccard(&a.hand, &b.hand)
            + ROLES * self.roles(&a.hand, &b.hand)
            + TURN * turn(a.stratum, b.stratum)
            + OPPONENT * self.opponent(a.opponent.as_deref(), b.opponent.as_deref())
    }

    fn roles(&self, a: &[i32], b: &[i32]) -> f64 {
        if a.is_empty() || b.is_empty() {
            return if a.is_empty() && b.is_empty() { 1.0 } else { 0.0 };
        }
        let roles = |hand: &[i32]| counted(hand.iter().map(|c| (self.role_of)(*c).unwrap_or_default()));
        let (na, nb) = (double_of(a.len()), double_of(b.len()));
        let distance = both(&roles(a), &roles(b))
            .into_iter()
            .fold(0.0, |sum, (x, y)| sum + (double(x) / na - double(y) / nb).abs());
        1.0 - distance / 2.0
    }

    fn opponent(&self, a: Option<&[i32]>, b: Option<&[i32]>) -> f64 {
        let (a, b) = match (a, b) {
            (Some(a), Some(b)) => (a, b),
            (None, None) => return 1.0,
            _ => return 0.0,
        };
        let stops = |hand: &[i32]| hand.iter().filter(|c| self.interaction.contains(c)).count();
        let (ia, ib) = (stops(a), stops(b));
        let alike = 1.0 - double_of(ia.abs_diff(ib)) / double_of(ia.max(ib).max(1));
        0.5 * alike + 0.5 * jaccard(a, b)
    }
}

/// `Example`: one of the person's judged trials shown to Ai.
#[derive(Debug, Clone, PartialEq)]
pub struct Example {
    /// The trial.
    pub trial: StoredTrial,
    /// How like the new hand it is.
    pub similarity: f64,
    /// The person's notes on it.
    pub notes: Vec<TrialNote>,
}

/// `ExampleBank.K`.
pub const K: usize = 6;

/// `ExampleBank.nearest(target, trials, similarity, notes, k, asOf, exclude)`: the person's blind answers given before
/// `as_of`, the most like the hand first, the later of equals first, never an answer to the very same hand.
#[must_use]
pub fn nearest(
    target: &Situation,
    trials: &[StoredTrial],
    similarity: &Similarity<'_>,
    notes: &[TrialNote],
    k: usize,
    as_of: i64,
    exclude: &[&str],
) -> Vec<Example> {
    let answered =
        |t: &StoredTrial| (t.kind == RATE && t.answer.is_some()) || (t.kind == COMPARE && t.prefer.is_some());
    let mut out: Vec<Example> = trials
        .iter()
        .filter(|t| t.blind() && !exclude.contains(&t.id.as_str()) && t.at < as_of && answered(t))
        .filter_map(|t| Situation::of(t).filter(|s| !target.same(s)).map(|s| (t, s)))
        .map(|(t, s)| Example {
            trial: t.clone(),
            similarity: similarity.of(target, &s),
            notes: notes.iter().filter(|n| n.at < as_of && n.trial == t.id).cloned().collect(),
        })
        .collect();
    out.sort_by(|a, b| b.similarity.total_cmp(&a.similarity).then(b.trial.at.cmp(&a.trial.at)));
    out.truncate(k);
    out
}
