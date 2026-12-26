//! `core/duel/mapper/train/TrainGate.kt`: what a new network must pass before it takes the place of the one in use, judged
//! on hands neither was trained on, by what the engine measured: never by its own loss, never by Ai's word. One that fails
//! stays a file.
//!
//! Parity lanes: `mapper-run`, `mapper-compare`, `train-gate`.

use crate::ai;
use crate::everywhere::{exp, ln, log10, pow};
use crate::kotlin;
use crate::kotlinx_class;

/// `TrainGate.wilson(p, n, z)`: the Wilson interval of share `p` of `n`. Plain arithmetic and a square root, so bit for bit.
#[must_use]
pub fn wilson(p: f64, n: i32, z: f64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let nf = f64::from(n);
    let z2 = z * z;
    let d = 1.0 + z2 / nf;
    let centre = (p + z2 / f64::from(2_i32.wrapping_mul(n))) / d;
    let half = z * (p * (1.0 - p) / nf + z2 / (4.0 * nf * nf)).sqrt() / d;
    (at_least(centre - half, 0.0), at_most(centre + half, 1.0))
}

/// Kotlin's `coerceAtLeast`: a NaN stays.
fn at_least(x: f64, least: f64) -> f64 {
    if x < least { least } else { x }
}

/// Kotlin's `coerceAtMost`: a NaN stays.
fn at_most(x: f64, most: f64) -> f64 {
    if x > most { most } else { x }
}

/// Kotlin's `coerceIn`: a NaN stays.
pub(super) fn within(x: f64, least: f64, most: f64) -> f64 {
    at_most(at_least(x, least), most)
}

/// `TrainGate.spend(k)`: what attempt `k` may spend of the 5 %: every attempt there will ever be spends no more than it
/// together.
#[must_use]
pub fn spend(k: i32) -> f64 {
    let n = f64::from(k.max(1));
    ALPHA / (n * (n + 1.0))
}

/// `TrainGate.percent(p)`: a small chance as a percentage, to two figures and never in E notation.
#[must_use]
pub fn percent(p: f64) -> String {
    let pc = p * 100.0;
    if pc <= 0.0 {
        return "0 %".to_string();
    }
    let digits = ai::double_to_int(log10(pc).floor());
    let digits = usize::try_from(1_i32.wrapping_sub(digits)).unwrap_or(0);
    let scale = 10.0_f64.powi(i32::try_from(digits).unwrap_or(i32::MAX));
    let whole = format!("{:0>1$}", ai::double_to_long((pc * scale).round_ties_even()), digits + 1);
    let (head, tail) = whole.split_at(whole.len() - digits);
    let text = if digits == 0 { whole.clone() } else { format!("{head}.{tail}") };
    let text = if digits == 0 { text.as_str() } else { text.trim_end_matches('0').trim_end_matches('.') };
    format!("{text} %")
}

/// `TrainGate.ERROR_SLACK`: how much worse a value head may predict and still pass, as a share.
pub const ERROR_SLACK: f64 = 0.05;
/// `TrainGate.ERROR_NEGLIGIBLE`: an error this small, in the trait's own units, is none.
pub const ERROR_NEGLIGIBLE: f64 = 0.02;
/// `TrainGate.MIN_HANDS`: the fewest held-out hands a verdict is made on.
pub const MIN_HANDS: usize = 30;
/// `TrainGate.ALPHA`: what every candidate since the last promotion shares.
pub const ALPHA: f64 = 0.05;
/// `GateHand.TIE`.
pub const TIE: f64 = 1e-9;
/// `Elo.BASE`: where the hand-written order stands.
pub const BASE: f64 = 1000.0;

/// `FrontRecall.auc(front, found, budget)`: how much of the front was found within the budget, and how early: 1 at once, 0
/// not at all. An empty front is 1.
#[must_use]
pub fn auc(front: &[String], found: &[(String, i32)], budget: i32) -> f64 {
    let front = ai::distinct(front.iter());
    if front.is_empty() {
        return 1.0;
    }
    let b = f64::from(budget.max(1));
    let early = |k: &&String| {
        let at = found.iter().rev().find(|(key, _)| key == *k);
        at.map_or(0.0, |(_, at)| within((b - f64::from(*at)) / b, 0.0, 1.0))
    };
    front.iter().map(early).fold(0.0, |sum, x| sum + x) / ai::count(front.len())
}

