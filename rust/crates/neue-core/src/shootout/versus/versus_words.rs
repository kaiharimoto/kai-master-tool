//! `core/shootout/versus/VersusWords.kt`: which card a number favours, and how sure the trials are.

use super::versus_results::VersusPartner;
use crate::ai::double_to_long;
use crate::kotlin::double_to_string;
use crate::shootout::model::ratings::Estimate;

/// `Call`: how sure a comparison is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersusCall {
    /// The 95 % range is clear of zero.
    Better,
    /// The 80 % range is.
    Leans,
    /// Neither is.
    TooClose,
    /// The range is narrow round zero.
    Even,
}

impl VersusCall {
    /// `name`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Better => "BETTER",
            Self::Leans => "LEANS",
            Self::TooClose => "TOO_CLOSE",
            Self::Even => "EVEN",
        }
    }
}

/// `EVEN_POINTS`: within this either way, a settled comparison is no real difference.
pub const EVEN_POINTS: f64 = 2.0;

/// `call(e)`.
#[must_use]
pub fn call(e: &Estimate) -> VersusCall {
    let (low, high) = e.range80();
    if e.excludes_zero() {
        VersusCall::Better
    } else if low > 0.0 || high < 0.0 {
        VersusCall::Leans
    } else if e.half_width95() <= EVEN_POINTS {
        VersusCall::Even
    } else {
        VersusCall::TooClose
    }
}

/// `verdict(e, card, substitute)`.
#[must_use]
pub fn verdict(e: &Estimate, card: &str, substitute: &str) -> String {
    let ahead = if e.value >= 0.0 { substitute } else { card };
    let by = points(e.value.abs());
    match call(e) {
        VersusCall::Better => format!("{ahead} is better by {by}"),
        VersusCall::Leans => format!("{ahead} leans ahead by {by}"),
        VersusCall::Even => "No real difference".to_string(),
        VersusCall::TooClose if e.value.abs() < 0.5 => "Too close to call".to_string(),
        VersusCall::TooClose => format!("Too close to call: {ahead} ahead by {by}"),
    }
}

/// `range(e)`.
#[must_use]
pub fn range(e: &Estimate) -> String {
    format!("± {}, 95 %", points(e.half_width95()))
}

/// `points(x)`: "1 point", "6 points", "0.4 points".
#[must_use]
pub fn points(x: f64) -> String {
    let r = if x < 1.0 { (x * 10.0).round_ties_even() / 10.0 } else { x.round_ties_even() };
    let s =
        if r.to_bits() == r.round_ties_even().to_bits() { double_to_long(r).to_string() } else { double_to_string(r) };
    if s == "1" { "1 point".to_string() } else { format!("{s} points") }
}

/// `percent(e)`.
#[must_use]
pub fn percent(e: &Estimate) -> String {
    format!("{} %", double_to_long(e.value.round_ties_even()))
}

/// `partner(p, card, substitute, partner)`: none when the partner does not tell the two apart yet.
#[must_use]
pub fn partner(p: &VersusPartner, card: &str, substitute: &str, partner: &str) -> Option<String> {
    let who = if p.synergy.value >= 0.0 { substitute } else { card };
    p.shown().then(|| format!("{who} gains {} more beside {partner}", points(p.synergy.value.abs())))
}

/// `known(e)`: for the progress line.
#[must_use]
pub fn known(e: &Estimate) -> String {
    format!("known within ± {}", points(e.half_width95()))
}
