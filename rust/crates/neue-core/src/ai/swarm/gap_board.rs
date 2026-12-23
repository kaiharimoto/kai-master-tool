//! `core/ai/swarm/GapBoard.kt`: the parts with their ratings, gaps and the queue they imply, computed from the stores alone:
//! what the planner and the progress chapter read. Nothing of the exam is in it.
//!
//! Parity lane: `swarm-rate`.

use super::rate::allocation::Choice;
use super::rate::competency::Rating;
use super::rate::parts::Part;
use crate::ai::double_to_int;
use crate::kotlin;

/// `GapBoard.Row`.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The part.
    pub part: Part,
    /// Its rating.
    pub rating: Option<Rating>,
    /// One less the low end of it.
    pub gap: f64,
    /// The gap by the part's weight.
    pub weighted: f64,
}

/// `GapBoard`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GapBoard {
    /// The parts.
    pub parts: Vec<Row>,
    /// The queue the allocation implies.
    pub queue: Vec<Choice>,
    /// Field cards with no written effect, which block checks.
    pub blocked_cards: Vec<String>,
    /// The journal entries built on something the person undid.
    pub rebase: Vec<i32>,
    /// Chapters behind their sources.
    pub behind: Vec<String>,
}

fn hundredths(x: f64) -> String {
    kotlin::double_to_string(f64::from(double_to_int(x * 100.0)) / 100.0)
}

/// `GapBoard.compute(parts, ratings, …)`: its rows; the rest is as given.
#[must_use]
pub fn rows(parts: &[Part], ratings: &[(String, Rating)]) -> Vec<Row> {
    let row = |p: &Part| {
        let rating = ratings.iter().find(|(id, _)| *id == p.id).map(|(_, r)| r.clone());
        let gap = 1.0 - rating.as_ref().map_or(0.0, |r| r.low);
        Row { part: p.clone(), rating, gap, weighted: gap * p.weight }
    };
    parts.iter().map(row).collect()
}

impl GapBoard {
    /// `weakest(k)`: the largest weighted gaps, the first of the like first.
    #[must_use]
    pub fn weakest(&self, k: usize) -> Vec<&Row> {
        let mut out: Vec<&Row> = self.parts.iter().collect();
        out.sort_by(|a, b| b.weighted.total_cmp(&a.weighted));
        out.truncate(k);
        out
    }

    /// `words()`: the board for the planner's brief.
    #[must_use]
    pub fn words(&self) -> String {
        let mut out = String::from("Parts, weakest first (gap = 1 − the low end of its rating):\n");
        for r in self.weakest(self.parts.len()) {
            let rated = r.rating.as_ref().map_or_else(
                || "not rated".to_string(),
                |rt| {
                    format!(
                        "{} {}–{}, {} readings",
                        rt.kind,
                        hundredths(rt.low),
                        hundredths(rt.high),
                        rt.readings.len()
                    )
                },
            );
            out.push_str(&format!(
                "- {} ({}), weight {}: {rated}, gap {}\n",
                r.part.id,
                r.part.words,
                hundredths(r.part.weight),
                hundredths(r.gap)
            ));
        }
        if !self.blocked_cards.is_empty() {
            let named: Vec<&str> = self.blocked_cards.iter().take(20).map(String::as_str).collect();
            out.push_str(&format!("\nChecks blocked for want of written effects: {}\n", named.join(", ")));
        }
        if !self.rebase.is_empty() {
            let entries: Vec<String> = self.rebase.iter().map(ToString::to_string).collect();
            out.push_str(&format!("\nBuilt on something the person undid (journal entries): {}\n", entries.join(", ")));
        }
        if !self.behind.is_empty() {
            out.push_str(&format!("\nChapters behind their sources: {}\n", self.behind.join(", ")));
        }
        if !self.queue.is_empty() {
            let queue: Vec<String> =
                self.queue.iter().map(|c| format!("- {} on {}: {}", c.unit_kind, c.part, c.why)).collect();
            out.push_str(&format!("\nThe queue the allocation implies:\n{}\n", queue.join("\n")));
        }
        out
    }
}
