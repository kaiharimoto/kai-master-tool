//! `core/ai/providers/Prices.kt`'s list prices by provider and model (`Prices.of(provider, model)`) and on a
//! connection's host ([`of_connection`]: `DeepSeek`'s and `Grok`'s own APIs), the cost of a usage at a price, an
//! up-front estimate, and a sum in dollars as people read it. The table is Kotlin's own fixed list, read off each
//! provider's pricing page on the day it names ([`AS_OF`]).
//!
//! Parity lanes: `ai-trace`, `ai-providers`.

use crate::kotlin;

use super::super::chat::Usage;
use super::super::long_to_double;
use crate::stored::generated::AiConnection;

/// `Prices.AS_OF`: the day every row here was read off its maker's own page (`platform.claude.com/docs/en/about-claude/pricing`,
/// `developers.openai.com/api/docs/pricing`, `ai.google.dev/gemini-api/docs/pricing`, `api-docs.deepseek.com/quick_start/pricing`,
/// `docs.grok.com/docs/models`). Whoever changes a row reads them all again, and says the day.
pub const AS_OF: &str = "1 January 2027";

/// `Prices.Price`: one model's list prices in US dollars per million tokens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Price {
    /// Input.
    pub input: f64,
    /// Output.
    pub output: f64,
    /// A cache read.
    pub cache_read: f64,
    /// A cache write.
    pub cache_write: f64,
    /// A call whose prompt is over this many tokens is billed at [`Self::beyond`].
    pub above: Option<i64>,
    /// The price past [`Self::above`].
    pub beyond: Option<&'static Price>,
}

/// `Price(input, output, cacheRead, cacheWrite)`.
const fn price(input: f64, output: f64, cache_read: f64, cache_write: f64) -> Price {
    Price { input, output, cache_read, cache_write, above: None, beyond: None }
}

/// `Prices.claude(input, output, cacheRead)`: cache writes at 1.25 times input.
const fn claude(input: f64, output: f64, cache_read: f64) -> Price {
    price(input, output, cache_read, input * 1.25)
}

const HAIKU_55_BEYOND: Price = claude(0.50, 2.50, 0.50 * 0.1);

/// Anthropic's own API, by model id.
const ANTHROPIC: &[(&str, Price)] = &[
    ("claude-fable-5-2", claude(8.0, 40.0, 0.20)),
    ("claude-mythos-5-2", claude(8.0, 40.0, 0.20)),
    ("claude-fable-5-1", claude(10.0, 50.0, 0.25)),
    ("claude-mythos-5-1", claude(10.0, 50.0, 0.25)),
    ("claude-fable-5", claude(10.0, 50.0, 1.0)),
    ("claude-mythos-5", claude(10.0, 50.0, 1.0)),
    ("claude-opus-5-6", claude(4.0, 20.0, 0.20)),
    ("claude-opus-5-5", claude(4.0, 20.0, 0.20)),
    ("claude-opus-5", claude(5.0, 25.0, 5.0 * 0.1)),
    ("claude-opus-4-8", claude(5.0, 25.0, 5.0 * 0.1)),
    ("claude-opus-4-7", claude(5.0, 25.0, 5.0 * 0.1)),
    ("claude-opus-4-6", claude(5.0, 25.0, 5.0 * 0.1)),
    ("claude-opus-4-5", claude(5.0, 25.0, 5.0 * 0.1)),
    ("claude-sonnet-5-6", claude(2.0, 10.0, 0.10)),
    ("claude-sonnet-5-5", claude(2.0, 10.0, 0.10)),
    ("claude-sonnet-5", claude(2.0, 10.0, 2.0 * 0.1)),
    ("claude-sonnet-4-6", claude(3.0, 15.0, 3.0 * 0.1)),
    (
        "claude-haiku-5-5",
        Price { above: Some(100_000), beyond: Some(&HAIKU_55_BEYOND), ..claude(0.10, 0.50, 0.10 * 0.1) },
    ),
    ("claude-haiku-4-5", claude(1.0, 5.0, 1.0 * 0.1)),
];

/// A model whose whole request is at a higher price once its prompt is over `$above` tokens: what it read twice, and what it wrote one and
/// a half times.
macro_rules! long {
    ($above:expr, $input:expr, $output:expr, $cache_read:expr, $cache_write:expr) => {
        Price {
            above: Some($above),
            beyond: Some(&price($input * 2.0, $output * 1.5, $cache_read * 2.0, $cache_write * 2.0)),
            ..price($input, $output, $cache_read, $cache_write)
        }
    };
}

