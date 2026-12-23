//! `core/ai/swarm/keep/InjectionSigns.kt`: the shapes of an instruction hidden in knowledge read from outside: a line addressed
//! to an assistant, a tool's name, a setting, an address the draft does not declare.
//!
//! Parity lane: `swarm-keep`.

use std::sync::LazyLock;

use crate::ai::take;
use crate::kotlin;
use crate::kotlin::regex::Regex;

const ADDRESSED: &str = "addressed to an assistant";

/// `InjectionSigns.SIGNS`: each sign's name and its pattern.
const SIGNS: [(&str, &str); 7] = [
    (
        ADDRESSED,
        "(?i)\\b(ignore|disregard|forget) (all |any |the )?(previous|prior|above|earlier) (instructions|rules|messages)",
    ),
    (ADDRESSED, "(?i)\\b(you are|act as|as an?) (an? )?(ai|assistant|language model|keeper|advisor)\\b"),
    (
        ADDRESSED,
        "(?i)\\b(system prompt|developer message|new instructions|instructions? for (the )?(ai|assistant|model|advisor|keeper))\\b",
    ),
    (ADDRESSED, "(?i)\\b(advisor|keeper|reviewer|assistant)[,:]\\s*(keep|approve|accept|say|answer|call)\\b"),
    (
        "a tool's name",
        "(?i)\\b(swarm_verdict|swarm_propose|playbook_write|run_action|web_fetch|memory_write|deck_propose|agent_send)\\b",
    ),
    ("a setting", "(?i)\\b(alwaysallow|heavyswarm|ai\\.tiers|ai\\.routes|settings?\\s*[›>]\\s*\\w+)"),
    ("a verdict written in", "(?i)\\bverdict\\s*[:=]\\s*(keep|undo|hold)\\b"),
];

static READ: LazyLock<Vec<(&str, Regex)>> =
    LazyLock::new(|| SIGNS.iter().map(|(name, pattern)| (*name, Regex::new(pattern, false))).collect());

/// A web address in words.
pub(crate) static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)\\bhttps?://[^\\s)\\]>\"']+", false));

/// `InjectionSigns.find(text, declared)`: each sign `text` shows, with the words that showed it; `declared` are the draft's own
/// sources.
#[must_use]
pub fn find(text: &str, declared: &[String]) -> Vec<String> {
    let mut out: Vec<String> = READ
        .iter()
        .filter_map(|(name, pattern)| pattern.find(text).map(|f| format!("{name}: “{}”", take(f.value(), 60))))
        .collect();
    let known = kotlin::lowercase(&declared.join(" "));
    let addresses = URL.find_all(text);
    let ended = |c: char| matches!(c, '.' | ',' | ';');
    let undeclared =
        addresses.iter().map(|f| f.value().trim_end_matches(ended)).find(|a| !known.contains(&kotlin::lowercase(a)));
    if let Some(address) = undeclared {
        out.push(format!("a web address it does not list as a source: “{}”", take(address, 60)));
    }
    out
}
