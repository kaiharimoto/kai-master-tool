//! `core/ai/advisor/Advisor.kt`: a stronger model the working one may consult in the middle of a turn. Offered only where
//! both are Anthropic's, the pair is in Anthropic's table and both are priced, and never another once one was used.
//!
//! Parity lane: `ai-advisor`. The models' names are Kotlin's own table.

use std::sync::LazyLock;

use crate::ai::chat::{MODE_AGENT, MODE_COURSE, MODE_DUEL, MODE_MATCH, MODE_PRINCIPLES, Usage};
use crate::ai::providers::prices;
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `Advisor.TYPE`: the tool as the API names it.
pub const TYPE: &str = "advisor_20260301";
/// `Advisor.NAME`.
pub const NAME: &str = "advisor";
/// `Advisor.BETA`: the API's flag for it.
pub const BETA: &str = "advisor-tool-2026-03-01";
/// `Advisor.PROVIDER`: whose blocks the advisor's own are, kept in a turn: the beta wire's, never the plain wire's.
pub const PROVIDER: &str = "anthropic-beta";
/// `Advisor.ITERATION`: the kind the API reports an advisor call's tokens under.
pub const ITERATION: &str = "advisor_message";

/// `Advisor.NEVER`: the modes it is never offered in, where something is held out or a seat is alone.
pub const NEVER: [&str; 5] = [MODE_COURSE, MODE_PRINCIPLES, MODE_MATCH, MODE_DUEL, MODE_AGENT];

const UP_TO_SONNET_4_6: &[&str] = &[
    "claude-mythos-5-2",
    "claude-fable-5-2",
    "claude-mythos-5-1",
    "claude-fable-5-1",
    "claude-mythos-5",
    "claude-fable-5",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-opus-4-8",
    "claude-opus-4-7",
    "claude-opus-4-6",
    "claude-sonnet-5-5",
    "claude-sonnet-5",
    "claude-haiku-5-5",
    "claude-sonnet-4-6",
];
const SONNET_5: &[&str] = &[
    "claude-mythos-5-2",
    "claude-fable-5-2",
    "claude-mythos-5-1",
    "claude-fable-5-1",
    "claude-mythos-5",
    "claude-fable-5",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-opus-4-8",
    "claude-opus-4-7",
    "claude-sonnet-5-5",
    "claude-sonnet-5",
    "claude-haiku-5-5",
];
const OPUS_4_6: &[&str] = &[
    "claude-mythos-5-2",
    "claude-fable-5-2",
    "claude-mythos-5-1",
    "claude-fable-5-1",
    "claude-mythos-5",
    "claude-fable-5",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-opus-4-8",
    "claude-opus-4-7",
    "claude-opus-4-6",
    "claude-sonnet-5-5",
    "claude-sonnet-5",
    "claude-haiku-5-5",
];
const OPUS_4_7: &[&str] = &[
    "claude-mythos-5-2",
    "claude-fable-5-2",
    "claude-mythos-5-1",
    "claude-fable-5-1",
    "claude-mythos-5",
    "claude-fable-5",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-opus-4-8",
    "claude-opus-4-7",
    "claude-sonnet-5-5",
];
const FIVE: &[&str] = &[
    "claude-mythos-5-2",
    "claude-fable-5-2",
    "claude-mythos-5-1",
    "claude-fable-5-1",
    "claude-mythos-5",
    "claude-fable-5",
    "claude-opus-5-5",
    "claude-opus-5",
];
const FIVE_ONE: &[&str] = &["claude-mythos-5-2", "claude-fable-5-2", "claude-mythos-5-1", "claude-fable-5-1"];
const FIVE_TWO: &[&str] = &["claude-mythos-5-2", "claude-fable-5-2"];
const SONNET_5_5: &[&str] = &[
    "claude-mythos-5-2",
    "claude-fable-5-2",
    "claude-mythos-5-1",
    "claude-fable-5-1",
    "claude-mythos-5",
    "claude-fable-5",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-5",
];

/// `Advisor.PAIRS`: the request's model and the advisors it accepts.
pub const PAIRS: &[(&str, &[&str])] = &[
    ("claude-haiku-4-5", UP_TO_SONNET_4_6),
    ("claude-sonnet-4-6", UP_TO_SONNET_4_6),
    ("claude-sonnet-5", SONNET_5),
    ("claude-haiku-5-5", SONNET_5),
    ("claude-opus-4-6", OPUS_4_6),
    ("claude-opus-4-7", OPUS_4_7),
    ("claude-opus-4-8", OPUS_4_7),
    ("claude-opus-5-5", FIVE),
    ("claude-opus-5", FIVE),
    ("claude-fable-5", FIVE),
    ("claude-mythos-5", FIVE),
    ("claude-fable-5-1", FIVE_ONE),
    ("claude-mythos-5-1", FIVE_ONE),
    ("claude-fable-5-2", FIVE_TWO),
    ("claude-mythos-5-2", FIVE_TWO),
    ("claude-sonnet-5-5", SONNET_5_5),
];

