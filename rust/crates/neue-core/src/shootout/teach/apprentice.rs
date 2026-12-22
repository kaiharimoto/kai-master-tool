//! `core/shootout/teach/Apprentice.kt`: Ai may ask its one question only after the person has answered, where it
//! disagreed or was unsure, and at most once every [`EVERY`] trials.

use super::agreement::agrees_with;
use crate::kotlin;
use crate::shootout::store::shootout_log::{AiVerdict, StoredTrial};

/// `EVERY`.
pub const EVERY: i32 = 4;
/// `UNSURE`: under this certainty Ai may ask even when it agreed.
pub const UNSURE: f64 = 0.6;

/// `asks(verdict, person, sinceLast)`.
#[must_use]
pub fn asks(verdict: &AiVerdict, person: &StoredTrial, since_last: Option<i32>) -> bool {
    if verdict.question.as_deref().is_none_or(kotlin::is_blank) || since_last.is_some_and(|n| n < EVERY) {
        return false;
    }
    agrees_with(person, verdict.answer.as_deref(), verdict.prefer.as_deref())
        .is_some_and(|agrees| !agrees || verdict.sure.unwrap_or(0.0) < UNSURE)
}
