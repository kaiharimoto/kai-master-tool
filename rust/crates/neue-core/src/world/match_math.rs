//! `core/world/MatchMath.kt`: how sure a matchup is, each rate a Beta posterior from four games' worth of 50 %. World's
//! instruments (R7.6a) read it too.
//!
//! Parity lane: `prep-odds`.

use crate::everywhere::{cos, ln, pow};
use crate::kotlin::random::Random;
use crate::layout::double_to_int;
use crate::prep::policy::ROUND_MINUTES;
use crate::prep::test_stats::{
    Other, Prior, Rate, Rates, Row, beta_cells, expected, games_that_fit, match_win, match_win_timed, row_of,
};
use crate::shootout::double;

/// `PRIOR_GAMES`.
pub const PRIOR_GAMES: i32 = 4;

/// `shrunk(r)`: the rate pulled toward 50 %.
#[must_use]
pub fn shrunk(r: Rate) -> f64 {
    (double(r.wins) + double(PRIOR_GAMES) / 2.0) / double(r.games + PRIOR_GAMES)
}

/// `Interval`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Interval {
    /// The number shown.
    pub point: f64,
    /// Its range's foot.
    pub low: f64,
    /// Its range's top.
    pub high: f64,
}

/// `bestOfThree(first, second, level, grid)`: integrated over both rates' posteriors on a lattice, no seed.
#[must_use]
pub fn best_of_three(first: Rate, second: Rate, level: f64, grid: i32) -> Interval {
    let (wf, ws) = (beta_cells(first, grid), beta_cells(second, grid));
    let at = |i: i32| (double(i) + 0.5) / double(grid);
    let mut values: Vec<(f64, f64)> = Vec::with_capacity(wf.len() * ws.len());
    for (i, f) in (0..grid).zip(&wf) {
        for (j, s) in (0..grid).zip(&ws) {
            values.push((match_win(Rates::alike(at(i), at(j)), true), f * s));
        }
    }
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let tail = (1.0 - level) / 2.0;
    let mut acc = 0.0;
    let mut low = None;
    let mut high = values.last().map_or(0.0, |v| v.0);
    for (v, w) in &values {
        acc += w;
        if low.is_none() && acc >= tail {
            low = Some(*v);
        }
        if acc >= 1.0 - tail {
            high = *v;
            break;
        }
    }
    let low = low.or_else(|| values.first().map(|v| v.0)).unwrap_or(0.0);
    Interval { point: match_win(Rates::alike(shrunk(first), shrunk(second)), true), low, high }
}

/// `field(…)`'s settings: Kotlin's defaults are 4,000 draws from seed 1 at 95 %, no rest of the room, no clock.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldDraws {
    /// Seeded draws of every opponent's rates.
    pub draws: i32,
    /// The seed, part of the answer.
    pub seed: i64,
    /// The interval's level.
    pub level: f64,
    /// The rest of the room, fixed.
    pub other: Option<Other>,
    /// A match too long for the round counted as a loss.
    pub timed: bool,
}

impl Default for FieldDraws {
    fn default() -> Self {
        Self { draws: 4000, seed: 1, level: 0.95, other: None, timed: false }
    }
}