static DATED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-\d{8}$", false));

/// `Advisor.base(model)`: an id as the table names it, a date and a context window's mark taken off.
#[must_use]
pub fn base(model: &str) -> String {
    let id = kotlin::trim(model);
    DATED.replace(id.split_once('[').map_or(id, |(before, _)| before), "")
}

fn advisors(executor: &str) -> &'static [&'static str] {
    let executor = base(executor);
    PAIRS.iter().find(|(e, _)| *e == executor).map_or(&[], |(_, all)| all)
}

/// `Advisor.valid(executor, advisor)`: whether the one accepts the other, by the table.
#[must_use]
pub fn valid(executor: &str, advisor: &str) -> bool {
    let advisor = base(advisor);
    advisors(executor).iter().any(|a| *a == advisor)
}

/// Whether a model's calls can be priced.
pub type Priced<'a> = &'a dyn Fn(&str) -> bool;

/// `Advisor.offer`: the advisor to put on a request. `chosen` is the connection's setting; `used` the one the conversation
/// already sent, never another after it; `answered` whether the model has answered in this conversation yet, when none is
/// begun with.
#[must_use]
pub fn offer(
    (provider, executor): (&str, &str),
    chosen: &str,
    used: Option<&str>,
    mode: &str,
    answered: bool,
    priced: Priced,
) -> Option<String> {
    if NEVER.contains(&mode) || provider != "anthropic" {
        return None;
    }
    let chosen = Some(kotlin::trim(chosen)).filter(|c| !answered && !c.is_empty());
    let advisor = used.filter(|u| !kotlin::is_blank(u)).or(chosen)?;
    (valid(executor, advisor) && priced(executor) && priced(advisor)).then(|| advisor.to_string())
}

/// `Advisor.choices(provider, executor, priced)`: the advisors Settings offers.
#[must_use]
pub fn choices(provider: &str, executor: &str, priced: Priced) -> Vec<&'static str> {
    if provider != "anthropic" {
        return Vec::new();
    }
    advisors(executor).iter().copied().filter(|a| priced(a)).collect()
}

/// `Advisor.refusal(provider, executor, chosen, priced)`: why it cannot advise here, in words for Settings.
#[must_use]
pub fn refusal(provider: &str, executor: &str, chosen: &str, priced: Priced) -> Option<String> {
    if kotlin::is_blank(chosen) {
        None
    } else if provider != "anthropic" {
        Some("The advisor is Anthropic's own tool: it needs an Anthropic connection.".to_string())
    } else if !valid(executor, chosen) {
        Some(format!(
            "{chosen} cannot advise {executor}: the advisor must be at least as capable, by Anthropic's table."
        ))
    } else if !priced(executor) || !priced(chosen) {
        let why = "The app has no price for one of these models, so the advisor's cost could not be counted.";
        Some(why.to_string())
    } else {
        None
    }
}

/// `Advisor.Iteration`: one advisor call's tokens.
#[derive(Debug, Clone, PartialEq)]
pub struct Iteration {
    /// The advisor.
    pub model: String,
    /// What it used.
    pub usage: Usage,
}

/// `Advisor.fold(provider, executor, own, advisors)`: the round's use with the advisor's calls in it: tokens summed, each
/// part at its own model's price, and no cost when any part has none.
#[must_use]
pub fn fold(provider: &str, executor: &str, own: &Usage, advisors: &[Iteration]) -> Usage {
    let unpriced = |u: &Usage| Usage { cost_usd: None, ..u.clone() };
    let tokens = advisors.iter().fold(unpriced(own), |acc, a| acc.plus(&unpriced(&a.usage)));
    let cost = |model: &str, u: &Usage| u.cost_usd.or_else(|| prices::of(provider, model).map(|p| prices::cost(p, u)));
    let parts = std::iter::once((executor, own)).chain(advisors.iter().map(|a| (a.model.as_str(), &a.usage)));
    let costs: Option<Vec<f64>> = parts.map(|(m, u)| cost(m, u)).collect();
    Usage {
        cost_usd: costs.map(|all| all.into_iter().fold(0.0, |a, b| a + b)),
        // The advisor's reading is its own, never the working model's window.
        advisor_read: advisors.iter().fold(0, |a, i| a.wrapping_add(i.usage.read())),
        ..tokens
    }
}
