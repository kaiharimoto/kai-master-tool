//! `core/ai/lab/LabBudget.kt`: what a lab run may spend, held in code. The numbers are kai's ([`LabPrefs`]), and nothing
//! runs before kai's yes.
//!
//! Parity lane: `harness-lab`.

use crate::ai::chat::Usage;
use crate::ai::memory::memory_budget::grouped_long as grouped;
use crate::ai::{double_to_long, long_to_double};
use crate::kotlinx_class;
use crate::prep::prep_plan;
use crate::stored::generated::LabPrefs;

/// `LabBudget.MAX_ROUNDS`: the most rounds any arm may take, whatever its variant says.
pub const MAX_ROUNDS: i32 = 240;

/// `LabBudget.NOT_ALLOWED`.
pub const NOT_ALLOWED: &str = "Trials are not allowed on this computer yet: Settings \u{203a} Assistant \u{203a} Runs & usage \u{203a} Allow trials. Nothing runs before that.";

/// `LabBudget.tokens(u)`: every token a usage counts.
#[must_use]
pub fn tokens(u: &Usage) -> i64 {
    u.input.wrapping_add(u.output).wrapping_add(u.cache_read).wrapping_add(u.cache_write)
}

kotlinx_class! {
    /// `LabBudget.Day`: a day's spend so far (`lab/spend.json`), and everything the lab has spent, never reset.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Day {
        /// The day, this device's own.
        "date" => pub date: String = String::new(),
        /// The day's tokens.
        "tokens" => pub tokens: i64 = 0,
        /// The day's cents at list price.
        "cents" => pub cents: f64 = 0.0,
        /// Every token the lab has spent.
        "allTokens" => pub all_tokens: i64 = 0,
        /// Every cent the lab has spent.
        "allCents" => pub all_cents: f64 = 0.0,
    }
}

/// `LabBudget.startRefusal(prefs, day)`: why a run may not start now, or none. A run is judged whole before it starts.
#[must_use]
pub fn start_refusal(prefs: &LabPrefs, day: &Day) -> Option<String> {
    let run = f64::from(prefs.run_cents);
    if !prefs.allowed {
        Some(NOT_ALLOWED.to_string())
    } else if day.tokens.wrapping_add(prefs.run_tokens) > prefs.day_tokens {
        Some(format!(
            "The lab's day: {} of {} tokens spent, and a run may take {}. It waits for tomorrow, or a larger budget in Settings \u{203a} Assistant \u{203a} Runs & usage \u{203a} Its budget.",
            grouped(day.tokens),
            grouped(prefs.day_tokens),
            grouped(prefs.run_tokens)
        ))
    } else if day.cents + run > f64::from(prefs.day_cents) {
        Some(format!(
            "The lab's day: {} of {} spent at list price, and a run may take {}. It waits for tomorrow, or a larger budget in Settings \u{203a} Assistant \u{203a} Runs & usage \u{203a} Its budget.",
            dollars(day.cents),
            dollars(f64::from(prefs.day_cents)),
            dollars(run)
        ))
    } else if day.all_cents + run > f64::from(prefs.total_cents) {
        Some(format!(
            "The lab's total: {} of {} spent at list price, and a run may take {}. Nothing more runs unless the owner raises it in Settings \u{203a} Assistant \u{203a} Runs & usage \u{203a} Its budget.",
            dollars(day.all_cents),
            dollars(f64::from(prefs.total_cents)),
            dollars(run)
        ))
    } else {
        None
    }
}

/// `LabBudget.stopRefusal(prefs, spent, cents)`: why a run must stop now, or none; `cents` none when it has no price.
#[must_use]
pub fn stop_refusal(prefs: &LabPrefs, spent: &Usage, cents: Option<f64>) -> Option<String> {
    let used = tokens(spent);
    if used >= prefs.run_tokens {
        return Some(format!("The run's budget: {} of {} tokens.", grouped(used), grouped(prefs.run_tokens)));
    }
    let run = f64::from(prefs.run_cents);
    cents.filter(|c| *c >= run).map(|c| format!("The run's budget: {} of {} at list price.", dollars(c), dollars(run)))
}

/// `LabBudget.add(day, today, spent, cents)`: `day` with `spent` added, rolled over when the date changed.
#[must_use]
pub fn add(day: &Day, today: &str, spent: &Usage, cents: Option<f64>) -> Day {
    let base = on(day, today);
    let (used, cents) = (tokens(spent), cents.unwrap_or(0.0));
    Day {
        date: base.date,
        tokens: base.tokens.wrapping_add(used),
        cents: base.cents + cents,
        all_tokens: base.all_tokens.wrapping_add(used),
        all_cents: base.all_cents + cents,
    }
}

/// `LabBudget.on(day, today)`: what a day's record reads as today: a new day once the date has passed, the lab's whole
/// spend always.
#[must_use]
pub fn on(day: &Day, today: &str) -> Day {
    if prep_plan::counts(&day.date, today) {
        day.clone()
    } else {
        Day { date: today.to_string(), all_tokens: day.all_tokens, all_cents: day.all_cents, ..Day::default() }
    }
}

/// Thousands parted by commas, a minus sign counted as a digit, as Kotlin's `chunked(3)` counts it.
fn dollars(cents: f64) -> String {
    let d = cents.round_ties_even() / 100.0;
    let whole = double_to_long(d);
    let c = double_to_long(((d - long_to_double(whole)) * 100.0).round_ties_even());
    format!("${whole}.{:0>2}", c.to_string())
}