/// `field(rows, shares, …)`: [`expected`] for the point, and the interval from seeded draws of the posteriors.
#[must_use]
pub fn field(rows: &[Row], shares: &[(String, i32)], how: FieldDraws) -> Interval {
    let point = expected(rows, shares, Prior::default(), how.other, how.timed);
    let weighed: Vec<(Option<&Row>, i32)> =
        shares.iter().filter(|(_, share)| *share > 0).map(|(k, share)| (row_of(rows, k), *share)).collect();
    let rest = how.other.filter(|o| o.share > 0);
    let total = double(weighed.iter().fold(0_i32, |sum, (_, share)| sum.wrapping_add(*share)))
        + double(rest.map_or(0, |o| o.share));
    if total == 0.0 || weighed.is_empty() {
        return Interval { point, low: point, high: point };
    }
    let fixed = rest.map_or(0.0, |o| double(o.share) / total * o.match_win);
    let mut random = Random::new(how.seed);
    let mut xs: Vec<f64> = (0..how.draws)
        .map(|_| {
            let field = weighed.iter().fold(0.0, |sum, (row, share)| {
                let r = drawn(&mut random, *row);
                let fits = if how.timed { games_that_fit(row.and_then(|r| r.avg_minutes), ROUND_MINUTES) } else { 3 };
                sum + double(*share) / total * match_win_timed(r, fits, true)
            });
            field + fixed
        })
        .collect();
    xs.sort_by(f64::total_cmp);
    let tail = (1.0 - how.level) / 2.0;
    let last = double(how.draws - 1);
    let at = |x: f64| xs[usize::try_from(double_to_int(x * last)).unwrap_or(0)];
    Interval { point, low: at(tail), high: at(1.0 - tail) }
}

/// One draw of a row's four rates, read as `TestStats.smoothed` reads the point.
fn drawn(random: &mut Random, row: Option<&Row>) -> Rates {
    let (g1_first, sided_first) = turn(random, row.map(|r| [r.pre_first, r.post_first, r.first]));
    let (g1_second, sided_second) = turn(random, row.map(|r| [r.pre_second, r.post_second, r.second]));
    Rates { g1_first, g1_second, sided_first, sided_second }
}

fn draw(random: &mut Random, r: Rate) -> f64 {
    beta(random, double(r.wins) + 2.0, double(r.games - r.wins) + 2.0)
}

/// A turn's Game 1 and sided rates: from its pooled posterior with games in neither, else each leaning on a draw of the
/// other.
fn turn(random: &mut Random, rates: Option<[Rate; 3]>) -> (f64, f64) {
    let [pre, post, pooled] = rates.unwrap_or([Rate::NONE; 3]);
    if pre.games == 0 && post.games == 0 {
        let x = draw(random, pooled);
        return (x, x);
    }
    let pre_alone = draw(random, pre);
    let post_alone = draw(random, post);
    let mut leaning = |r: Rate, on: f64| {
        if r.games == 0 {
            on
        } else {
            beta(random, double(r.wins) + 4.0 * on, double(r.games - r.wins) + 4.0 * (1.0 - on))
        }
    };
    let g1 = leaning(pre, post_alone);
    (g1, leaning(post, pre_alone))
}

/// `beta(random, a, b)`: a Beta draw, both above 0, two Gamma draws.
fn beta(random: &mut Random, a: f64, b: f64) -> f64 {
    let x = gamma(random, a);
    let y = gamma(random, b);
    x / (x + y)
}

/// Marsaglia and Tsang's Gamma, with their boost under 1.
fn gamma(random: &mut Random, shape: f64) -> f64 {
    if shape < 1.0 {
        let above = gamma(random, shape + 1.0);
        let u = random.next_double();
        return above * pow(if u < 1e-300 { 1e-300 } else { u }, 1.0 / shape);
    }
    let d = shape - 1.0 / 3.0;
    let c = 1.0 / (9.0 * d).sqrt();
    loop {
        let (x, root) = loop {
            let x = normal(random);
            let root = 1.0 + c * x;
            if root > 0.0 {
                break (x, root);
            }
        };
        let cube = root * root * root;
        let u = random.next_double();
        if u < 1.0 - 0.0331 * x * x * x * x || ln(u) < 0.5 * x * x + d * (1.0 - cube + ln(cube)) {
            return d * cube;
        }
    }
}

fn normal(random: &mut Random) -> f64 {
    let u = 1.0 - random.next_double();
    let v = random.next_double();
    (-2.0 * ln(u)).sqrt() * cos(2.0 * std::f64::consts::PI * v)
}