/// `GateHand`: one held-out hand, by each network's front recall.
#[derive(Debug, Clone, PartialEq)]
pub struct GateHand {
    /// The hand's key.
    pub hand: String,
    /// The candidate's recall.
    pub candidate: f64,
    /// The recall of what it is judged against.
    pub current: f64,
    /// What both were mapped at.
    pub budget: i32,
}

impl GateHand {
    /// `score`: 1 for the candidate, a half for a tie, 0 against it.
    #[must_use]
    pub fn score(&self) -> f64 {
        if self.candidate > self.current + TIE {
            1.0
        } else if self.candidate < self.current - TIE {
            0.0
        } else {
            0.5
        }
    }
}

kotlinx_class! {
    /// `Rated`: a version's search rating: how much sooner its maps find the front, never how well it plays.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Rated {
        /// The version.
        "version" => pub version: i32,
        /// Its rating.
        "elo" => pub elo: f64,
        /// The range's lower end.
        "low" => pub low: f64,
        /// The range's upper end.
        "high" => pub high: f64,
        /// What it was judged against.
        "parent" => pub parent: Option<i32> = None,
        /// The hands it was judged on.
        "hands" => pub hands: i32 = 0,
        /// When.
        "at" => pub at: i64 = 0,
    }
}

/// `Elo.diff(s)`: the rating difference a score share means, within 800 at a clean sweep.
#[must_use]
pub fn elo_diff(s: f64) -> f64 {
    let c = within(s, 0.01, 0.99);
    -400.0 * log10(1.0 / c - 1.0)
}

/// `Elo.expected(d)`.
#[must_use]
pub fn elo_expected(d: f64) -> f64 {
    1.0 / (1.0 + pow(10.0, -d / 400.0))
}

/// `GateVerdict`: what the gate decided, with every number it read.
#[derive(Debug, Clone, PartialEq)]
pub struct GateVerdict {
    /// Whether the candidate takes the place.
    pub promote: bool,
    /// Hands it found more of the front on.
    pub wins: i32,
    /// Fewer.
    pub losses: i32,
    /// As much.
    pub ties: i32,
    /// The sign test's p.
    pub p: f64,
    /// What `p` had to be below.
    pub bar: f64,
    /// Its score share.
    pub score: f64,
    /// The share's 95 % range, from.
    pub low: f64,
    /// And to.
    pub high: f64,
    /// The rating difference that share means.
    pub elo: f64,
    /// The range's.
    pub elo_low: f64,
    /// The range's.
    pub elo_high: f64,
    /// The confirmed boards it no longer finds.
    pub regressed: Vec<String>,
    /// The value heads it predicts worse, or not at all.
    pub worse_heads: Vec<String>,
    /// Why, in words.
    pub why: String,
}

/// The value under `key` in a table kept in the order it was made.
pub(super) fn of(table: &[(String, f64)], key: &str) -> Option<f64> {
    table.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
}

