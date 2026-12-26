//! `core/duel/search/ladder/LadderRatings.kt`: the ladder read. The Bradley–Terry fit over every game with each
//! player's 95 % range, anchored on the greedy player at 1,000; the sign test on paired deals that a candidate must
//! pass to replace its parent; and the reading of a book of games. Two numbers are borrowed from the Mapper's training
//! gate, `mapper/train/TrainGate.kt`: its sign test and its level (R7 has the rest of it).
//!
//! The fit and the sign test pass through `ln` and `exp`, so their numbers are held to a stated tolerance; what is
//! decided from them (a verdict, an order) is held exactly. The words for Ai (`LadderWords`) are [`super::ladder_words`]'s.
//!
//! Parity lane: `search-ratings`.

use super::super::regret::jcompare;
use super::bench;
use super::ladder::{self, GREEDY, LadderBook, LadderGame, LadderQuestion, LadderRoster};
use crate::everywhere::{exp, ln};

/// `Elo.BASE`: the rating the anchor stands at.
pub const BASE: f64 = 1000.0;
/// `TrainGate.ALPHA`: the sign test's level for one candidate.
pub const ALPHA: f64 = 0.05;
/// `LadderGate.MIN_SEEDS`: the fewest seeds, both games played, a verdict is made on.
pub const MIN_SEEDS: i32 = 24;

const MAX_STEPS: i32 = 10_000;
const Z: f64 = 1.96;

/// `LadderRating`: a player's place on the ladder.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct LadderRating {
    pub player: String,
    pub elo: f64,
    pub low: f64,
    pub high: f64,
    pub games: i32,
    pub score: f64,
}

impl LadderRating {
    /// `overlaps(o)`: the two ranges overlap.
    #[must_use]
    pub fn overlaps(&self, o: &Self) -> bool {
        self.low <= o.high && o.low <= self.high
    }
}

/// `BradleyTerry.fit(players, games, anchor)`: each game a pair and the first's points.
#[must_use]
pub fn fit(players: &[String], games: &[(String, String, f64)], anchor: &str) -> Vec<LadderRating> {
    let mut ids: Vec<String> = vec![anchor.to_string()];
    for p in players {
        if !ids.contains(p) {
            ids.push(p.clone());
        }
    }
    let n = ids.len();
    let at = |p: &str| ids.iter().position(|x| x == p);
    let mut count = vec![vec![0.0_f64; n]; n];
    let mut won = vec![0.0_f64; n];
    let mut played = vec![0_i32; n];
    let mut points = vec![0.0_f64; n];
    for (a, b, s) in games {
        let Some(i) = at(a) else { continue };
        let Some(j) = at(b) else { continue };
        if i == j {
            continue;
        }
        count[i][j] += 1.0;
        count[j][i] += 1.0;
        won[i] += s;
        won[j] += 1.0 - s;
        played[i] += 1;
        played[j] += 1;
        points[i] += s;
        points[j] += 1.0 - s;
    }
    // The prior: one drawn game between each player and the anchor.
    for i in 1..n {
        count[0][i] += 1.0;
        count[i][0] += 1.0;
        won[0] += 0.5;
        won[i] += 0.5;
    }
    let mut pi = vec![1.0_f64; n];
    for _ in 0..MAX_STEPS {
        let mut moved = 0.0_f64;
        for i in 0..n {
            let mut d = 0.0;
            for j in 0..n {
                if j != i && count[i][j] > 0.0 {
                    d += count[i][j] / (pi[i] + pi[j]);
                }
            }
            let next = if d > 0.0 { won[i] / d } else { pi[i] };
            moved = super::super::regret::jmax(moved, (ln(next) - ln(pi[i])).abs());
            pi[i] = next;
        }
        let a = pi[0];
        for p in &mut pi {
            *p /= a;
        }
        if moved < 1e-10 {
            break;
        }
    }
    let theta: Vec<f64> = pi.iter().map(|p| ln(*p)).collect();
    let se = errors(&theta, &count);
    let scale = 400.0 / ln(10.0);
    ids.iter()
        .enumerate()
        .map(|(i, p)| {
            let elo = BASE + scale * theta[i];
            let half = Z * scale * se[i];
            LadderRating {
                player: p.clone(),
                elo,
                low: elo - half,
                high: elo + half,
                games: played[i],
                score: if played[i] == 0 { 0.5 } else { points[i] / f64::from(played[i]) },
            }
        })
        .filter(|r| players.contains(&r.player) || r.player == anchor)
        .collect()
}