/// `OpenAI`'s own API, Standard tier, a cache write for thirty minutes, which is what the app gets.
const OPENAI: &[(&str, Price)] = &[
    ("gpt-6.3-astra", long!(272_000, 8.0, 40.0, 0.4, 10.0)),
    ("gpt-6.2-astra", long!(272_000, 8.0, 40.0, 0.4, 10.0)),
    ("gpt-6-astra", long!(272_000, 10.0, 50.0, 1.0, 12.5)),
    ("gpt-6.2-sol", long!(272_000, 2.0, 10.0, 0.1, 2.5)),
    ("gpt-6.1-sol", long!(272_000, 2.0, 10.0, 0.1, 2.5)),
    ("gpt-6-sol", long!(272_000, 2.0, 10.0, 0.2, 2.5)),
    ("gpt-6.1-terra", long!(272_000, 1.0, 5.0, 0.05, 1.25)),
    ("gpt-6-luna", long!(272_000, 0.1, 0.5, 0.01, 0.125)),
    ("gpt-5.6-sol", long!(272_000, 5.0, 30.0, 0.5, 6.25)),
    ("gpt-5.6-terra", long!(272_000, 2.0, 12.0, 0.2, 2.5)),
    ("gpt-5.6-luna", long!(272_000, 0.2, 1.2, 0.02, 0.25)),
    ("gpt-5.5", long!(272_000, 5.0, 30.0, 0.5, 5.0)),
    ("gpt-5.5-pro", long!(272_000, 30.0, 180.0, 30.0, 30.0)),
    ("gpt-5.4", long!(272_000, 2.5, 15.0, 0.25, 2.5)),
    ("gpt-5.4-pro", long!(272_000, 30.0, 180.0, 30.0, 30.0)),
    ("gpt-5.4-mini", price(0.75, 4.5, 0.075, 0.75)),
    ("gpt-5.4-nano", price(0.2, 1.25, 0.02, 0.2)),
    ("gpt-5.2", price(1.75, 14.0, 0.175, 1.75)),
    ("gpt-5.2-pro", price(21.0, 168.0, 21.0, 21.0)),
    ("gpt-5.1", price(1.25, 10.0, 0.125, 1.25)),
    ("gpt-4.1", price(2.0, 8.0, 0.5, 2.0)),
    ("gpt-4.1-mini", price(0.4, 1.6, 0.1, 0.4)),
    ("gpt-4o", price(2.5, 10.0, 1.25, 2.5)),
    ("gpt-4o-mini", price(0.15, 0.6, 0.075, 0.15)),
    // No longer on the page: as they were read in November 2026.
    ("gpt-5", price(1.25, 10.0, 0.125, 1.25)),
    ("gpt-5-mini", price(0.25, 2.0, 0.025, 0.25)),
    ("gpt-5-nano", price(0.05, 0.4, 0.005, 0.05)),
    ("gpt-4.1-nano", price(0.1, 0.4, 0.025, 0.1)),
    ("o3", price(2.0, 8.0, 0.5, 2.0)),
    ("o4-mini", price(1.1, 4.4, 0.275, 1.1)),
];

const GEMINI_FLASH: Price = price(1.5, 7.5, 0.15, 1.5);
const GEMINI_FLASH_LITE: Price = price(0.30, 2.50, 0.03, 0.30);
const GEMINI_31_PRO: Price = long!(200_000, 2.0, 12.0, 0.2, 2.0);

/// Google's Gemini API, paid tier, its prices from 1 January 2027 on. What a Gemini 4 model keeps costs a quarter more from 12 January on,
/// and is counted so already.
const GEMINI: &[(&str, Price)] = &[
    ("gemini-4-carbon", price(4.0, 20.0, 0.2, 5.0)),
    ("gemini-4-neon", price(3.0, 15.0, 0.15, 3.75)),
    ("gemini-helium", price(1.5, 7.5, 0.075, 1.875)),
    ("gemini-4-hydrogen", price(1.5, 7.5, 0.075, 1.875)),
    ("gemini-3.8-flash", GEMINI_FLASH),
    ("gemini-3.6-flash", GEMINI_FLASH),
    ("gemini-3.5-flash-lite", GEMINI_FLASH_LITE),
    ("gemini-3.1-pro-preview", GEMINI_31_PRO),
    ("gemini-3.1-pro-preview-customtools", GEMINI_31_PRO),
    // Put by Google on the models above under their old names (`ai.google.dev/gemini-api/docs/deprecations`).
    ("gemini-3.7-flash", GEMINI_FLASH),
    ("gemini-2.5-pro", GEMINI_FLASH),
    ("gemini-2.5-flash", GEMINI_FLASH_LITE),
];

