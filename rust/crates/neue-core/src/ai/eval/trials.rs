//! `core/ai/eval/AdvisorTrial.kt` and `CrewTrial.kt`: two ways of answering the same Test scores items, read as pairs: an
//! advised model against a stronger one alone, and a crew against one loop at the same budget.
//!
//! Parity lane: `ai-trials`.

use super::{ItemOutcome, eval_sets};
use crate::ai::chat::Usage;
use crate::ai::providers::prices;
use crate::ai::take;
use crate::ai::tool_spec::{SchemaBuilder, ToolGroup, ToolSpec};
use crate::duel::mapper::compare::paired;
use crate::kotlin;
use crate::world::world_stats;

/// `AdvisorTrial.ENV`: what lets the live run spend.
pub const ENV: &str = "NEUE_LIVE_ADVISOR";
/// `AdvisorTrial.EXECUTOR`: the family that works.
pub const EXECUTOR: &str = "sonnet";
/// `AdvisorTrial.ADVISOR`: the family it asks.
pub const ADVISOR: &str = "opus";
/// `AdvisorTrial.ALONE`: the family it is measured against.
pub const ALONE: &str = "opus";
/// `ALPHA`: below this a split is read as a difference; at it or above, none was shown.
pub const ALPHA: f64 = 0.05;
/// `SETS`: answers graded by code, words only.
pub const SETS: [&str; 3] = [eval_sets::HAND_ODDS, eval_sets::RULINGS, eval_sets::CARD_TRUTH];
/// `CrewTrial.BUDGET`: each item's whole spend in tokens, the lead's and its scouts' together.
pub const BUDGET: i64 = 120_000;
/// `CrewTrial.SCOUTS`: at most this many at once.
pub const SCOUTS: i32 = 3;

/// `Arm`: one way's run. An advised arm counts its `asked`; a crew's counts the scouts it sent and the items past the budget.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Arm {
    /// Each item's outcome.
    pub items: Vec<ItemOutcome>,
    /// What it spent, none when a model in it has no price.
    pub dollars: Option<f64>,
    /// Its consults, or the scouts it sent.
    pub asked: i32,
    /// Items past the budget.
    pub over_budget: i32,
}

/// `Call`: what the split says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// The advised model, or the crew.
    FirstBetter,
    /// The model alone, or the one loop.
    SecondBetter,
    /// Not told apart.
    NoDifference,
}

/// `Reading`: two arms read as pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// Items both arms graded.
    pub n: i32,
    /// How many each arm passed.
    pub pass: (i32, i32),
    /// Each arm's 95% range.
    pub range: ((f64, f64), (f64, f64)),
    /// Items only one arm passed.
    pub only: (i32, i32),
    /// The exact test on that split.
    pub p: f64,
    /// Dollars a passed item.
    pub per_pass: (Option<f64>, Option<f64>),
    /// The first arm's consults or scouts.
    pub asked: i32,
    /// Each arm's items past the budget.
    pub over: (i32, i32),
    /// Items one arm graded and the other did not.
    pub unpaired: i32,
}

/// `AdvisorTrial.read(advised, alone)` and `CrewTrial.read(crew, loop)`, by item id.
#[must_use]
pub fn read(first: &Arm, second: &Arm) -> Reading {
    // An id graded twice in one arm is read as it was last.
    let by_id = |arm: &Arm| {
        let mut out: Vec<(String, bool)> = Vec::new();
        for i in &arm.items {
            match out.iter_mut().find(|(id, _)| *id == i.id) {
                Some((_, pass)) => *pass = i.first_pass,
                None => out.push((i.id.clone(), i.first_pass)),
            }
        }
        out
    };
    let (a, b) = (by_id(first), by_id(second));
    let both: Vec<(bool, bool)> =
        a.iter().filter_map(|(id, x)| b.iter().find(|(other, _)| other == id).map(|(_, y)| (*x, *y))).collect();
    let whole = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    let count = |keep: fn(&(bool, bool)) -> bool| whole(both.iter().filter(|p| keep(p)).count());
    let n = whole(both.len());
    let pass = (count(|p| p.0), count(|p| p.1));
    let only = (count(|p| p.0 && !p.1), count(|p| !p.0 && p.1));
    // The whole arm's dollars over the items it passed in the whole run, so a stopped arm is not flattered.
    let per_pass = |arm: &Arm| {
        let passed = whole(arm.items.iter().filter(|i| i.first_pass).count());
        arm.dollars.filter(|_| passed > 0).map(|d| d / f64::from(passed))
    };
    Reading {
        n,
        pass,
        range: (world_stats::wilson(pass.0, n, world_stats::Z95), world_stats::wilson(pass.1, n, world_stats::Z95)),
        only,
        p: paired::mcnemar(only.0, only.1),
        per_pass: (per_pass(first), per_pass(second)),
        asked: first.asked,
        over: (first.over_budget, second.over_budget),
        unpaired: whole(a.len() + b.len()) - 2 * n,
    }
}

