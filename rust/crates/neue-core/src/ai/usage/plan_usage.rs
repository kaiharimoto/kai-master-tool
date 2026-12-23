//! `core/ai/usage/PlanUsage.kt`: a plan's limits as the plan itself says them. No reader is written yet, in Kotlin either:
//! one lands with a real capture. Until then every reading is [`Reading::none`], and what shows a plan's use says so.
//!
//! Parity lane: `ai-spend`.

/// `PlanUsage.FIVE_HOUR`.
pub const FIVE_HOUR: &str = "five_hour";
/// `PlanUsage.SEVEN_DAY`.
pub const SEVEN_DAY: &str = "seven_day";
/// `PlanUsage.NONE_WORDS`: what is said where a plan's own reading would stand.
pub const NONE_WORDS: &str = "No reading from the plan yet: the app's own tally, an estimate.";

/// `PlanUsage.Window`: one window of a plan's limit.
#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    /// [`FIVE_HOUR`], [`SEVEN_DAY`] or another.
    pub kind: String,
    /// Its share used, in percent.
    pub used_percent: f64,
    /// When it resets, epoch milliseconds.
    pub resets_at: Option<i64>,
}

/// `PlanUsage.Reading`: a reading and where it came from; no windows is no reading.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// Its source, said beside its numbers.
    pub source: String,
    /// The windows.
    pub windows: Vec<Window>,
    /// When it was read, epoch milliseconds.
    pub at: i64,
}

impl Reading {
    /// `PlanUsage.none(at)`, which `PlanUsage.read` answers with while there is no reader.
    #[must_use]
    pub fn none(at: i64) -> Self {
        Self { source: "none".to_string(), windows: Vec::new(), at }
    }

    /// `week`: the seven days' window.
    #[must_use]
    pub fn week(&self) -> Option<&Window> {
        self.windows.iter().find(|w| w.kind == SEVEN_DAY)
    }
}