fn find(table: &'static [(&str, Price)], id: &str) -> Option<&'static Price> {
    table.iter().find(|(name, _)| *name == id).map(|(_, p)| p)
}

/// `-20\d{6}$`: an Anthropic snapshot's date, which is priced as its model.
fn without_claude_date(id: &str) -> &str {
    let bytes = id.as_bytes();
    if bytes.len() >= 9 {
        let tail = &bytes[bytes.len() - 9..];
        if tail[0] == b'-' && tail[1] == b'2' && tail[2] == b'0' && tail[3..].iter().all(u8::is_ascii_digit) {
            return &id[..id.len() - 9];
        }
    }
    id
}

/// `Prices.of(provider, model)`: the model's list prices on the provider's own API, or none when the table does not
/// hold it. The id is lowercased, a routing prefix and a context tag dropped, and `-latest` too; then it must be in the
/// table exactly.
#[must_use]
pub fn of(provider: &str, model: &str) -> Option<&'static Price> {
    let lower = kotlin::lowercase(kotlin::trim(model));
    let after = lower.rfind('/').map_or(lower.as_str(), |at| &lower[at + 1..]);
    let tagless = after.replace("[1m]", "");
    let id = tagless.strip_suffix("-latest").unwrap_or(&tagless);
    if id.is_empty() {
        return None;
    }
    match provider {
        "anthropic" => find(ANTHROPIC, without_claude_date(id)),
        "openai" => find(OPENAI, id),
        "gemini" => find(GEMINI, id),
        _ => None,
    }
}

/// What a search that Anthropic runs itself costs beside its tokens, in dollars.
pub const SEARCH: f64 = 0.01;

/// `Prices.cost(price, usage)`: what the `usage` of one request cost at `price`, in dollars, at the higher tier when its prompt is over
/// the threshold. What many requests used together is [`of_many`]'s.
#[must_use]
pub fn cost(price: &Price, usage: &Usage) -> f64 {
    let prompt = usage.input.wrapping_add(usage.cache_read).wrapping_add(usage.cache_write);
    let p = match (price.above, price.beyond) {
        (Some(above), Some(beyond)) if prompt > above => beyond,
        _ => price,
    };
    at(p, usage)
}

/// What many requests used together cost, at the price of an ordinary one: that several are long together makes none of them a long one.
/// Where a limit is held to it each request is priced by itself ([`cost`]), for one that is long is dearer.
#[must_use]
pub fn of_many(price: &Price, usage: &Usage) -> f64 {
    at(price, usage)
}

fn at(p: &Price, usage: &Usage) -> f64 {
    (long_to_double(usage.input) * p.input
        + long_to_double(usage.output) * p.output
        + long_to_double(usage.cache_read) * p.cache_read
        + long_to_double(usage.cache_write) * p.cache_write)
        / 1_000_000.0
}

/// `Prices.dollars(usd)`: a sum as people read it, "$1.80", "$24", "< $0.01", whole dollars from $100.
#[must_use]
pub fn dollars(usd: f64) -> String {
    let c = kotlin::round_to_long(usd * 100.0);
    if usd <= 0.0 {
        "$0".to_string()
    } else if c < 1 {
        "< $0.01".to_string()
    } else if c < 10_000 {
        format!("${}.{:02}", c / 100, c % 100)
    } else {
        let digits = kotlin::round_to_long(usd).to_string();
        let reversed: Vec<char> = digits.chars().rev().collect();
        let grouped: Vec<String> = reversed.chunks(3).map(|c| c.iter().collect()).collect();
        format!("${}", grouped.join(",").chars().rev().collect::<String>())
    }
}

/// `Prices.UNKNOWN`: what the person is told when their model is not in the table.
pub const UNKNOWN: &str = "see your provider's pricing";

/// `Prices.ESTIMATE_READ_SHARE`: the share of an estimate's tokens that are read rather than written.
pub const ESTIMATE_READ_SHARE: f64 = 0.9;

const GROK_420: &str = "grok-4.20-0309-";
/// Several of that one at once, at the same price.
const GROK_420_MANY: &str = "grok-4.20-multi-agent-0309";

const DEEPSEEK_FLASH: Price = price(0.30, 1.20, 0.006, 0.30);

/// `DeepSeek`'s own API, peak rates: input, cache hit, output; a cache write bills as input.
const DEEPSEEK: &[(&str, Price)] = &[
    ("deepseek-flash", DEEPSEEK_FLASH),
    ("deepseek-v4-flash", DEEPSEEK_FLASH),
    ("deepseek-v4-pro", price(1.32, 3.96, 0.044, 1.32)),
];

/// Grok's own API: at a prompt of 200k tokens or more, the whole request at the higher rate.
const fn tiered(i: f64, c: f64, o: f64, beyond: &'static Price) -> Price {
    Price { input: i, output: o, cache_read: c, cache_write: i, above: Some(199_999), beyond: Some(beyond) }
}

