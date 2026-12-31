//! `core/ai/evidence/Numbers.kt`: the numbers a claim stakes itself on, and whether a check produced them. A
//! percentage, a probability or odds in what Ai writes must appear in what a tool computed, at the precision Ai wrote
//! it, or it is a number nobody checked.
//!
//! Its regular expressions are Kotlin's own, read by [`crate::kotlin::regex`] as the JVM reads them.
//!
//! Parity lane: `ai-evidence`. **Two departures from Kotlin**, held by `tests/evidence_numbers.rs`: a share is one also in words, over what is
//! counted ("9 of 10 hands", "two hands in three") and with a decimal comma (B1535); and of a calculation its answer alone counts, where it
//! worked something out (B1534).

use std::sync::LazyLock;

use crate::ai::calc::calc;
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

/// What may stand between a number and its sign: spaces of any kind, what cannot be seen, and marks of emphasis.
const GAP: &str = "[\\s\u{a0}\u{2000}-\u{200f}\u{2028}-\u{202f}\u{205f}-\u{2064}\u{3000}\u{feff}*_~`]{0,6}";
/// The sign itself, or the word for it.
const SIGN: &str = "(?:[%\u{ff05}\u{fe6a}\u{66a}]|per[\\s\u{a0}-]?cent(?![A-Za-z])|pct(?![A-Za-z]))";
/// Nothing that would make the number before it another one. A full stop that ends a sentence is no part of it.
const ENDS: &str = r"(?![A-Za-z0-9]|\.\d)";
const NUMBER: &str = r"(?<![A-Za-z0-9.])(\d{1,3}(?:\.\d+|,\d{1,2})?)";
/// A number in words, to a hundred.
const SAID: &str = "(?:(?:twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety)(?:[\\s\u{a0}-]+(?:one|two|three|four|five|six|seven|eight|nine)(?![A-Za-z]))?|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|one|two|three|four|five|six|seven|eight|nine|(?:(?:a|one)\\s+)?hundred)(?![A-Za-z])";
/// What a share is a share of.
const COUNTED: &str =
    "(?:(?:opening|sample|test|dealt)\\s+)?(?:hands?|games?|matches|times|openings|duels|deals|tries)(?![A-Za-z])";
/// What a number of is no share: "one in two turns", "two of three copies".
const NO_SHARE: &str =
    "(?!\\s+(?:turns?|cards?|copies|copy|zones?|steps?|phases?|columns?|chains?|levels?|hands?\\s+left)(?![A-Za-z]))";

static PERCENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!("{NUMBER}{GAP}{SIGN}"), true));
static ODDS: LazyLock<Regex> = LazyLock::new(|| {
    let between = "[\\s\u{a0}-]+";
    let first = r"(?<![\w.])(\d+(?:\.\d+)?)[*_]{0,3}";
    Regex::new(&format!(r"{first}{between}(?:in|out\s+of){between}[*_]{{0,3}}(\d+(?:\.\d+)?){ENDS}"), true)
});
static DECIMAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?<![\w.%])(0\.\d+)(?![A-Za-z0-9]|\.\d|{GAP}{SIGN})"), true));
static ANY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-?\d+(?:\.\d+)?(?:[eE]-?\d+)?", false));
static RANGE: LazyLock<Regex> = LazyLock::new(|| {
    let to = "(?:[\u{2013}\u{2014}-]|to)";
    Regex::new(&format!(r"{NUMBER}{GAP}{to}{GAP}(\d{{1,3}}(?:\.\d+|,\d{{1,2}})?){GAP}{SIGN}"), true)
});
/// "sixty per cent", "sixty-five %".
static SAID_PERCENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?<![A-Za-z0-9.-])({SAID}){GAP}-?{SIGN}"), true));
/// "two in three", "nine out of 10". In digits alone it is [`ODDS`].
static SAID_ODDS: LazyLock<Regex> = LazyLock::new(|| {
    let between = "[\\s\u{a0}-]+";
    let to = format!("{between}(?:in|out\\s+of){between}(?:every\\s+)?");
    Regex::new(
        &format!(
            r"(?<![\w.-])(?:({SAID}){to}({SAID}|\d+){ENDS}|(\d+){to}({SAID})){NO_SHARE}(?!\s+{COUNTED}\s+(?:in|of)\s)"
        ),
        true,
    )
});
/// "two hands in three", "9 games out of 10".
static SHARE_IN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        &format!(
            r"(?<![\w.-])({SAID}|\d+)\s+{COUNTED}\s+(?:in|out\s+of)\s+(?:every\s+)?({SAID}|\d+){ENDS}{NO_SHARE}(?!\s+{COUNTED})"
        ),
        true,
    )
});
/// "9 of 10 hands", "nine of the ten games", and not "best two of three games".
static SHARE_OF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        &format!(r"(?<![\w.-])(?<!best\s)({SAID}|\d+)\s+of\s+(?:the\s+|every\s+)?({SAID}|\d+)\s+{COUNTED}"),
        true,
    )
});
static SLASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(&format!(r"(?<![\w.])(\d+)\s*/\s*(\d+){ENDS}"), false));
/// "9/10 hands": a share of what is counted, never "3/3 copies" or a date.
static SHARE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?<![\w./])(\d+)\s*/\s*(\d+)[*_]{0,3}\s+(?:(?:opening|sample|test|dealt)\s+)?(?:hands?|games?|matches|times|openings|duels|deals|tries)(?![A-Za-z])",
        true,
    )
});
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

