//! `core/ai/lab/LabReading.kt`: a trial read as pairs: each measure the pairs' differences B - A, their mean with a 95 %
//! interval and the exact sign test, kai's picks and each judge's tally beside them.
//!
//! Parity lane: `harness-lab`.

use super::guide_measures::GuideMeasures;
use super::lab_judge;
use super::lab_trial::RunRecord;
use crate::ai::{double_to_long, long_to_double};
use crate::duel::mapper::compare::paired::mcnemar;
use crate::kotlin;
use crate::kotlinx_class;

kotlinx_class! {
    /// `LabReading.Measure`: one measure across the pairs.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Measure {
        /// Its name.
        "name" => pub name: String,
        /// A's mean.
        "a" => pub a: f64,
        /// B's mean.
        "b" => pub b: f64,
        /// The mean of B - A.
        "meanDiff" => pub mean_diff: f64,
        /// The 95 % interval's low end; none with fewer than two pairs.
        "low" => pub low: Option<f64> = None,
        /// Its high end.
        "high" => pub high: Option<f64> = None,
        /// Pairs where B was higher.
        "bUp" => pub b_up: i32,
        /// Pairs where A was.
        "aUp" => pub a_up: i32,
        /// The sign test's p.
        "p" => pub p: f64,
        /// The pairs read.
        "n" => pub n: i32,
        /// What it says.
        "call" => pub call: String,
    }
}

kotlinx_class! {
    /// `LabReading.Reading`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Reading {
        /// The trial.
        "trial" => pub trial: String,
        /// Arm A.
        "armA" => pub arm_a: String,
        /// Arm B.
        "armB" => pub arm_b: String,
        /// The pairs read.
        "pairs" => pub pairs: i32,
        /// The pairs left out.
        "leftOut" => pub left_out: i32,
        /// Every measure.
        "measures" => pub measures: Vec<Measure>,
        /// Pairs where kai chose A's book.
        "kaiA" => pub kai_a: i32 = 0,
        /// Pairs where kai chose B's.
        "kaiB" => pub kai_b: i32 = 0,
        /// Pairs not yet picked.
        "kaiOpen" => pub kai_open: i32 = 0,
        /// The picks' sign test.
        "kaiP" => pub kai_p: f64 = 1.0,
        /// Which reads better, kai's word: A's.
        "readsA" => pub reads_a: i32 = 0,
        /// B's.
        "readsB" => pub reads_b: i32 = 0,
        /// Each judge's tally.
        "judges" => pub judges: Vec<JudgeCount> = Vec::new(),
    }
}

kotlinx_class! {
    /// `LabReading.JudgeCount`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct JudgeCount {
        /// Who judged.
        "judge" => pub judge: String,
        /// It is the writer's own connection.
        "weak" => pub weak: bool = false,
        /// Pairs A won.
        "a" => pub a: i32 = 0,
        /// Pairs B won.
        "b" => pub b: i32 = 0,
        /// Ties.
        "tie" => pub tie: i32 = 0,
        /// Pairs whose verdict followed the order.
        "flipped" => pub flipped: i32 = 0,
        /// The sign test's p.
        "p" => pub p: f64 = 1.0,
        /// Pairs A's book reads better.
        "readsA" => pub reads_a: i32 = 0,
        /// Pairs B's does.
        "readsB" => pub reads_b: i32 = 0,
        /// Pairs whose reading followed the order.
        "readsFlipped" => pub reads_flipped: i32 = 0,
    }
}

/// `LabReading.ALPHA`.
pub const ALPHA: f64 = 0.05;

impl Reading {
    /// `words()`: the reading in lines.
    #[must_use]
    pub fn words(&self) -> Vec<String> {
        let mut out = vec![format!(
            "Trial {}: {} (A) against {} (B), {} pairs read{}",
            self.trial,
            self.arm_a,
            self.arm_b,
            self.pairs,
            if self.left_out > 0 {
                format!(", {} left out (a run void or stopped).", self.left_out)
            } else {
                ".".to_string()
            }
        )];
        if self.pairs < 6 {
            out.push(
                "Few pairs: only a large difference can show. A difference not shown here may still be there."
                    .to_string(),
            );
        }
        out.push(format!("The owner's pick: {}", self.kai_words()));
        if self.reads_a + self.reads_b > 0 {
            out.push(format!(
                "Reads better, the owner's word: A {}, B {}, sign test p {}.",
                self.reads_a,
                self.reads_b,
                fmt(mcnemar(self.reads_a, self.reads_b))
            ));
        }
        out.extend(self.judges.iter().filter_map(JudgeCount::words));
        out.extend(self.measures.iter().map(Measure::words));
        out
    }