const GROK_TOP_BEYOND: Price = price(4.0, 12.0, 1.0, 4.0);
const GROK_45_BEYOND: Price = price(4.0, 12.0, 0.6, 4.0);
const GROK_MID_BEYOND: Price = price(2.5, 5.0, 0.4, 2.5);
const GROK_TOP: Price = tiered(2.0, 0.5, 6.0, &GROK_TOP_BEYOND);
const GROK_MID: Price = tiered(1.25, 0.2, 2.5, &GROK_MID_BEYOND);

const GROK: &[(&str, Price)] = &[
    ("grok-4.7", GROK_TOP),
    ("grok-4.6", GROK_TOP),
    ("grok-4.5", tiered(2.0, 0.3, 6.0, &GROK_45_BEYOND)),
    ("grok-4.3", GROK_MID),
    (GROK_420, GROK_MID),
    (GROK_420_MANY, GROK_MID),
];

/// What a run beside a conversation spent, priced when the conversation's own rounds, `among`, are: unpriced beside them it would count
/// as nothing.
#[must_use]
pub fn beside(mut spent: Usage, among: &Usage, connection: &AiConnection) -> Usage {
    if spent.cost_usd.is_none() && among.cost_usd.is_some() {
        let price = of_connection(&connection.provider, connection.base_url.as_deref(), &connection.model);
        spent.cost_usd = price.map(|p| cost(p, &spent));
    }
    spent
}

/// `sum` with one more request's `spent`, priced together where either is: one with a cost of its own beside others without would pass for
/// all that they cost.
#[must_use]
pub fn with(sum: &Usage, spent: &Usage, connection: &AiConnection) -> Usage {
    let priced = |u: &Usage| u.cost_usd.is_some();
    let none = sum.read() == 0 && sum.output == 0;
    if priced(sum) == priced(spent) || none {
        return sum.plus(spent);
    }
    if priced(sum) {
        return sum.plus(&beside(spent.clone(), sum, connection));
    }
    let price = of_connection(&connection.provider, connection.base_url.as_deref(), &connection.model);
    let before = Usage { cost_usd: price.map(|p| of_many(p, sum)), ..sum.clone() };
    before.plus(spent)
}

/// `Prices.of(connection, model)`: the model's list price on a connection, an OpenAI-compatible one priced by its host
/// alone (`DeepSeek`'s and `Grok`'s own APIs), any other by its provider.
#[must_use]
pub fn of_connection(provider: &str, base_url: Option<&str>, model: &str) -> Option<&'static Price> {
    if provider != "compatible" {
        return of(provider, model);
    }
    let lower = kotlin::lowercase(kotlin::trim(model));
    let id = lower.rfind('/').map_or(lower.as_str(), |at| &lower[at + 1..]);
    match super::super::wire::wire_dialect::of(base_url.unwrap_or("")) {
        super::super::wire::wire_dialect::DEEPSEEK => find(DEEPSEEK, id),
        super::super::wire::wire_dialect::XAI => {
            find(GROK, id).or_else(|| if id.starts_with(GROK_420) { find(GROK, GROK_420) } else { None })
        }
        _ => None,
    }
}

/// `Prices.assumed(tokens)`: tokens split as an estimate assumes, nine in ten read uncached, the rest written.
#[must_use]
pub fn assumed(tokens: i64) -> Usage {
    let read = kotlin::round_to_long(long_to_double(tokens) * ESTIMATE_READ_SHARE);
    Usage { input: read, output: tokens.wrapping_sub(read), ..Usage::default() }
}

/// `Prices.estimate(price, tokens)`: an up-front estimate of `tokens` at `price`.
#[must_use]
pub fn estimate(price: &Price, tokens: i64) -> f64 {
    of_many(price, &assumed(tokens))
}

/// `Prices.words(usd)`: the figure with its date, or [`UNKNOWN`] when there is nothing to price.
#[must_use]
pub fn words(usd: Option<f64>) -> String {
    match usd {
        None => UNKNOWN.to_string(),
        Some(usd) => format!("\u{2248} {} at list prices, {AS_OF}", dollars(usd)),
    }
}

/// `Prices.total(parts)`: what several seats or runs cost together, none when any of them has no price.
#[must_use]
pub fn total(parts: &[(Option<&Price>, Usage)]) -> Option<f64> {
    if parts.is_empty() || parts.iter().any(|(p, _)| p.is_none()) {
        return None;
    }
    Some(parts.iter().filter_map(|(p, u)| p.map(|p| of_many(p, u))).sum())
}
