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

    /// `named(nameOf)`: said by the deck's own name while no game against it has said one; until then `name` is its id.
    #[must_use]
    pub fn named(&self, name_of: impl FnOnce(&str) -> Option<String>) -> Self {
        let name = (self.name == self.opponent).then(|| name_of(&self.opponent)).flatten();
        Step { name: name.unwrap_or_else(|| self.name.clone()), ..self.clone() }
    }
}

/// `PRIOR`: the games' worth of prior each rate leans on.
const PRIOR: i32 = 4;

struct Cell {
    slope: f64,
    p: f64,
    n: i32,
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
    let cells: Vec<Vec<Cell>> = weighed
        .iter()
        .map(|(k, _)| {
            let row = row_of(rows, k);
            let r = smoothed(row, Prior::default()).array();
            counts(row).into_iter().enumerate().map(|(i, n)| Cell { slope: slope(r, i), p: r[i], n }).collect()
        })
        .collect();
    let variance = |add: Option<(usize, usize)>| {
        weighed.iter().zip(&cells).enumerate().fold(0.0, |sum, (at, ((_, share), cells))| {
            let w = double(*share) / total;
            let each = cells.iter().enumerate().fold(0.0, |sum, (i, c)| {
                let extra = if add == Some((at, i)) { games } else { 0 };
                sum + c.slope * c.slope * c.p * (1.0 - c.p) / double(c.n + PRIOR + extra + 1)
            });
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

/// Each kind's own games; a turn with none in either split counts its pooled ones, as the rates do.
fn counts(row: Option<&Row>) -> [i32; 4] {
    let Some(row) = row else { return [0; 4] };
    let split =
        |r: Rate, pooled: Rate, other: Rate| if r.games == 0 && other.games == 0 { pooled.games } else { r.games };
    [
        split(row.pre_first, row.first, row.post_first),
        split(row.pre_second, row.second, row.post_second),
        split(row.post_first, row.first, row.pre_first),
        split(row.post_second, row.second, row.pre_second),
    ]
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