fn pct((low, high): (f64, f64)) -> String {
    let whole = |x: f64| crate::ai::double_to_int(x * 100.0);
    format!("({}\u{2013}{} %)", whole(low), crate::ai::double_to_int((high * 100.0).ceil()))
}

fn fmt(p: f64) -> String {
    if p < 0.001 { "< 0.001".to_string() } else { kotlin::double_to_string((p * 1000.0).round_ties_even() / 1000.0) }
}

fn price(per_pass: Option<f64>) -> String {
    per_pass.map_or_else(|| "price unknown".to_string(), prices::dollars)
}

const NO_DIFFERENCE: &str = "No difference was shown at 95 % on these items: not the same, just not told apart.";

impl Reading {
    /// `call`.
    #[must_use]
    pub fn call(&self) -> Call {
        if self.p >= ALPHA {
            Call::NoDifference
        } else if self.only.0 > self.only.1 {
            Call::FirstBetter
        } else {
            Call::SecondBetter
        }
    }

    fn left_out(&self) -> Option<String> {
        (self.unpaired > 0).then(|| format!("{} items were graded in one arm only and are left out.", self.unpaired))
    }

    /// `AdvisorTrial.Reading.words(advised, alone)`.
    #[must_use]
    pub fn advised_words(&self, advised: &str, alone: &str) -> Vec<String> {
        let (n, (a, b), (only_a, only_b)) = (self.n, self.pass, self.only);
        let mut out = vec![
            format!(
                "{advised} passed {a} of {n} {}; {alone} passed {b} of {n} {}.",
                pct(self.range.0),
                pct(self.range.1)
            ),
            format!(
                "They split on {} items ({only_a} only {advised}, {only_b} only {alone}): exact McNemar p {}.",
                only_a + only_b,
                fmt(self.p)
            ),
            match self.call() {
                Call::FirstBetter => format!("{advised} did better, shown at 95 %."),
                Call::SecondBetter => format!("{alone} did better, shown at 95 %."),
                Call::NoDifference => NO_DIFFERENCE.to_string(),
            },
            format!(
                "Per passed item: {advised} {}, {alone} {}, at list prices.",
                price(self.per_pass.0),
                price(self.per_pass.1)
            ),
            format!("{advised} asked its advisor {} times over {n} items.", self.asked),
        ];
        out.extend(self.left_out());
        out
    }

    /// `CrewTrial.Reading.words()`.
    #[must_use]
    pub fn crew_words(&self) -> Vec<String> {
        let (n, (a, b), (only_a, only_b)) = (self.n, self.pass, self.only);
        let mut out = vec![
            format!(
                "A swarm passed {a} of {n} {}; one loop passed {b} of {n} {}, each held to {}k tokens an item.",
                pct(self.range.0),
                pct(self.range.1),
                BUDGET / 1000
            ),
            format!(
                "They split on {} items ({only_a} only the swarm, {only_b} only the loop): exact McNemar p {}.",
                only_a + only_b,
                fmt(self.p)
            ),
            match self.call() {
                Call::FirstBetter => "The swarm did better, shown at 95 %.".to_string(),
                Call::SecondBetter => "One loop did better, shown at 95 %.".to_string(),
                Call::NoDifference => NO_DIFFERENCE.to_string(),
            },
            format!(
                "Per passed item: the swarm {}, one loop {}, at list prices.",
                price(self.per_pass.0),
                price(self.per_pass.1)
            ),
            format!(
                "The swarm sent {} scouts over {n} items; past the budget: the swarm {}, one loop {} (each graded as not \
                 passed).",
                self.asked, self.over.0, self.over.1
            ),
        ];
        out.extend(self.left_out());
        out
    }
}

/// `CrewTrial.SPEC`: the lead's one extra tool, offered in this trial alone.
#[must_use]
pub fn scouts_tool() -> ToolSpec {
    let mut s = SchemaBuilder::default();
    s.strings("questions", &format!("One question a scout, in full: at most {SCOUTS}"), true, None);
    let what = format!(
        "Sends up to {SCOUTS} scouts out at once, each with one question and the look-up tools; their reports come back \
         together. Each sees only its question. Use it when parts of the question can be looked up apart."
    );
    ToolSpec { phase: 2, ..ToolSpec::new("scouts", &what, s.build(), ToolGroup::Meta) }
}

/// `CrewTrial.tokens(u)`: everything read and written.
#[must_use]
pub fn tokens(u: &Usage) -> i64 {
    u.read().wrapping_add(u.output)
}

/// `CrewTrial.held(o, spent)`: past the budget, not passed, whatever was said.
#[must_use]
pub fn held(o: &ItemOutcome, spent: i64) -> ItemOutcome {
    if spent <= BUDGET {
        return o.clone();
    }
    let read = format!("past the budget ({}k tokens): {}", spent / 1000, take(&o.read, 160));
    ItemOutcome { passes: 0, first_pass: false, read, ..o.clone() }
}