#[allow(clippy::many_single_char_names)] // Kotlin's own short names: the sizes, the information, a chance.
/// Each strength's standard error: the information matrix, the anchor's row and column taken out, inverted.
fn errors(theta: &[f64], count: &[Vec<f64>]) -> Vec<f64> {
    let n = theta.len();
    if n <= 1 {
        return vec![0.0; n];
    }
    let m = n - 1;
    let mut h = vec![vec![0.0_f64; m]; m];
    for i in 1..n {
        for j in 0..n {
            if i == j || count[i][j] == 0.0 {
                continue;
            }
            let p = 1.0 / (1.0 + exp(theta[j] - theta[i]));
            let w = count[i][j] * p * (1.0 - p);
            h[i - 1][i - 1] += w;
            if j > 0 {
                h[i - 1][j - 1] -= w;
            }
        }
    }
    let Some(inv) = invert(&h) else {
        return (0..n).map(|i| if i == 0 { 0.0 } else { f64::INFINITY }).collect();
    };
    // `coerceAtLeast(0.0)`: a negative variance is 0, and not a number stays one.
    let floor = |x: f64| if x < 0.0 { 0.0 } else { x };
    (0..n).map(|i| if i == 0 { 0.0 } else { floor(inv[i - 1][i - 1]).sqrt() }).collect()
}

/// `BradleyTerry.invert(a)`: Gauss–Jordan with partial pivoting; none when the matrix is singular.
#[must_use]
#[allow(clippy::many_single_char_names, clippy::needless_range_loop)] // Kotlin's own short names and loops.
pub fn invert(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut m: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..2 * n)
                .map(|j| {
                    if j < n {
                        a[i][j]
                    } else if j - n == i {
                        1.0
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect();
    for c in 0..n {
        let mut p = c;
        for r in c + 1..n {
            if jcompare(m[p][c].abs(), m[r][c].abs()).is_lt() {
                p = r;
            }
        }
        if m[p][c].abs() < 1e-12 {
            return None;
        }
        m.swap(p, c);
        let d = m[c][c];
        for j in 0..2 * n {
            m[c][j] /= d;
        }
        for r in 0..n {
            if r != c {
                let f = m[r][c];
                if f != 0.0 {
                    for j in 0..2 * n {
                        m[r][j] -= f * m[c][j];
                    }
                }
            }
        }
    }
    Some((0..n).map(|i| (0..n).map(|j| m[i][j + n]).collect()).collect())
}

/// `TrainGate.signTest(wins, losses)`: the chance of this many wins or more out of the decisive deals if neither were
/// better, summed in log space.
#[must_use]
pub fn sign_test(wins: i32, losses: i32) -> f64 {
    let m = wins + losses;
    if m == 0 {
        return 1.0;
    }
    let mut log_c = 0.0_f64;
    let mut logs = Vec::with_capacity(usize::try_from(m + 1).unwrap_or(0));
    for k in 0..=m {
        if k > 0 {
            log_c += ln(f64::from(m - k + 1)) - ln(f64::from(k));
        }
        logs.push(log_c - f64::from(m) * ln(2.0));
    }
    let sum = (wins..=m).fold(0.0, |s, k| s + exp(logs[usize::try_from(k).expect("not below 0")]));
    sum.clamp(0.0, 1.0)
}

/// `LadderVerdict`: what the gate decided for a candidate against its parent.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct LadderVerdict {
    pub candidate: String,
    pub parent: String,
    pub seeds: i32,
    pub wins: i32,
    pub losses: i32,
    pub ties: i32,
    pub p: f64,
    pub bar: f64,
    pub pass: bool,
    pub why: String,
}

impl LadderVerdict {
    /// `words`: clearly ahead, not clear yet, or too few deals to say.
    #[must_use]
    pub fn words(&self) -> &'static str {
        if self.seeds < MIN_SEEDS {
            "too few deals"
        } else if self.pass {
            "clearly ahead"
        } else {
            "not clear yet"
        }
    }
}

fn fmt(x: f64) -> String {
    if x < 0.001 {
        return "< 0.001".to_string();
    }
    // `(x * 1000).toInt() / 1000.0`: towards zero, and x is a chance, well inside an Int.
    let whole = (x * 1000.0).trunc();
    crate::kotlin::double_to_string(whole / 1000.0)
}

