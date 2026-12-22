//! `core/ai/brain/BrainMeasure.kt`: whether the brain makes Ai play better, each measure with what it rests on. Here are
//! its predictions, split by how much of the deck's brain stood checked when it spoke, its own report's scores said as
//! Ai's own estimate, and the lines they make. The exam against its control is the exam's slice, R6.4b.
//!
//! Parity lane: `ai-predict`.

use crate::ai::double_to_long;
use crate::ai::predict::predictions::{self, Prediction};

/// `BrainMeasure.Reading`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reading {
    /// `exam`.
    pub exam: String,
    /// `predictions`.
    pub predictions: Vec<String>,
    /// `report`.
    pub report: Option<String>,
    /// `series`.
    pub series: String,
}

impl Reading {
    /// `lines()`.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let mut out = vec![format!("The exam: {}", self.exam)];
        out.extend(self.predictions.iter().map(|p| format!("Predictions: {p}")));
        if !crate::kotlin::is_blank(&self.series) {
            out.push(format!("Ai vs Ai: {}", self.series));
        }
        out.extend(self.report.iter().map(|r| format!("Its own report: {r}")));
        out
    }
}

/// `BrainMeasure.predictions(all)`: the settled ones split by whether some of the deck's entries stood checked; too few
/// in a group and that group is not measured.
#[must_use]
pub fn predictions(all: &[Prediction]) -> Vec<String> {
    let settled = |checked: bool| -> Vec<Prediction> {
        let of = |p: &&Prediction| {
            p.happened.is_some() && p.brain_checked.is_some_and(|n| if checked { n > 0 } else { n == 0 })
        };
        all.iter().filter(of).cloned().collect()
    };
    if !all.iter().any(|p| p.brain_checked.is_some() && p.happened.is_some()) {
        return vec!["not measured — no prediction said with the brain recorded has been settled yet.".to_string()];
    }
    let group = |what: &str, of: &[Prediction]| {
        let n = of.len();
        if n < predictions::ENOUGH {
            return format!("{what}: {n} settled, not measured ({} needed).", predictions::ENOUGH);
        }
        let s = predictions::score(of);
        let sign = if s.skill >= 0.0 { "+" } else { "" };
        format!("{what}: Brier {} on {n} (a coin's 0.25; skill {sign}{}).", dec(s.brier, 3), dec(s.skill, 2))
    };
    vec![group("with checked entries in the brain", &settled(true)), group("with none checked", &settled(false))]
}

/// `BrainMeasure.report(r)`: its report's scores, never a measure.
#[must_use]
pub fn report(understanding: i32, playing: i32, mirror: i32) -> String {
    format!(
        "understanding {understanding}, playing {playing}, mirror {mirror} out of 100 — Ai's own estimate, not a measure."
    )
}

/// A double to `places` decimals, the same on every platform.
fn dec(x: f64, places: u32) -> String {
    let f = 10_i64.pow(places);
    let r = double_to_long((x.abs() * f64::from(10_i32.pow(places))).round_ties_even());
    let sign = if x < 0.0 && r != 0 { "-" } else { "" };
    let width = usize::try_from(places).unwrap_or(0);
    format!("{sign}{}.{:0width$}", r / f, r % f)
}
