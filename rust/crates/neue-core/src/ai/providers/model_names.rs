//! `core/ai/providers/ModelNames.kt`: a model's id as a person says it (`claude-opus-5-5` is "Opus 5.5"), and the
//! words a picker says a model with. Display only; an id it does not know is tidied, never refused.
//!
//! Parity lane: `ai-providers`.

use std::sync::LazyLock;

use crate::ai::wire::anthropic_models;
use crate::kotlin::{self, regex::Regex};

use super::providers;

static DATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[-_@](20\d{6}|20\d{2}-\d{2}-\d{2}|\d{4})$", false));
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-v\d+(:\d+)?$", false));
static SERIAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-\d{3}$", false));
static REASONING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^o\d", false));

/// `ModelNames.short(id)`: an id as a person says it, a routing prefix, a version tag and dates dropped.
#[must_use]
pub fn short(id: &str) -> String {
    let mut s = kotlin::trim(id).to_string();
    if s.is_empty() {
        return s;
    }
    if let Some(at) = s.rfind('/') {
        s = s[at + 1..].to_string();
    }
    if let Some(at) = s.find("claude").filter(|at| *at > 0) {
        s = s[at..].to_string();
    }
    s = VERSION.replace(&s, "");
    if let Some(t) = s.strip_suffix("-latest") {
        s = t.to_string();
    }
    for _ in 0..2 {
        s = DATE.replace(&s, "");
    }
    s = SERIAL.replace(&s, "");
    let lower = kotlin::lowercase(&s);
    if lower.starts_with("claude") {
        claude(&lower)
    } else if lower.starts_with("gpt-") {
        gpt(&s)
    } else if REASONING.contains_match_in(&lower) {
        lower
    } else {
        words(&s)
    }
}

/// `replaceFirstChar { it.uppercase() }`: the first UTF-16 unit in upper case by the full mapping (`Char.uppercase()`
/// is a one-character string's), so a leading `ß` is `SS`. Half of a pair is a string `uppercase` keeps.
fn capitalised(w: &str) -> String {
    let units = crate::ai::units(w);
    match units.first() {
        None => return String::new(),
        Some(u) if (0xD800..=0xDFFF).contains(u) => return w.to_string(),
        Some(_) => {}
    }
    let head = crate::ai::text_of(&units[..1]);
    format!("{}{}", kotlin::uppercase(&head), crate::ai::text_of(&units[1..]))
}

fn claude(id: &str) -> String {
    let rest = id.strip_prefix("claude").unwrap_or(id).trim_matches(['-', '_']);
    let parts: Vec<&str> = rest.split(['-', '_']).filter(|p| !p.is_empty()).collect();
    let family = parts.iter().find(|p| p.encode_utf16().any(|u| kotlin::is_letter_code_point(u32::from(u))));
    let numbers: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|p| p.encode_utf16().all(|u| kotlin::is_digit(u) || u == u16::from(b'.')) && kotlin::length(p) <= 3)
        .collect();
    let name = family.map_or_else(|| "Claude".to_string(), |f| capitalised(f));
    if numbers.is_empty() { name } else { format!("{name} {}", numbers.join(".")) }
}

fn gpt(id: &str) -> String {
    let parts: Vec<&str> = id.get(4..).unwrap_or("").split('-').filter(|p| !p.is_empty()).collect();
    match parts.split_first() {
        None => "GPT".to_string(),
        Some((first, rest)) => {
            let mut out = vec![format!("GPT-{first}")];
            out.extend(rest.iter().map(ToString::to_string));
            out.join(" ")
        }
    }
}

fn words(id: &str) -> String {
    id.split(['-', '_', ':', ' ']).filter(|w| !w.is_empty()).map(capitalised).collect::<Vec<_>>().join(" ")
}

const ALIASES: &[(&str, &str)] = &[
    ("default", "default: the recommended model for your account"),
    ("best", "best: the most capable model available"),
    ("fable", "fable: the newest Fable (5.2 on Claude Code 2.1.321+)"),
    ("opus", "opus: the newest Opus"),
    ("sonnet", "sonnet: the newest Sonnet"),
    ("haiku", "haiku: the newest Haiku"),
    ("opus[1m]", "opus[1m]: Opus with a million-token window"),
    ("sonnet[1m]", "sonnet[1m]: Sonnet with a million-token window"),
    ("opusplan", "opusplan: Opus to plan, Sonnet to carry it out"),
];

fn alias(m: &str) -> Option<&'static str> {
    ALIASES.iter().find(|(k, _)| *k == m).map(|(_, v)| *v)
}

/// `ModelNames.label(model, provider)`: "Default" for none, an alias with its meaning, a Claude id by name, else the id.
#[must_use]
pub fn label(model: &str, provider: &str) -> String {
    let m = kotlin::trim(model);
    if m.is_empty() {
        return "Default".to_string();
    }
    if (provider == providers::CLAUDE_CODE.id || provider.is_empty())
        && let Some(a) = alias(m)
    {
        return a.to_string();
    }
    if kotlin::lowercase(m).contains("claude") { short(m) } else { m.to_string() }
}

/// `ModelNames.shortLabel(model, provider)`: the model in a few words.
#[must_use]
pub fn short_label(model: &str, provider: &str) -> String {
    let m = kotlin::trim(model);
    if m.is_empty() {
        return "Default".to_string();
    }
    if (provider == providers::CLAUDE_CODE.id || provider.is_empty()) && alias(m).is_some() {
        return m.to_string();
    }
    if kotlin::lowercase(m).contains("claude") { short(m) } else { m.to_string() }
}

/// `ModelNames.served(served)`: the model a provider said answered, its name with the id beside it.
#[must_use]
pub fn served(served: &str) -> String {
    let n = short(served);
    if n.is_empty() || n == served { served.to_string() } else { format!("{n} \u{b7} {served}") }
}

/// `ModelNames.defaultMeans(provider)`: what "Default" means for a provider.
#[must_use]
pub fn default_means(provider: &str) -> String {
    if provider == providers::CLAUDE_CODE.id {
        "Default: whatever Claude Code itself uses for your plan (its own setting, else its default).".to_string()
    } else if provider == providers::CODEX.id {
        "Default: the model set in Codex's own configuration.".to_string()
    } else if provider == providers::ANTHROPIC.id {
        format!("Default: {} ({}).", short(anthropic_models::DEFAULT), anthropic_models::DEFAULT)
    } else {
        "Default: the server's own default model.".to_string()
    }
}

/// `ModelNames.note(provider)`: a line beside a provider's models, or none.
#[must_use]
pub fn note(provider: &str) -> Option<&'static str> {
    (provider == providers::CLAUDE_CODE.id)
        .then_some("On a Pro or Max plan, Fable may draw on usage credits rather than the plan's own limits.")
}