    fn kai_words(&self) -> String {
        if self.kai_a + self.kai_b == 0 {
            return format!("not given yet ({} pairs to pick).", self.kai_open);
        }
        let open = if self.kai_open > 0 { format!(", {} to pick", self.kai_open) } else { String::new() };
        let said = if self.kai_p < ALPHA {
            format!(" \u{2014} {} preferred, shown.", if self.kai_b > self.kai_a { "B" } else { "A" })
        } else {
            " \u{2014} no preference shown.".to_string()
        };
        format!("A {}, B {}{open}, sign test p {}{said}", self.kai_a, self.kai_b, fmt(self.kai_p))
    }
}

impl JudgeCount {
    fn words(&self) -> Option<String> {
        let total = self.a + self.b + self.tie + self.flipped;
        if total == 0 {
            return None;
        }
        let who = if self.judge == lab_judge::OPERATOR { "Claude at the desk" } else { "the blind judge" };
        let weak = if self.weak { " (the writer's own connection: weak)" } else { "" };
        let followed = if self.flipped * 2 > total {
            " \u{2014} it mostly followed the order, so it is read as no verdict."
        } else {
            "."
        };
        Some(format!(
            "Teaches better, {who}{weak}, both orders: A {}, B {}, tie {}, flipped with the order {}, p {}{followed} Reads better: A {}, B {}, flipped {}.",
            self.a,
            self.b,
            self.tie,
            self.flipped,
            fmt(self.p),
            self.reads_a,
            self.reads_b,
            self.reads_flipped
        ))
    }
}

impl Measure {
    fn words(&self) -> String {
        let low = self.low.map_or_else(|| "no interval".to_string(), num);
        let high = self.high.map_or_else(String::new, |x| format!(" to {}", num(x)));
        format!(
            "{}: A {}, B {}; B \u{2212} A {} ({low}{high}), p {} \u{2014} {}.",
            self.name,
            num(self.a),
            num(self.b),
            num(self.mean_diff),
            fmt(self.p),
            self.call
        )
    }
}

/// By pair, each order's winning arm, or "tie".
pub type ByPair = Vec<(i32, (String, String))>;

/// `LabReading.JudgeInput`: what a judge said, by pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgeInput {
    /// Who judged.
    pub judge: String,
    /// It is the writer's own connection.
    pub weak: bool,
    /// Which teaches better.
    pub teaches: ByPair,
    /// Which reads better.
    pub reads: ByPair,
}

/// What `read` is given beside the runs: kai's choices by pair (the arm chosen) and the judges' readings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Said {
    /// Which book kai chose.
    pub picks: Vec<(i32, String)>,
    /// The API judge's teaches-better alone, as older callers give it.
    pub judged: ByPair,
    /// Which book kai said reads better.
    pub reads: Vec<(i32, String)>,
    /// Every judge's readings.
    pub judges: Vec<JudgeInput>,
}

