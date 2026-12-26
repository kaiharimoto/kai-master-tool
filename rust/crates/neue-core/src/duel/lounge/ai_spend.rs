//! `core/duel/lounge/LoungePrefs.kt`'s `AiSpend`: what Ai has spent at the Lounge's tables today, kept beside the Lounge.
//! The settings themselves are `stored::generated::LoungePrefs`.
//!
//! Parity lane: `lounge-gate`.

use crate::kotlinx_class;
use crate::prep::prep_plan;

kotlinx_class! {
    /// `AiSpend`.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct AiSpend {
        /// `day`: the day it counts, on kai's computer.
        "day" => pub day: String = String::new(),
        /// `tokens`.
        "tokens" => pub tokens: i64 = 0,
    }
}

impl AiSpend {
    /// `on(today)`: a new day starts at nothing.
    #[must_use]
    pub fn on(&self, today: &str) -> Self {
        if prep_plan::counts(&self.day, today) { self.clone() } else { Self { day: today.to_string(), tokens: 0 } }
    }

    /// `add(today, n)`.
    #[must_use]
    pub fn add(&self, today: &str, n: i64) -> Self {
        let on = self.on(today);
        Self { tokens: on.tokens.wrapping_add(n.max(0)), ..on }
    }

    /// `spent(today, cap)`.
    #[must_use]
    pub fn spent(&self, today: &str, cap: i64) -> bool {
        self.on(today).tokens >= cap
    }
}
