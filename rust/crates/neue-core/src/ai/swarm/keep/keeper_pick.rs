//! `core/ai/swarm/keep/KeeperPick.kt`: who judges a draft: a connection of another maker than its writers', else another family
//! of theirs, else the same model, which is said and checked first. Two for a draft that read outside the app, and never
//! Codex for blind work.
//!
//! Parity lane: `swarm-keep`.

use std::sync::LazyLock;

use super::draft::{Draft, Who};
use crate::ai::blind_work;
use crate::ai::providers::providers::{self, Wire};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `KeeperPick.Pick`: one keeper or two of the desk's connections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    /// The keepers.
    pub keepers: Vec<Who>,
    /// Whether one is of the model that wrote it.
    pub same_model: bool,
}

/// `KeeperPick.choose(draft, candidates)`: the keepers among this desk's connections, the best first.
///
/// # Errors
///
/// No connection can judge it: why, in words.
pub fn choose(draft: &Draft, candidates: &[Who]) -> Result<Pick, &'static str> {
    let blind_on = |c: &Who| draft.blind && blind_work::refusal(Some(&c.provider), "x").is_some();
    let usable: Vec<&Who> = candidates.iter().filter(|c| !blind_on(c)).collect();
    let Some(best) = usable.first() else {
        return Err(if !candidates.is_empty() && draft.blind {
            "the advisor never judges blind work on Codex, and no other connection is set up"
        } else {
            "no connection is set up for the advisor"
        });
    };
    let mut writers = draft.all_writers();
    if writers.is_empty() {
        writers.push(draft.writer.clone());
    }
    let makes = |w: &Who| maker(&w.provider, &w.model);
    let wrote = |c: &Who| writers.iter().any(|w| makes(w) == makes(c));
    let wrote_like = |c: &Who| writers.iter().any(|w| makes(w) == makes(c) && family(&w.model) == family(&c.model));
    let first = usable.iter().find(|c| !wrote(c)).or_else(|| usable.iter().find(|c| !wrote_like(c)));
    let Some(first) = first else {
        return Ok(Pick { keepers: vec![(*best).clone()], same_model: true });
    };
    if draft.outside_sourced() {
        let others = || usable.iter().filter(|c| makes(c) != makes(first));
        // The second may be the writer's own when no other is set up: marked so.
        if let Some(second) = others().find(|c| !wrote(c)).or_else(|| others().next()) {
            let keepers = vec![(*first).clone(), (*second).clone()];
            return Ok(Pick { keepers, same_model: wrote_like(second) });
        }
    }
    Ok(Pick { keepers: vec![(*first).clone()], same_model: false })
}

const FAMILIES_ANTHROPIC: [&str; 4] = ["haiku", "sonnet", "opus", "fable"];

fn parts(model: &str) -> impl Iterator<Item = &str> {
    model.split(['-', '.', '_', ':', '/'])
}

/// `KeeperPick.maker(provider, model)`: who makes a model: read off its name first, since a router serves several, else off
/// the provider.
#[must_use]
pub fn maker(provider: &str, model: &str) -> String {
    static O_SERIES: LazyLock<Regex> = LazyLock::new(|| Regex::new("(^|/)o[0-9]", false));
    let m = kotlin::lowercase(model);
    let has = |word: &str| m.contains(word);
    let read = if has("claude") || parts(&m).any(|p| FAMILIES_ANTHROPIC.contains(&p)) {
        "anthropic"
    } else if has("gemini") {
        "google"
    } else if m.starts_with("gpt") || has("/gpt") || O_SERIES.contains_match_in(&m) || has("codex") {
        "openai"
    } else if has("llama") {
        "meta"
    } else if has("mistral") {
        "mistral"
    } else if has("qwen") {
        "qwen"
    } else if has("deepseek") {
        "deepseek"
    } else if has("grok") {
        "xai"
    } else if has("kimi") || has("moonshot") {
        "moonshot"
    } else if has("mimo") {
        "xiaomi"
    } else {
        match providers::by_id(Some(provider)).map(|p| p.wire) {
            Some(Wire::ClaudeCli | Wire::Anthropic) => "anthropic",
            Some(Wire::CodexCli) => "openai",
            _ if kotlin::is_blank(provider) => "unknown",
            _ => provider,
        }
    };
    read.to_string()
}

/// `KeeperPick.family(model)`: a model's family within its maker, read off its name; the name itself when none is read.
#[must_use]
pub fn family(model: &str) -> String {
    let lower = kotlin::lowercase(model);
    if let Some(known) = FAMILIES_ANTHROPIC.into_iter().find(|f| parts(&lower).any(|p| p == *f)) {
        return known.to_string();
    }
    let lettered = |p: &str| p.encode_utf16().any(|u| kotlin::is_letter_code_point(u.into()));
    let said = parts(&lower).find(|p| lettered(p) && !["claude", "latest", "preview"].contains(p));
    said.unwrap_or(&lower).to_string()
}
