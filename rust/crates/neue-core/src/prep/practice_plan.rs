//! `core/prep/PracticePlan.kt`: what to practise next, the games that would narrow the field's range most.

use super::test_stats::{Other, Prior, Rate, Rates, Row, match_win, row_of, smoothed};
use crate::layout::double_to_int;
use crate::shootout::double;

/// `Kind`: the four kinds of game, in the order `smoothed` returns them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Game 1 going first.
    G1First,
    /// Game 1 going second.
    G1Second,
    /// Sided, going first.
    SidedFirst,
    /// Sided, going second.
    SidedSecond,
}

impl Kind {
    /// `entries`.
    pub const ENTRIES: [Self; 4] = [Self::G1First, Self::G1Second, Self::SidedFirst, Self::SidedSecond];

    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::G1First => "G1_FIRST",
            Self::G1Second => "G1_SECOND",
            Self::SidedFirst => "SIDED_FIRST",
            Self::SidedSecond => "SIDED_SECOND",
        }
    }

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::G1First => "Game 1s going first",
            Self::G1Second => "Game 1s going second",
            Self::SidedFirst => "sided games going first",
            Self::SidedSecond => "sided games going second",
        }
    }
}

/// `Step`: games of a kind against an opponent, and the field's range in points before and after them.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    /// The opponent's key.
    pub opponent: String,
    /// Its name.
    pub name: String,
    /// The kind of game.
    pub kind: Kind,
    /// How many.
    pub games: i32,
    /// The range's full width now.
    pub before: f64,
    /// And after them.
    pub after: f64,
}

impl Step {
    /// `gain`.
    #[must_use]
    pub fn gain(&self) -> f64 {
        self.before - self.after
    }
}

/// `PRIOR`: the games' worth of prior each rate leans on.
const PRIOR: i32 = 4;

/// `Known`: games of a kind and how many were won, those logged and those to play at the rate as it stands.
#[derive(Clone, Copy)]
struct Known {
    wins: f64,
    games: f64,
}

impl Known {
    fn of(r: Rate) -> Self {
        Known { wins: double(r.wins), games: double(r.games) }
    }

    fn and(self, more: Option<Known>) -> Self {
        more.map_or(self, |more| Known { wins: self.wins + more.wins, games: self.games + more.games })
    }

    /// The mean of a rate drawn from it leaning on another whose mean is `on`.
    fn mean(self, on: f64) -> f64 {
        (self.wins + double(PRIOR) * on) / (self.games + double(PRIOR))
    }
}

/// `leaning(k, on, spread)`: the variance of a rate drawn from `k` leaning [`PRIOR`] games on another, whose mean is `on` and
/// variance `spread`.
fn leaning(k: Known, on: f64, spread: f64) -> f64 {
    let (n, mean) = (k.games + double(PRIOR), k.mean(on));
    let moves = double(PRIOR * PRIOR) * spread / (n * n);
    (mean * (1.0 - mean) - moves) / (n + 1.0) + moves
}

/// `turn(…)`: what one turn's two kinds of game, Game 1 and sided, add to the variance, as `match_math::field` draws them:
/// with games in neither, one draw of the pooled rate for both; else each leaning on a draw of the other alone, or that draw
/// itself where it has none (B985).
fn turn(logged: [Rate; 2], pooled: Rate, more: [Option<Known>; 2], slopes: [f64; 2]) -> f64 {
    let split = logged.iter().any(|r| r.games > 0);
    if !split && (pooled.games > 0 || more.iter().all(Option::is_none)) {
        let both = slopes[0] + slopes[1];
        return both * both * leaning(Known::of(pooled).and(more[0]).and(more[1]), 0.5, 0.0);
    }
    let [g1, sided] = [Known::of(logged[0]).and(more[0]), Known::of(logged[1]).and(more[1])];
    let [g1_alone, sided_alone] = [leaning(g1, 0.5, 0.0), leaning(sided, 0.5, 0.0)];
    let g1_spread = if g1.games > 0.0 { leaning(g1, sided.mean(0.5), sided_alone) } else { sided_alone };
    let sided_spread = if sided.games > 0.0 { leaning(sided, g1.mean(0.5), g1_alone) } else { g1_alone };
    slopes[0] * slopes[0] * g1_spread + slopes[1] * slopes[1] * sided_spread
}