fn size(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// `LabReading.read(trial, armA, armB, runs, picks, judged, reads, judges)`: the runs read as pairs; a pair with a void or
/// stopped run in either arm is left out and counted.
#[must_use]
pub fn read(trial: &str, arm_a: &str, arm_b: &str, runs: &[(RunRecord, GuideMeasures)], said: &Said) -> Reading {
    let mut pairs: Vec<i32> = Vec::new();
    for (r, _) in runs {
        if !pairs.contains(&r.pair) {
            pairs.push(r.pair);
        }
    }
    let all = pairs.len();
    pairs.sort_unstable();
    let of = |pair: i32, arm: &str| runs.iter().find(|(r, _)| r.pair == pair && r.arm == arm);
    let paired: Vec<(&GuideMeasures, &GuideMeasures)> = pairs
        .into_iter()
        .filter_map(|k| {
            let (a, b) = (of(k, arm_a)?, of(k, arm_b)?);
            (a.0.counts() && b.0.counts()).then_some((&a.1, &b.1))
        })
        .collect();
    let measures = METRICS
        .iter()
        .map(|(name, f)| measure(name, &paired.iter().map(|(a, b)| (f(a), f(b))).collect::<Vec<_>>()))
        .collect();
    let chose = |list: &[(i32, String)], arm: &str| size(list.iter().filter(|(_, a)| a == arm).count());
    let (picked_a, picked_b) = (chose(&said.picks, arm_a), chose(&said.picks, arm_b));
    let read = size(paired.len());
    let mut judges = said.judges.clone();
    if !said.judged.is_empty() {
        judges.push(JudgeInput {
            judge: lab_judge::API.to_string(),
            weak: false,
            teaches: said.judged.clone(),
            reads: Vec::new(),
        });
    }
    Reading {
        trial: trial.to_string(),
        arm_a: arm_a.to_string(),
        arm_b: arm_b.to_string(),
        pairs: read,
        left_out: size(all) - read,
        measures,
        kai_a: picked_a,
        kai_b: picked_b,
        kai_open: (read - picked_a - picked_b).max(0),
        kai_p: mcnemar(picked_a, picked_b),
        reads_a: chose(&said.reads, arm_a),
        reads_b: chose(&said.reads, arm_b),
        judges: judges.iter().map(|j| count(j, arm_a, arm_b)).collect(),
    }
}

/// Both orders of each pair read together, as A, B, tie and flipped: the same arm twice wins, a tie beside an arm leans to
/// the arm, two arms are flipped.
fn tally(by_pair: &ByPair, arm_a: &str, arm_b: &str) -> [i32; 4] {
    let mut out = [0; 4];
    for (_, (first, second)) in by_pair {
        let won = match (first.as_str(), second.as_str()) {
            (one, two) if one == two => one,
            ("tie", arm) | (arm, "tie") => arm,
            _ => {
                out[3] += 1;
                continue;
            }
        };
        let at = if won == arm_a {
            0
        } else if won == arm_b {
            1
        } else {
            2
        };
        out[at] += 1;
    }
    out
}

fn count(j: &JudgeInput, arm_a: &str, arm_b: &str) -> JudgeCount {
    let [a, b, tie, flipped] = tally(&j.teaches, arm_a, arm_b);
    let [reads_a, reads_b, _, reads_flipped] = tally(&j.reads, arm_a, arm_b);
    JudgeCount {
        judge: j.judge.clone(),
        weak: j.weak,
        a,
        b,
        tie,
        flipped,
        p: mcnemar(a, b),
        reads_a,
        reads_b,
        reads_flipped,
    }
}

/// A measure's number, read off a run's measures.
pub type Metric = fn(&GuideMeasures) -> f64;

/// `LabReading.METRICS`: the measures read, by name.
pub const METRICS: &[(&str, Metric)] = &[
    ("completed (1 = finished with its chapters)", |m| if m.completed { 1.0 } else { 0.0 }),
    ("round of the first chapter kept (all rounds when none)", |m| {
        f64::from(if m.first_chapter_round > 0 { m.first_chapter_round } else { m.rounds })
    }),
    ("chapters written", |m| f64::from(m.chapters_written)),
    ("writes refused", |m| f64::from(m.writes_refused)),
    ("cards played that the deck does not run", |m| f64::from(m.played_not_in_deck)),
    ("line steps supported by their card's text (share)", GuideMeasures::step_support),
    ("numbers proven (share)", GuideMeasures::proven_share),
    ("deck cards covered (share)", GuideMeasures::deck_coverage),
    ("main deck in roles (share)", GuideMeasures::roles_coverage),
    ("lines", |m| f64::from(m.lines)),
    ("field matchups covered (share)", GuideMeasures::matchup_coverage),
    ("coverage per 1,000 words", GuideMeasures::coverage_per_kiloword),
    ("textbook: whole claims per 1,000 words", GuideMeasures::claims_whole_per_k),
    ("textbook: claims with evidence", |m| f64::from(m.claims_evidenced)),
    ("textbook: Main Deck cards whose choice is explained (share)", GuideMeasures::choices_coverage),
    ("textbook: worked examples per 1,000 words", GuideMeasures::worked_per_k),
    ("textbook: terms defined before use (share)", GuideMeasures::terms_in_order),
    ("words", |m| f64::from(m.words)),
    ("tokens (every kind)", |m| long_to_double(m.tokens)),
    ("output tokens", |m| long_to_double(m.output)),
    ("rounds", |m| f64::from(m.rounds)),
    ("tool errors", |m| f64::from(m.tool_errors)),
    ("minutes", |m| long_to_double(m.ms) / 60_000.0),
    ("cents at list price", |m| m.cents.unwrap_or(f64::NAN)),
    ("style: sentence-length spread (reported)", |m| m.style_spread),
    ("style: longest run of like sentences (reported)", |m| f64::from(m.style_flat_run)),
    ("style: stock phrases per 1,000 words (reported)", |m| m.style_stock_per_k),
];

/// `Iterable<Double>.average()`.
fn average(of: impl Iterator<Item = f64>, n: f64) -> f64 {
    of.fold(0.0, |sum, x| sum + x) / n
}

/// `LabReading.measure(name, pairs)`: one measure over the pairs (A's value, B's); a pair that is not a number is left out.
#[must_use]
pub fn measure(name: &str, pairs: &[(f64, f64)]) -> Measure {
    let ok: Vec<(f64, f64)> = pairs.iter().copied().filter(|(a, b)| !a.is_nan() && !b.is_nan()).collect();
    let pairs = size(ok.len());
    let mut out = Measure {
        name: name.to_string(),
        a: 0.0,
        b: 0.0,
        mean_diff: 0.0,
        low: None,
        high: None,
        b_up: 0,
        a_up: 0,
        p: 1.0,
        n: pairs,
        call: "nothing to read".to_string(),
    };
    if pairs == 0 {
        return out;
    }
    let n = f64::from(pairs);
    let d: Vec<f64> = ok.iter().map(|(a, b)| b - a).collect();
    let mean = average(d.iter().copied(), n);
    if pairs > 1 {
        let sd = (d.iter().fold(0.0, |sum, x| sum + (x - mean) * (x - mean)) / (n - 1.0)).sqrt();
        let half = t95(pairs - 1) * sd / n.sqrt();
        (out.low, out.high) = (Some(mean - half), Some(mean + half));
    }
    out.call = match (out.low, out.high) {
        (Some(low), _) if low > 0.0 => "B higher, shown at 95 %",
        (_, Some(high)) if high < 0.0 => "A higher, shown at 95 %",
        (Some(_), Some(_)) => "no difference shown",
        _ => "one pair: no interval",
    }
    .to_string();
    out.a = average(ok.iter().map(|p| p.0), n);
    out.b = average(ok.iter().map(|p| p.1), n);
    out.mean_diff = mean;
    out.b_up = size(d.iter().filter(|x| **x > 0.0).count());
    out.a_up = size(d.iter().filter(|x| **x < 0.0).count());
    out.p = mcnemar(out.a_up, out.b_up);
    out
}

/// `LabReading.t95(df)`: Student's t at 97.5 % for `df` degrees of freedom.
#[must_use]
pub fn t95(df: i32) -> f64 {
    match usize::try_from(df).ok().filter(|n| *n > 0) {
        None => f64::INFINITY,
        Some(n) if n <= T95.len() => T95[n - 1],
        Some(n) if n <= 40 => 2.021,
        Some(n) if n <= 60 => 2.000,
        Some(n) if n <= 120 => 1.980,
        Some(_) => 1.960,
    }
}

const T95: [f64; 30] = [
    12.706, 4.303, 3.182, 2.776, 2.571, 2.447, 2.365, 2.306, 2.262, 2.228, 2.201, 2.179, 2.160, 2.145, 2.131, 2.120,
    2.110, 2.101, 2.093, 2.086, 2.080, 2.074, 2.069, 2.064, 2.060, 2.056, 2.052, 2.048, 2.045, 2.042,
];

fn thousandths(x: f64) -> String {
    kotlin::double_to_string((x * 1000.0).round_ties_even() / 1000.0)
}

fn fmt(p: f64) -> String {
    if p < 0.001 { "< 0.001".to_string() } else { thousandths(p) }
}

fn num(x: f64) -> String {
    if x.is_infinite() {
        if x > 0.0 { "\u{221e}" } else { "\u{2212}\u{221e}" }.to_string()
    } else if x.is_nan() {
        "\u{2014}".to_string()
    } else if x.abs() >= 1000.0 {
        double_to_long(x.round_ties_even()).to_string()
    } else {
        thousandths(x)
    }
}
