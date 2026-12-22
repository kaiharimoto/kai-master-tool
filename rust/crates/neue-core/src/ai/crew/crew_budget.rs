//! `core/ai/crew/CrewBudget.kt`: a crew's budget, measured from its log and the clock. It fails closed: a budget that
//! cannot be read is spent.
//!
//! Parity lanes: `crew-profile`, `crew-engine`.

use super::crew_log::{self, CrewEntry};
use super::run_profile::{self, RunBudget};
use crate::ai::{double_to_int, long_to_double};

/// `CrewBudget.ASK_AT`: the share at which the person is asked, once, whether to go on.
pub const ASK_AT: f64 = 0.8;
/// `CrewBudget.GRACE_ROUNDS`: after a stop, a task's model calls before it is cut.
pub const GRACE_ROUNDS: i32 = 2;
/// `CrewBudget.GRACE_MS`: after a stop, how long a task may take to write its report.
pub const GRACE_MS: i64 = 3 * 60_000;
/// `CrewBudget.TICK_MS`: how often the engine reads the budget while nothing else happens.
pub const TICK_MS: i64 = 15_000;

/// `CrewBudget`.
#[derive(Debug, Clone, PartialEq)]
pub struct CrewBudget {
    /// What the crew may spend.
    pub budget: RunBudget,
    /// When it began, for a clock budget.
    pub started: i64,
    /// The plan's week used when it began, in percent, for a plan budget.
    pub plan_at_start: Option<f64>,
}

/// `Measure`: the share used, or none when it cannot be read, with why.
#[derive(Debug, Clone, PartialEq)]
pub struct Measure {
    /// 0 is nothing, 1 the whole budget.
    pub used: Option<f64>,
    /// Why it cannot be read.
    pub why: String,
}

impl Measure {
    fn read(used: f64) -> Self {
        Self { used: Some(used), why: String::new() }
    }

    fn unreadable(why: &str) -> Self {
        Self { used: None, why: why.to_string() }
    }
}

impl CrewBudget {
    /// `CrewBudget(budget, started)`.
    #[must_use]
    pub fn new(budget: RunBudget, started: i64) -> Self {
        Self { budget, started, plan_at_start: None }
    }

    /// `measure(entries, now, planNow)`: the share used now, the log's model calls summed.
    #[must_use]
    pub fn measure(&self, entries: &[CrewEntry], now: i64, plan_now: Option<f64>) -> Measure {
        let spends = || entries.iter().filter(|e| e.kind == crew_log::SPENT);
        let unpriced = spends().any(|e| {
            let tokens = e.input.wrapping_add(e.output).wrapping_add(e.cache_read).wrapping_add(e.cache_write);
            e.cost_usd.is_none() && tokens > 0
        });
        let dollars = spends().fold(0.0, |sum, e| sum + e.cost_usd.unwrap_or(0.0));
        self.measure_of(dollars, unpriced, now, plan_now)
    }

    /// `measure(dollars, unpriced, now, planNow)`.
    #[must_use]
    pub fn measure_of(&self, dollars: f64, unpriced: bool, now: i64, plan_now: Option<f64>) -> Measure {
        let b = self.budget.sanitised();
        match b.kind.as_str() {
            run_profile::CLOCK => {
                let ran = now.wrapping_sub(self.started).max(0);
                Measure::read(long_to_double(ran) / (f64::from(b.minutes) * 60_000.0))
            }
            run_profile::DOLLARS if unpriced => {
                Measure::unreadable("a call's price could not be worked out, so the dollars spent cannot be counted")
            }
            run_profile::DOLLARS => Measure::read(dollars / b.dollars),
            run_profile::PLAN => match (self.plan_at_start, plan_now) {
                // The week began again under the run: what it used is at least what the new week shows.
                (Some(from), Some(now)) if now < from => Measure::read(now / f64::from(b.plan_percent)),
                (Some(from), Some(now)) => Measure::read((now - from) / f64::from(b.plan_percent)),
                _ => Measure::unreadable("the plan's use could not be read"),
            },
            _ => Measure::read(0.0),
        }
    }

    /// `spentWords(m)`: the words of a stop.
    #[must_use]
    pub fn spent_words(&self, m: &Measure) -> String {
        let of = self.budget.words();
        if m.used.is_none() {
            format!("Its budget of {of} can no longer be measured: {}.", m.why)
        } else {
            format!("Its budget of {of} is spent.")
        }
    }

    /// `askWords(m)`: the one question at [`ASK_AT`].
    #[must_use]
    pub fn ask_words(&self, m: &Measure) -> String {
        let used = double_to_int(m.used.unwrap_or(1.0) * 100.0);
        format!("The swarm has used {used} % of its budget of {}. Go on to the end of it?", self.budget.words())
    }
}
