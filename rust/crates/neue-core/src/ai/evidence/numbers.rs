//! `core/ai/evidence/Numbers.kt`: the numbers a claim stakes itself on, and whether a check produced them. A
//! percentage, a probability or odds in what Ai writes must appear in what a tool computed, at the precision Ai wrote
//! it, or it is a number nobody checked.
//!
//! Its regular expressions are Kotlin's own, read by [`crate::kotlin::regex`] as the JVM reads them.
//!
//! Parity lane: `ai-evidence`.

use std::sync::LazyLock;

use crate::kotlin::{self, regex::Regex};

/// `Numbers.Claimed`: one number a claim makes, as a fraction of one, and how precisely it was written.
#[derive(Debug, Clone, PartialEq)]
pub struct Claimed {
    /// What was written.
    pub written: String,
    /// The number, a fraction of one.
    pub value: f64,
    /// The decimals it was written to, a percentage's two counted.
    pub decimals: i32,
}

static PERCENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<![\w.])(\d{1,3}(?:\.\d+)?)\s?%", false));
static ODDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?<![\w.])(\d+(?:\.\d+)?)\s+(?:in|out of)\s+(\d+(?:\.\d+)?)(?![\w.])", true));
static DECIMAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<![\w.%])(0\.\d+)(?![\w.%])", false));
static ANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-?\d+(?:\.\d+)?(?:[eE]-?\d+)?", false));
static RANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(?<![\\w.])(\\d{1,3}(?:\\.\\d+)?)\\s?[\u{2013}-]\\s?(\\d{1,3}(?:\\.\\d+)?)\\s?%", false)
});
static SLASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<![\w.])(\d+)\s*/\s*(\d+)(?![\w.])", false));
static KEYED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""([A-Za-z_]+)"\s*:\s*(-?\d+(?:\.\d+)?(?:[eE]-?\d+)?)"#, false));
static PROBABILITY_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(p|prob|probability|odds|rate|share|chance|pct|percent|reached|reach|winrate|win_rate|expected)$|probab|percent|chance|_rate$|_pct$|_share$",
        true,
    )
});

/// `Numbers.BARE_TOOLS`: the tools whose whole answer is a computed number, read bare by [`values`].
pub const BARE_TOOLS: &[&str] = &["calculate", "world_run"];

/// `String.toDouble()` on what a pattern of digits took: always a number.
fn number(text: &str) -> f64 {
    kotlin::to_double_or_null(text).unwrap_or(f64::NAN)
}

/// `Numbers.claimed(text)`: the percentages, odds and probabilities in `text`, in the order written.
#[must_use]
pub fn claimed(text: &str) -> Vec<Claimed> {
    let mut out: Vec<(usize, Claimed)> = Vec::new();
    for m in PERCENT.find_all(text) {
        let n = m.group(1);
        out.push((
            m.start,
            Claimed { written: m.value().to_string(), value: number(n) / 100.0, decimals: decimals_of(n) + 2 },
        ));
    }
    for m in ODDS.find_all(text) {
        let a = number(m.group(1));
        let b = number(m.group(2));
        if b > 0.0 && a <= b {
            out.push((m.start, Claimed { written: m.value().to_string(), value: a / b, decimals: 3 }));
        }
    }
    for m in DECIMAL.find_all(text) {
        out.push((
            m.start,
            Claimed { written: m.value().to_string(), value: number(m.value()), decimals: decimals_of(m.value()) },
        ));
    }
    // `sortedBy`: stable, so a tie keeps the order of the passes.
    out.sort_by_key(|(at, _)| *at);
    out.into_iter().map(|(_, c)| c).collect()
}

/// `Numbers.values(source, bare)`: the probabilities `source` states, strictly as written unless `bare`, which also
/// reads every number as itself and as a percentage.
#[must_use]
pub fn values(source: &str, bare: bool) -> Vec<f64> {
    let mut out = Vec::new();
    for m in PERCENT.find_all(source) {
        out.push(number(m.group(1)) / 100.0);
    }
    for m in RANGE.find_all(source) {
        out.push(number(m.group(1)) / 100.0);
        out.push(number(m.group(2)) / 100.0);
    }
    for m in DECIMAL.find_all(source) {
        out.push(number(m.value()));
    }
    for re in [&*ODDS, &*SLASH] {
        for m in re.find_all(source) {
            let a = number(m.group(1));
            let b = number(m.group(2));
            if b > 0.0 && a <= b {
                out.push(a / b);
            }
        }
    }
    for m in KEYED.find_all(source) {
        if !PROBABILITY_KEY.contains_match_in(m.group(1)) {
            continue;
        }
        let Some(v) = kotlin::to_double_or_null(m.group(2)) else { continue };
        if (0.0..=1.0).contains(&v) {
            out.push(v);
        } else if (0.0..=100.0).contains(&v) {
            out.push(v / 100.0);
        }
    }
    if bare {
        for m in ANY.find_all(source) {
            let Some(v) = kotlin::to_double_or_null(m.value()) else { continue };
            out.push(v);
            if (0.0..=100.0).contains(&v) {
                out.push(v / 100.0);
            }
        }
    }
    out
}

/// `10.0.pow(-d)`: a power of ten exact below 10^22, so its reciprocal is the nearest double, as Java's `pow` gives it.
fn tenth_power(d: i32) -> f64 {
    let mut p = 1.0f64;
    for _ in 0..d.unsigned_abs() {
        p *= 10.0;
    }
    if d >= 0 { 1.0 / p } else { p }
}

/// `Numbers.found(claim, sources)`: whether `claim` is one of the sources' numbers at the precision it was written.
#[must_use]
pub fn found(claim: &Claimed, sources: &[f64]) -> bool {
    let half = 0.5 * tenth_power(claim.decimals) + 1e-9;
    sources.iter().any(|s| (s - claim.value).abs() <= half)
}

/// `Numbers.unsourced(text, sources, bare)`: the claims in `text` no source computed.
#[must_use]
pub fn unsourced(text: &str, sources: &[String], bare: &[String]) -> Vec<Claimed> {
    let claims = claimed(text);
    if claims.is_empty() {
        return claims;
    }
    let mut vs: Vec<f64> = sources.iter().flat_map(|s| values(s, false)).collect();
    vs.extend(bare.iter().flat_map(|s| values(s, true)));
    claims.into_iter().filter(|c| !found(c, &vs)).collect()
}

/// `Numbers.isEstimate(text)`: whether `text` marks itself an estimate in so many words.
#[must_use]
pub fn is_estimate(text: &str) -> bool {
    let low = kotlin::lowercase(text);
    ["(estimate)", "estimate:", "my estimate", "roughly estimated"].iter().any(|w| low.contains(w))
}

/// `substringAfter('.', "").length`, in UTF-16 units.
fn decimals_of(n: &str) -> i32 {
    let after = n.find('.').map_or("", |at| &n[at + 1..]);
    i32::try_from(kotlin::length(after)).unwrap_or(i32::MAX)
}
