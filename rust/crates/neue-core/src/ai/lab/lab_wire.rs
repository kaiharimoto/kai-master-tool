//! `core/ai/lab/LabWire.kt`: the effort a lab arm names, sent on a `DeepSeek` connection, inside a lab run only.
//!
//! Parity lane: `harness-lab`.

use crate::ai::wire::wire_dialect;

/// `LabWire.DEEPSEEK_EFFORTS`.
pub const DEEPSEEK_EFFORTS: &[&str] = &["none", "low", "high", "max"];

/// `LabWire.sendsEffort(baseUrl, effort)`: only the arm's own effort, only to `DeepSeek`, only a value it takes.
#[must_use]
pub fn sends_effort(base_url: Option<&str>, effort: Option<&str>) -> bool {
    effort.is_some_and(|e| DEEPSEEK_EFFORTS.contains(&e))
        && base_url.is_some_and(|b| wire_dialect::of(b) == wire_dialect::DEEPSEEK)
}
