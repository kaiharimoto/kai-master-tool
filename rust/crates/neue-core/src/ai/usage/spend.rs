//! `core/ai/usage/Spend.kt`: what Ai's runs used, read from this device's traces: an API connection's in dollars at list
//! prices, and a plan's as the app's own tally of rounds and tokens. The two mean different things and are kept apart.
//!
//! Parity lane: `ai-spend`.

use crate::ai::chat::Usage;
use crate::ai::providers::prices::{self, AS_OF};
use crate::ai::providers::providers::{self, Wire};
use crate::ai::trace::run_trace::{RunTrace, VIDEO};
use crate::stored::generated::AiConnection;

/// `Spend.HOUR`, in milliseconds.
pub const HOUR: i64 = 60 * 60_000;
/// `Spend.DAY`.
pub const DAY: i64 = 24 * HOUR;
/// `Spend.WEEK`.
pub const WEEK: i64 = 7 * DAY;

/// `Spend.Window`: one stretch of time's use on one kind of connection.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Window {
    /// Runs begun in it.
    pub runs: i32,
    /// Their rounds.
    pub rounds: i32,
    /// Their tokens.
    pub usage: Usage,
    /// Dollars at list prices, for the runs that could be priced.
    pub dollars: f64,
    /// Runs with tokens and no price.
    pub unpriced: i32,
}

impl Window {
    /// `Window.plus(t)`.
    fn plus(self, t: &RunTrace) -> Self {
        let counted = t.usage.read().wrapping_add(t.usage.output) > 0;
        Self {
            runs: self.runs + 1,
            rounds: self.rounds + i32::try_from(t.rounds.len()).unwrap_or(i32::MAX),
            usage: self.usage.plus(&t.usage),
            dollars: self.dollars + t.cost_usd.unwrap_or(0.0),
            unpriced: self.unpriced + i32::from(t.cost_usd.is_none() && counted),
        }
    }
}

/// `Spend.Api`: an API connection's use, the last day and the last week.
#[derive(Debug, Clone, PartialEq)]
pub struct Api {
    /// The provider.
    pub provider: String,
    /// The model, when one was asked for.
    pub model: Option<String>,
    /// The last day.
    pub day: Window,
    /// The last week.
    pub week: Window,
}

/// `Spend.Plan`: a plan's use as the app counted it, the last five hours and the last week.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// The provider.
    pub provider: String,
    /// The last five hours.
    pub five_hours: Window,
    /// The last week.
    pub week: Window,
}

/// `Spend.isPlan(provider)`: whether its runs go through a plan's command-line app.
#[must_use]
pub fn is_plan(provider: &str) -> bool {
    providers::by_id(Some(provider)).is_some_and(|p| matches!(p.wire, Wire::ClaudeCli | Wire::CodexCli))
}

/// Whether a run is a plan's: in its command-line app, and paid for by no key.
fn on_a_plan(t: &RunTrace) -> bool {
    is_plan(&t.provider) && !t.by_key
}

/// What runs in a plan's command-line app used that an API key paid for, as the app itself has the cost. None where there was none this week.
#[must_use]
pub fn by_key(traces: &[RunTrace], now: i64, provider: &str) -> Option<Api> {
    let paid: Vec<RunTrace> = traces.iter().filter(|t| t.by_key).cloned().collect();
    Some(api(&paid, now, provider, None)).filter(|api| api.week.runs > 0)
}

/// `Spend.api(traces, now, provider, model)`.
#[must_use]
pub fn api(traces: &[RunTrace], now: i64, provider: &str, model: Option<&str>) -> Api {
    let mine = |t: &RunTrace| t.provider == provider && model.is_none_or(|m| t.model == m);
    Api {
        provider: provider.to_string(),
        model: model.map(str::to_string),
        day: window(traces.iter().filter(|t| mine(t)), now, DAY),
        week: window(traces.iter().filter(|t| mine(t)), now, WEEK),
    }
}

/// `Spend.plan(traces, now, provider)`.
#[must_use]
pub fn plan(traces: &[RunTrace], now: i64, provider: &str) -> Plan {
    let mine = || traces.iter().filter(|t| t.provider == provider && !t.by_key);
    Plan { provider: provider.to_string(), five_hours: window(mine(), now, 5 * HOUR), week: window(mine(), now, WEEK) }
}

/// `Spend.window(traces, now, span)`: the runs that began within `span` before `now`.
pub fn window<'a>(traces: impl IntoIterator<Item = &'a RunTrace>, now: i64, span: i64) -> Window {
    let when = now.wrapping_sub(span).wrapping_add(1)..=now;
    traces.into_iter().filter(|t| when.contains(&t.started)).fold(Window::default(), Window::plus)
}

/// What was used this week on what no line of `connections` says: a video watched, a model a connection had before, a connection that is gone.
/// Each by its provider and model, its name and its two windows. A plan's run costs nothing.
#[must_use]
pub fn others(traces: &[RunTrace], now: i64, connections: &[AiConnection]) -> Vec<(String, Api)> {
    let said = |t: &RunTrace| {
        let on =
            |c: &AiConnection| c.provider == t.provider && (crate::kotlin::is_blank(&c.model) || c.model == t.model);
        // A plan's line says all of its provider's, by whichever key.
        connections.iter().any(|c| on(c) || is_plan(&t.provider) && c.provider == t.provider)
    };
    let mut out: Vec<(String, Api)> = Vec::new();
    for t in traces.iter().filter(|t| !on_a_plan(t) && !said(t)) {
        if out.iter().any(|(_, api)| api.provider == t.provider && api.model.as_ref() == Some(&t.model)) {
            continue;
        }
        let paid: Vec<RunTrace> = traces.iter().filter(|t| !on_a_plan(t)).cloned().collect();
        let spent = api(&paid, now, &t.provider, Some(&t.model));
        let own = |of: &&RunTrace| of.provider == t.provider && of.model == t.model;
        let name = if traces.iter().filter(own).all(|t| t.mode == VIDEO) {
            format!("Videos watched by {}", t.model)
        } else {
            format!("{} \u{b7} {} (no connection now)", t.provider, t.model)
        };
        if spent.week.runs > 0 {
            out.push((name, spent));
        }
    }
    out
}

fn plural(n: i32) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// `Spend.words(w, period)`: "≈ $12.30 this week, at list prices", with what could not be priced.
#[must_use]
pub fn words(w: &Window, period: &str) -> String {
    if w.runs == 0 {
        return format!("Nothing {period}.");
    }
    let mut out = format!("\u{2248} {} {period}, at list prices ({AS_OF})", prices::dollars(w.dollars));
    if w.unpriced > 0 {
        let s = plural(w.unpriced);
        out += &format!("; {} run{s} on a model with no price, counted in tokens only", w.unpriced);
    }
    out + &format!(" \u{b7} {} run{}, {} rounds", w.runs, plural(w.runs), w.rounds)
}

/// `Spend.planWords(p)`: a plan's tally, said as the estimate it is.
#[must_use]
pub fn plan_words(p: &Plan) -> String {
    let tokens = p.week.usage.read().wrapping_add(p.week.usage.output);
    format!(
        "By the app's own count (an estimate, not the plan's meter): {} rounds in the last five hours, {} this week ({} runs, {tokens} tokens).",
        p.five_hours.rounds, p.week.rounds, p.week.runs
    )
}