/// `String.toDouble()` on what a pattern of digits took: always a number. A comma in it is a decimal one.
fn number(text: &str) -> f64 {
    kotlin::to_double_or_null(&text.replace(',', ".")).unwrap_or(f64::NAN)
}

/// What [`SAID`] took, or digits.
fn told(text: &str) -> f64 {
    const ONES: [&str; 20] = [
        "",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = ["", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    let text = kotlin::lowercase(text);
    if text.ends_with("hundred") {
        return 100.0;
    }
    let worth = |word: &str| {
        let at = |list: &[&str]| list.iter().position(|w| *w == word).and_then(|n| u8::try_from(n).ok()).map(f64::from);
        at(&ONES).or_else(|| at(&TENS).map(|tens| tens * 10.0))
    };
    let words = text.split(|c: char| !c.is_ascii_alphanumeric() && c != '.').filter(|w| !w.is_empty());
    words.map(|w| worth(w).unwrap_or_else(|| number(w))).sum()
}

/// The shares of `text` in the ways Kotlin did not read: where each stands, what was written, what it is, and its decimals.
fn told_shares(text: &str) -> Vec<(usize, String, f64, i32)> {
    let percent = SAID_PERCENT.find_all(text).into_iter();
    let mut out: Vec<_> = percent.map(|m| (m.start, m.value().to_string(), told(m.group(1)) / 100.0, 2)).collect();
    for (which, re) in [&*SAID_ODDS, &*SHARE_IN, &*SHARE_OF].into_iter().enumerate() {
        for m in re.find_all(text) {
            // The two ways of the first: the number before in words, or in digits.
            let first = if which == 0 && m.group(1).is_empty() { 3 } else { 1 };
            let (part, all) = (told(m.group(first)), told(m.group(first + 1)));
            // "one in one turn" and "one of one" are said of no chance.
            if all > 1.0 && part <= all {
                out.push((m.start, m.value().to_string(), part / all, 3));
            }
        }
    }
    out
}

/// What of a tool's answer `content` is a number it worked out: of `calculate` what stands after the last "=", and nothing where the sum before
/// it puts nothing together (B1534). Of any other tool it is the whole.
#[must_use]
pub fn answer<'a>(tool: &str, content: &'a str) -> &'a str {
    match content.rsplit_once('=') {
        Some((sum, answer)) if tool == "calculate" => {
            if calc::works(kotlin::trim(sum)) {
                answer
            } else {
                ""
            }
        }
        _ => content,
    }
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
    // "70\u{2013}75 %" claims both its ends: the second is read as any percentage is.
    let ranges = RANGE.find_all(text);
    for m in &ranges {
        let n = m.group(1);
        out.push((
            m.start,
            Claimed { written: m.value().to_string(), value: number(n) / 100.0, decimals: 2 + decimals_of(n) },
        ));
    }
    for counted in [&*ODDS, &*SHARE] {
        for m in counted.find_all(text) {
            let part = number(m.group(1));
            let all = number(m.group(2));
            if all > 0.0 && part <= all {
                out.push((m.start, Claimed { written: m.value().to_string(), value: part / all, decimals: 3 }));
            }
        }
    }
    for (start, written, value, decimals) in told_shares(text) {
        out.push((start, Claimed { written, value, decimals }));
    }
    let inside = |at: usize| ranges.iter().any(|r| (r.start..r.end).contains(&at));
    for m in DECIMAL.find_all(text).into_iter().filter(|m| !inside(m.start)) {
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
            let part = number(m.group(1));
            let all = number(m.group(2));
            if all > 0.0 && part <= all {
                out.push(part / all);
            }
        }
    }
    out.extend(told_shares(source).into_iter().map(|(_, _, value, _)| value));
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
    let after = n.find(['.', ',']).map_or("", |at| &n[at + 1..]);
    i32::try_from(kotlin::length(after)).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B1290: a range ends where its last letter does, however many bytes its dash is: the number right after it was passed over.
    #[test]
    fn a_number_right_after_a_range_is_claimed_too() {
        for dash in ["-", "\u{2013}"] {
            let said: Vec<String> = claimed(&format!("20{dash}30% 0.4")).into_iter().map(|c| c.written).collect();
            assert!(said.iter().any(|w| w == "0.4"), "{said:?}");
        }
    }
}