/// `LadderGate.judge(games, candidate, parent, attempts)`: whether `candidate` beats `parent` on the paired seeds.
#[must_use]
pub fn judge(games: &[LadderGame], candidate: &str, parent: &str, attempts: i32) -> LadderVerdict {
    let pairing = |g: &LadderGame| {
        g.players.len() == 2
            && g.players.iter().all(|p| p == candidate || p == parent)
            && [candidate, parent].iter().all(|x| g.players.iter().any(|p| p == x))
    };
    let mut seeds_seen: Vec<i32> = Vec::new();
    for g in games.iter().filter(|g| pairing(g)) {
        if !seeds_seen.contains(&g.seed) {
            seeds_seen.push(g.seed);
        }
    }
    let (mut wins, mut losses, mut ties, mut seeds) = (0, 0, 0, 0);
    for seed in seeds_seen {
        let gs: Vec<&LadderGame> = games.iter().filter(|g| pairing(g) && g.seed == seed).collect();
        let Some(first) = gs.iter().find(|g| g.players[0] == candidate) else { continue };
        let Some(second) = gs.iter().find(|g| g.players[1] == candidate) else { continue };
        seeds += 1;
        let pts = first.score(candidate).unwrap_or(0.0) + second.score(candidate).unwrap_or(0.0);
        if pts > 1.0 {
            wins += 1;
        } else if pts < 1.0 {
            losses += 1;
        } else {
            ties += 1;
        }
    }
    let p = sign_test(wins, losses);
    let bar = ALPHA / f64::from(attempts.max(1));
    let pass = seeds >= MIN_SEEDS && p < bar;
    let n = |k: i32| if k == 0 { "none".to_string() } else { k.to_string() };
    let counts = format!(
        "ahead on {} deal{}, behind on {}, even on {}",
        n(wins),
        if wins == 1 { "" } else { "s" },
        n(losses),
        n(ties)
    );
    let why = if seeds < MIN_SEEDS {
        format!("{seeds} deal{} played both ways of the {MIN_SEEDS} it needs", if seeds == 1 { "" } else { "s" })
    } else if pass {
        format!("{counts} (p {}, below {})", fmt(p), fmt(bar))
    } else {
        format!("{counts} (p {}; it needs below {})", fmt(p), fmt(bar))
    };
    LadderVerdict {
        candidate: candidate.to_string(),
        parent: parent.to_string(),
        seeds,
        wins,
        losses,
        ties,
        p,
        bar,
        pass,
        why,
    }
}

/// `LadderReading`: every player's rating on the bench as it is, and the verdicts the release states.
#[derive(Debug, Clone)]
#[allow(missing_docs)]
pub struct LadderReading {
    pub ratings: Vec<LadderRating>,
    pub verdicts: Vec<(LadderQuestion, LadderVerdict)>,
    pub games: i32,
    pub owed: i32,
    pub older: i32,
    pub coverage: f64,
}

/// `LadderReading.of(book, roster)`, on `bench` (`Bench.print`).
#[must_use]
pub fn reading(book: &LadderBook, roster: &LadderRoster, bench: &str) -> LadderReading {
    let on = book.on(bench);
    let games: Vec<(String, String, f64)> = on
        .iter()
        .filter(|g| g.players.len() == 2)
        .map(|g| (g.players[0].clone(), g.players[1].clone(), g.score(&g.players[0]).unwrap_or(0.5)))
        .collect();
    let players: Vec<String> =
        roster.all().into_iter().map(|p| p.id).filter(|p| on.iter().any(|g| g.players.contains(p))).collect();
    let mut ratings = if players.is_empty() { Vec::new() } else { fit(&players, &games, GREEDY) };
    ratings.sort_by(|a, b| jcompare(b.elo, a.elo));
    let count = |n: usize| i32::try_from(n).expect("a count the size of an Int");
    LadderReading {
        ratings,
        verdicts: roster
            .questions()
            .into_iter()
            .map(|q| {
                let v = judge(&on, &q.candidate, &q.parent, q.attempts);
                (q, v)
            })
            .collect(),
        games: count(on.len()),
        owed: count(ladder::owed(book, roster, bench).len()),
        older: count(book.games.len()) - count(on.len()),
        coverage: bench::coverage(&bench::kit()),
    }
}
