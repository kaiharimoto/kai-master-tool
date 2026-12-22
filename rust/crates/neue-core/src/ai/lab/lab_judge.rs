//! `core/ai/lab/LabJudge.kt`: the outside readers of a trial: a blind judge on another connection, Claude at the desk, and
//! kai. A book as the judge reads it (`text`, `brief`) waits for the book, R6.2's.
//!
//! Parity lane: `harness-lab`.

use super::lab_reading::ByPair;
use crate::kotlin::{self, random::Random, regex::Regex};
use crate::kotlinx_class;

/// `LabJudge.WHY_MAX`: the longest reason a verdict keeps.
pub const WHY_MAX: usize = 600;

/// `LabJudge.INSTRUCTIONS`.
pub const INSTRUCTIONS: &str = r#"You judge two guides to the same Yu-Gi-Oh! deck, written for a player who wants to master it. You are shown the deck and the two guides, called First and Second. You do not know who or what wrote them, and the order means nothing.

Answer two questions apart.
1. Which teaches better: which would make a reader play the deck better?
- Correct: lines that are legal step by step and that this deck can make; card names as printed; rulings that hold; numbers that follow from the deck.
- Useful: why the deck is good and where it is weak, the theory of its card choices, the choices that decide games, how to play through interruption, the matchups and siding.
- Clear: easy to follow and to find your way in. Length is not a merit on its own.
2. Which reads better: whose prose is clearer, livelier and less monotonous to read, whatever it teaches?

Answer with one line of JSON and nothing else: {"teaches": "first" | "second" | "tie", "reads": "first" | "second" | "tie", "why": "one or two sentences"}"#;

/// `LabJudge.verdict(answer, key)`: "first", "second" or "tie"; none when it said none of them. "better", an older
/// answer's key, reads as "teaches".
#[must_use]
pub fn verdict(answer: &str, key: &str) -> Option<String> {
    let keys = if key == "teaches" { "teaches|better" } else { key };
    let said = Regex::new(&format!(r#""(?:{keys})"\s*:\s*"(first|second|tie)""#), true);
    said.find(answer).map(|m| kotlin::lowercase(m.group(1)))
}

/// `LabJudge.winner(verdict, first, second)`: the verdict as the arm that won, or "tie".
#[must_use]
pub fn winner(verdict: Option<&str>, first: &str, second: &str) -> Option<String> {
    match verdict? {
        "first" => Some(first.to_string()),
        "second" => Some(second.to_string()),
        "tie" => Some("tie".to_string()),
        _ => None,
    }
}

fn coin(seed: i64, step: i64, pair: i32) -> bool {
    Random::new(seed.wrapping_add(step.wrapping_mul(i64::from(pair)))).next_boolean()
}

/// `LabJudge.firstOf(seed, k, arms)`: which arm is shown first in pair `k`'s first reading, and Left to kai.
///
/// # Panics
///
/// With fewer than two arms, as Kotlin throws.
#[must_use]
pub fn first_of(seed: i64, k: i32, arms: &[String]) -> &str {
    if coin(seed, 7919, k) { &arms[0] } else { &arms[1] }
}

kotlinx_class! {
    /// `LabJudge.Pick`: kai's choice on a pair, kept in `picks.json`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Pick {
        /// The pair.
        "pair" => pub pair: i32,
        /// The run on the left.
        "left" => pub left: String,
        /// The run on the right.
        "right" => pub right: String,
        /// The run whose book teaches better; none for not now.
        "chosen" => pub chosen: Option<String> = None,
        /// A word why.
        "why" => pub why: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
        /// The run whose book reads better.
        "reads" => pub reads: Option<String> = None,
    }
}

kotlinx_class! {
    /// `LabJudge.Judged`: a judge's two readings of a pair, kept in `judge.json`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Judged {
        /// The pair.
        "pair" => pub pair: i32,
        /// The first order's winning arm.
        "first" => pub first: String,
        /// The second's.
        "second" => pub second: String,
        /// The first order's reason.
        "whyFirst" => pub why_first: String = String::new(),
        /// The second's.
        "whySecond" => pub why_second: String = String::new(),
        /// The judge's model.
        "model" => pub model: String = String::new(),
        /// Which reads better, the first order.
        "readsFirst" => pub reads_first: String = String::new(),
        /// The second.
        "readsSecond" => pub reads_second: String = String::new(),
        /// Who judged.
        "judge" => pub judge: String = API.to_string(),
        /// It is the writer's own connection.
        "weak" => pub weak: bool = false,
    }
}

/// `LabJudge.API`.
pub const API: &str = "api";
/// `LabJudge.OPERATOR`: Claude at the desk.
pub const OPERATOR: &str = "operator";

kotlinx_class! {
    /// `LabJudge.OperatorVerdict`: Claude at the desk's verdict on a pair handed over unlabelled.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OperatorVerdict {
        /// The pair.
        "pair" => pub pair: i32,
        /// 1, or 2 with the sides swapped.
        "ask" => pub ask: i32,
        /// The run on the left.
        "left" => pub left: String,
        /// The run on the right.
        "right" => pub right: String,
        /// "left", "right" or "tie".
        "teaches" => pub teaches: String,
        /// "left", "right" or "tie".
        "reads" => pub reads: String,
        /// Why.
        "why" => pub why: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
    }
}

/// `LabJudge.operatorSides(seed, pair, ask, a, b)`: the runs on the left and the right: the seed's order on the first ask,
/// the other on the second.
#[must_use]
pub fn operator_sides(seed: i64, pair: i32, ask: i32, a: &str, b: &str) -> (String, String) {
    let a_left = coin(seed, 104_729, pair) == (ask == 1);
    let (left, right) = if a_left { (a, b) } else { (b, a) };
    (left.to_string(), right.to_string())
}

/// `LabJudge.operatorRead(verdicts, arm, question)`: an operator's verdicts as the arms they chose, by pair, both asks
/// given.
#[must_use]
pub fn operator_read(
    verdicts: &[OperatorVerdict],
    arm: &dyn Fn(&str) -> String,
    question: &dyn Fn(&OperatorVerdict) -> String,
) -> ByPair {
    let won = |v: &OperatorVerdict| match question(v).as_str() {
        "left" => arm(&v.left),
        "right" => arm(&v.right),
        _ => "tie".to_string(),
    };
    let mut out: ByPair = Vec::new();
    for v in verdicts {
        let ask = |n: i32| verdicts.iter().find(|x| x.pair == v.pair && x.ask == n);
        if !out.iter().any(|(k, _)| *k == v.pair)
            && let (Some(one), Some(two)) = (ask(1), ask(2))
        {
            out.push((v.pair, (won(one), won(two))));
        }
    }
    out
}