/// `TrainGate.judge(hands, regressed, valueError, currentError, attempts, heads)`: every condition at once: hands enough at
/// one budget, an edge clear by the sign test at this attempt's share, no confirmed board lost, no head predicted worse, and
/// every number a number.
#[must_use]
pub fn judge(
    hands: &[GateHand],
    regressed: &[String],
    value_error: &[(String, f64)],
    current_error: &[(String, f64)],
    attempts: i32,
    heads: &[String],
) -> GateVerdict {
    let n = hands.len();
    let score =
        |of: &dyn Fn(f64) -> bool| i32::try_from(hands.iter().filter(|h| of(h.score())).count()).unwrap_or(i32::MAX);
    let (wins, losses) = (score(&|s| s > 0.75), score(&|s| s < 0.25));
    let count = i32::try_from(n).unwrap_or(i32::MAX);
    let ties = count - wins - losses;
    let p = sign_test(wins, losses);
    let bar = spend(attempts);
    let s = if n == 0 { 0.5 } else { hands.iter().fold(0.0, |sum, h| sum + h.score()) / f64::from(count) };
    let (low, high) = wilson(s, count, 1.96);
    let mut worse_heads = ai::distinct(heads.iter().chain(current_error.iter().map(|(k, _)| k)).cloned());
    worse_heads.sort_by(|a, b| kotlin::compare(a, b));
    worse_heads.retain(|h| match (of(value_error, h), of(current_error, h)) {
        (Some(c), Some(cur)) if c.is_finite() && cur.is_finite() => {
            c > cur * (1.0 + ERROR_SLACK) + 1e-9 && c > ERROR_NEGLIGIBLE
        }
        _ => true,
    });
    let mut budgets = ai::distinct(hands.iter().map(|h| h.budget));
    let bad = hands.iter().filter(|h| !h.candidate.is_finite() || !h.current.is_finite()).count();
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let elo = elo_diff(s);
    let (why, promote) = if n < MIN_HANDS {
        (format!("Judged on {n} held-out hands; {MIN_HANDS} are needed."), false)
    } else if bad > 0 {
        (format!("The recall of {bad} hand{} was not a number.", plural(bad)), false)
    } else if budgets.len() > 1 {
        budgets.sort_unstable();
        let budgets = budgets.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ");
        (format!("The hands were mapped at different budgets ({budgets}); the gate set has one."), false)
    } else if !regressed.is_empty() {
        (format!("It no longer finds {} board{} you confirmed.", regressed.len(), plural(regressed.len())), false)
    } else if !worse_heads.is_empty() {
        (format!("It predicts {} worse than the network in use.", worse_heads.join(", ")), false)
    } else if p < bar {
        let rating = ai::double_to_int(elo);
        let p = thousandths(p);
        (
            format!(
                "It found more of the front on {wins} hands and less on {losses} (p {p}): search rating +{rating}."
            ),
            true,
        )
    } else {
        let (p, bar) = (thousandths(p), thousandths(bar));
        let words = format!(
            "Its edge is not clear yet: more of the front on {wins} hands, less on {losses} (p {p}, needed below {bar})."
        );
        (words, false)
    };
    GateVerdict {
        promote,
        wins,
        losses,
        ties,
        p,
        bar,
        score: s,
        low,
        high,
        elo,
        elo_low: elo_diff(low),
        elo_high: elo_diff(high),
        regressed: regressed.to_vec(),
        worse_heads,
        why,
    }
}

/// `TrainGate.signTest(wins, losses)`: the chance of this many wins or more of the decisive hands by luck alone.
#[must_use]
pub fn sign_test(wins: i32, losses: i32) -> f64 {
    let m = wins.wrapping_add(losses);
    if m == 0 {
        return 1.0;
    }
    // Summed in logarithms, so a few hundred hands never run past a double.
    let mut choose = 0.0;
    let mut sum = 0.0;
    for k in 0..=m {
        if k > 0 {
            choose += ln(f64::from(m - k + 1)) - ln(f64::from(k));
        }
        if k >= wins {
            sum += exp(choose - f64::from(m) * ln(2.0));
        }
    }
    within(sum, 0.0, 1.0)
}

/// `TrainGate.rate(parent, version, v, hands, at)`: its place on the ladder, from the one it was judged against.
#[must_use]
pub fn rate(parent: &Rated, version: i32, v: &GateVerdict, hands: i32, at: i64) -> Rated {
    Rated {
        version,
        elo: parent.elo + v.elo,
        low: parent.elo + v.elo_low,
        high: parent.elo + v.elo_high,
        parent: Some(parent.version),
        hands,
        at,
    }
}

fn thousandths(x: f64) -> String {
    if x < 0.001 {
        "< 0.001".to_string()
    } else {
        kotlin::double_to_string(f64::from(ai::double_to_int(x * 1000.0)) / 1000.0)
    }
}
