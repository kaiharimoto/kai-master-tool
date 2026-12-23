//! `core/ai/swarm/rate/TeachBack.kt`: whether a player can play a part from the guide, read by a proxy: a fresh session given
//! the part's chapters and nothing else, asked positions the engine made, and graded by the engine.
//!
//! Parity lane: `swarm-rate`.

use std::sync::LazyLock;

use super::competency::{self, Reading};
use crate::ai::tool_spec::{self, ToolGroup, ToolSpec, schema};
use crate::ai::{count, int, units};
use crate::json::Object;
use crate::kotlin;
use crate::world::world_stats::wilson;

/// `TeachBack.TOOL`.
pub const TOOL: &str = "teach_back_answer";
/// `TeachBack.SOURCES`: the engine's own kinds of position.
pub const SOURCES: &[&str] = &["mapper", "goldfish", "review", "ruling-check"];

/// `TeachBack.Position`: one practice position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    /// Its id.
    pub id: String,
    /// What made it.
    pub source: String,
    /// From which seed.
    pub seed: i64,
    /// What the sitter is shown.
    pub prompt: String,
    /// What it picks from.
    pub choices: Vec<String>,
    /// Which the engine graded right, counted from one.
    pub right: Vec<usize>,
}

/// `TeachBack.SPEC`.
pub static SPEC: LazyLock<ToolSpec> = LazyLock::new(|| {
    let input = schema(|s| {
        s.string("position", "The position's id", true);
        s.integer("choice", "The number of your choice", true, Some(1), None);
    });
    ToolSpec {
        phase: 3,
        ..ToolSpec::new(
            TOOL,
            "Your answer to one practice position: the number of the choice you would make, from the guide you were given.",
            input,
            ToolGroup::Meta,
        )
    }
});

/// `TeachBack.SYSTEM`.
pub const SYSTEM: &str = "You are a player who has only the guide below to learn this part of a Yu-Gi-Oh! deck from. You know nothing else of the
deck. For each position, choose what the guide teaches you to do, with one call of teach_back_answer. Do not explain.";

/// `TeachBack.refusal(positions, heldOut)`: why they may not be sat.
#[must_use]
pub fn refusal(positions: &[Position], held_out: &dyn Fn(&str) -> bool) -> Option<&'static str> {
    if positions.is_empty() {
        Some("no positions")
    } else if positions.iter().any(|p| !SOURCES.contains(&p.source.as_str())) {
        Some("a position not made by the engine")
    } else if positions.iter().any(|p| held_out(&p.prompt) || p.choices.iter().any(|c| held_out(c))) {
        Some("a position that names held-out material")
    } else {
        let graded = |p: &Position| !p.right.is_empty() && p.right.iter().all(|r| (1..=p.choices.len()).contains(r));
        (!positions.iter().all(graded)).then_some("a position the engine did not grade")
    }
}

/// `TeachBack.brief(chapters, positions)`: the sitter's whole brief: the chapters' words and the positions.
#[must_use]
pub fn brief(chapters: &[String], positions: &[Position]) -> String {
    let mut out = String::from("# The guide\n\n");
    for c in chapters {
        out.push_str(kotlin::trim(c));
        out.push_str("\n\n");
    }
    out.push_str("# The positions\n\n");
    for p in positions {
        out.push_str(&format!("## {}\n{}\n", p.id, kotlin::trim(&p.prompt)));
        for (i, c) in p.choices.iter().enumerate() {
            out.push_str(&format!("{}. {c}\n", i + 1));
        }
        out.push('\n');
    }
    out
}

/// `TeachBack.seed(part, sitting, used)`: new each time, never one an earlier sitting of the part used.
#[must_use]
pub fn seed(part: &str, sitting: i64, used: &[i64]) -> i64 {
    const PRIME: i64 = 0x100_0000_01b3;
    let start = -0x340d_631b_7bdd_dcdb_i64;
    let mut h = units(&format!("{part}|{sitting}")).iter().fold(start, |h, c| (h ^ i64::from(*c)).wrapping_mul(PRIME));
    while used.contains(&h) {
        h = h.wrapping_mul(PRIME).wrapping_add(1);
    }
    h
}

/// `TeachBack.grade(positions, calls)`: how many right, of how many asked: an answer not given is wrong, and the first given
/// is the one read.
#[must_use]
pub fn grade(positions: &[Position], calls: &[Object]) -> (usize, usize) {
    let mut answers: Vec<(&str, i32)> = Vec::new();
    for c in calls {
        let Some(id) = tool_spec::string(c, "position").map(kotlin::trim) else { continue };
        let Some(choice) = tool_spec::int(c, "choice") else { continue };
        if !answers.iter().any(|(given, _)| *given == id) {
            answers.push((id, choice));
        }
    }
    let right = |p: &&Position| {
        let answer = answers.iter().find(|(id, _)| *id == p.id).and_then(|(_, k)| usize::try_from(*k).ok());
        answer.is_some_and(|k| p.right.contains(&k))
    };
    (positions.iter().filter(right).count(), positions.len())
}

/// `TeachBack.reading(part, right, asked, sitting, at)`: the sitting as a reading, its range Wilson's at 80 %.
#[must_use]
pub fn reading(part: &str, right: usize, asked: usize, sitting: &str, at: i64) -> Reading {
    let (low, high) = wilson(int(right), int(asked), 1.2816);
    Reading {
        what: competency::TEACH_BACK.to_string(),
        value: if asked == 0 { 0.0 } else { count(right) / count(asked) },
        low,
        high,
        n: i32::try_from(asked).unwrap_or(i32::MAX),
        source: format!("teach-back {sitting} on {part}"),
        at,
    }
}

/// `TeachBack.PASS`: the bar a sitting's low end clears.
pub const PASS: f64 = 0.7;

/// `TeachBack.passed(r, bar)`.
#[must_use]
pub fn passed(r: &Reading, bar: f64) -> bool {
    r.n > 0 && r.low >= bar
}