/// `steps(rows, shares, games, other)`: every opponent with a share, every kind of game, the most narrowing first.
#[must_use]
pub fn steps(rows: &[Row], shares: &[(String, i32)], games: i32, other: Option<Other>) -> Vec<Step> {
    let weighed: Vec<&(String, i32)> = shares.iter().filter(|(_, share)| *share > 0).collect();
    if weighed.is_empty() {
        return Vec::new();
    }
    let total =
        double(weighed.iter().fold(other.map_or(0, |o| o.share.max(0)), |sum, (_, share)| sum.wrapping_add(*share)));
    // Each opponent's rates as they stand, and the match win's slope in each.
    let read: Vec<([f64; 4], [f64; 4])> = weighed
        .iter()
        .map(|(k, _)| {
            let r = smoothed(row_of(rows, k), Prior::default()).array();
            (r, [0, 1, 2, 3].map(|i| slope(r, i)))
        })
        .collect();
    let variance = |add: Option<(usize, usize)>| {
        weighed.iter().zip(&read).enumerate().fold(0.0, |sum, (at, ((k, share), (r, s)))| {
            let w = double(*share) / total;
            let row = row_of(rows, k);
            let logged = |of: fn(&Row) -> Rate| row.map_or(Rate::NONE, of);
            let more =
                |i: usize| (add == Some((at, i))).then(|| Known { wins: r[i] * double(games), games: double(games) });
            let first = [logged(|r| r.pre_first), logged(|r| r.post_first)];
            let second = [logged(|r| r.pre_second), logged(|r| r.post_second)];
            let each = turn(first, logged(|r| r.first), [more(0), more(2)], [s[0], s[2]])
                + turn(second, logged(|r| r.second), [more(1), more(3)], [s[1], s[3]]);
            sum + w * w * each
        })
    };
    let before = width(variance(None));
    let mut out: Vec<Step> = Vec::new();
    for (at, (k, _)) in weighed.iter().enumerate() {
        for (i, kind) in Kind::ENTRIES.into_iter().enumerate() {
            out.push(Step {
                opponent: k.clone(),
                name: row_of(rows, k).map_or_else(|| k.clone(), |r| r.name.clone()),
                kind,
                games,
                before,
                after: width(variance(Some((at, i)))),
            });
        }
    }
    out.sort_by(|a, b| b.gain().total_cmp(&a.gain()));
    out
}

/// `next(rows, shares, games, other)`: the one step that narrows the range most.
#[must_use]
pub fn next(rows: &[Row], shares: &[(String, i32)], games: i32, other: Option<Other>) -> Option<Step> {
    steps(rows, shares, games, other).into_iter().next()
}

fn width(variance: f64) -> f64 {
    2.0 * 1.96 * (if variance < 0.0 { 0.0 } else { variance }).sqrt() * 100.0
}

/// The match win's slope in the rate of kind `i`, by a small step either side.
fn slope(r: [f64; 4], i: usize) -> f64 {
    let h = 1e-4;
    let (mut up, mut down) = (r, r);
    up[i] = if up[i] + h > 1.0 { 1.0 } else { up[i] + h };
    down[i] = if down[i] - h < 0.0 { 0.0 } else { down[i] - h };
    let win = |r: [f64; 4]| match_win(Rates::from_array(r), true);
    (win(up) - win(down)) / (up[i] - down[i])
}

/// `words(step)`: "5 sided games going second against … (−4 points of width)".
#[must_use]
pub fn words(step: &Step) -> String {
    let points = double_to_int(step.gain().round_ties_even()).max(0);
    format!("{} {} against {} (−{points} points of width)", step.games, step.kind.words(), step.name)
}
