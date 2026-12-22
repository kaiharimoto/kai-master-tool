//! `core/present/record/TakeRate.kt`: how the emulator's walk judges the pictures a take kept: a camera that runs keeps at
//! least one a second and never goes a second between two.
//!
//! Parity lane: `take-media`.

use crate::ai::{double_to_long, long_to_double};

/// `DEAD`: pictures a second under which the camera is taken to have stopped.
pub const DEAD: f64 = 1.0;
/// `GAP_MS`: the longest a take goes between two.
pub const GAP_MS: i64 = 1_000;

/// `rate(count, ms)`: a second.
#[must_use]
pub fn rate(count: i32, ms: i64) -> f64 {
    f64::from(count) * 1000.0 / long_to_double(ms.max(1))
}

/// `longestGap(stamps)`.
#[must_use]
pub fn longest_gap(stamps: &[i64]) -> i64 {
    stamps.windows(2).map(|w| w[1] - w[0]).max().unwrap_or(0)
}

/// `Verdict`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    /// Whether the camera ran.
    pub ok: bool,
    /// Why, in words.
    pub words: String,
}

/// `judge(stamps, durationMs, baseline)`: `baseline` is the camera alone, said beside and never judged.
#[must_use]
pub fn judge(stamps: &[i64], duration_ms: i64, baseline: f64) -> Verdict {
    let kept = rate(crate::present::size(stamps.len()), duration_ms);
    let gap = longest_gap(stamps);
    let ok = stamps.len() >= 2 && kept >= DEAD && gap <= GAP_MS;
    let places = if kept < DEAD && said(kept, 1) == said(DEAD, 1) { 2 } else { 1 };
    let words = format!(
        "the take kept {} pictures in {duration_ms} ms, {} a second (at least {}), the longest wait between two {gap} ms \
         (at most {GAP_MS}); the camera alone made {} a second on this device just before (said, not judged)",
        stamps.len(),
        said(kept, places),
        said(DEAD, places),
        said(baseline, 1)
    );
    Verdict { ok, words }
}

/// `said(v, places)`: rounded half up, its decimals always written.
#[must_use]
pub fn said(v: f64, places: usize) -> String {
    let scale = 10_i64.pow(u32::try_from(places).unwrap_or(0));
    let whole = double_to_long((v * long_to_double(scale) + 0.5).floor());
    let frac = (whole % scale).to_string();
    format!("{}.{frac:0>places$}", whole / scale)
}
