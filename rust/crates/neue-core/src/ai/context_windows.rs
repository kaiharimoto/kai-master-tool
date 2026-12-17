//! `core/ai/ContextWindows.kt`: how many tokens a model can read at once, read off its name ([`of`]), a number of
//! tokens as people read it ([`words`]), and what fills a conversation's window part by part (`ContextBreakdown`).
//!
//! The providers and model families it names are Kotlin's own fixed list. `Recall`, in the same file, is the `recall`
//! tool's search and is R6.1b's: its words are split on Java's `\p{L}` and `\p{N}`, which need Unicode tables the port
//! does not hold yet.
//!
//! Parity lane: `ai-windows`.

use crate::kotlin;

use super::chat::{AiSession, Part};
use super::compaction;
use super::memory::memory_budget;
use super::tool_spec::ToolSpec;
use super::{double_to_long, long_to_double};

/// `ContextWindows.of(provider, model, local)`.
#[must_use]
pub fn of(provider: &str, model: &str, local: bool) -> i32 {
    let m = kotlin::lowercase(model);
    let has = |w: &str| m.contains(w);
    let starts = |w: &str| m.starts_with(w);
    if has("[1m]") || m.ends_with("-1m") || has("1m-context") {
        1_000_000
    } else if provider == "anthropic" || provider == "claude-code" || starts("claude") {
        200_000
    } else if starts("gemini") || provider == "gemini" || starts("gpt-4.1") {
        1_000_000
    } else if starts("gpt-5") {
        400_000
    } else if starts("o3") || starts("o4") {
        200_000
    } else if starts("gpt-4o") || starts("chatgpt-4o") {
        128_000
    } else if provider == "codex" {
        400_000
    } else if has("deepseek") {
        128_000
    } else if has("grok-4") {
        256_000
    } else if has("llama-4") {
        1_000_000
    } else if has("kimi") || has("moonshot") || has("mistral") || has("codestral") {
        128_000
    } else if has("qwen") {
        if local { 32_000 } else { 128_000 }
    } else if local {
        32_000
    } else {
        128_000
    }
}

/// `ContextWindows.words(tokens)`: a number of tokens as people read it, 950, 31k, 1.2M.
#[must_use]
pub fn words(tokens: i64) -> String {
    if tokens < 1_000 {
        tokens.to_string()
    } else if tokens < 10_000 {
        format!("{}.{}k", tokens / 1_000, (tokens % 1_000) / 100)
    } else if tokens < 1_000_000 {
        format!("{}k", tokens.wrapping_add(500) / 1_000)
    } else {
        format!("{}.{}M", tokens / 1_000_000, (tokens % 1_000_000) / 100_000).replace(".0M", "M")
    }
}

/// `ContextBreakdown.Slice`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slice {
    /// What it is.
    pub label: &'static str,
    /// Its tokens.
    pub tokens: i64,
}

/// Where `what` first stands in `text` at or after `from`, in UTF-16 units.
fn index_of(text: &[u16], what: &str, from: usize) -> Option<usize> {
    let what: Vec<u16> = what.encode_utf16().collect();
    (from..=text.len().saturating_sub(what.len())).find(|&i| text.get(i..i + what.len()) == Some(&what[..]))
}

fn wrapped(x: usize) -> i32 {
    i32::try_from(x).unwrap_or(i32::MAX)
}

/// `ContextBreakdown.of(session, tools, measured)`: the instructions split into the voice, the rules primer, the
/// memory and the skills; then the tools, what the app showed, the conversation, the tools' results and the pictures;
/// scaled to what the provider last measured when it has.
#[must_use]
pub fn breakdown(session: &AiSession, tools: &[ToolSpec], measured: i64) -> Vec<Slice> {
    let system: Vec<u16> = session.system.encode_utf16().collect();
    let section = |start: &str, ends: &[&str]| -> i32 {
        let Some(a) = index_of(&system, start, 0) else { return 0 };
        let from = a + start.encode_utf16().count();
        let b = ends.iter().filter_map(|e| index_of(&system, e, from)).filter(|i| *i > a).min().unwrap_or(system.len());
        wrapped(b - a)
    };
    let rules = section("## The rules of the game", &["\n## Memory", "\n## Skills"]);
    let memory = section("## Memory", &["\n## Skills", "\n## This conversation"]);
    let skills = section("## Skills", &["\n## This conversation"]);
    let voice = wrapped(system.len()).wrapping_sub(rules).wrapping_sub(memory).wrapping_sub(skills).max(0);
    let (mut said, mut results, mut pictures, mut context, mut shown) = (0i32, 0i32, 0i32, 0i32, 0i32);
    for t in session.sent() {
        for p in &t.parts {
            match p {
                Part::Text(_) | Part::ToolUse(_) | Part::Opaque(_) => said = said.wrapping_add(compaction::size_of(p)),
                Part::ToolResult(_) => results = results.wrapping_add(compaction::size_of(p)),
                Part::Image(_) => pictures = pictures.wrapping_add(compaction::size_of(p)),
                Part::Context(c) => {
                    let mem = wrapped(memory_budget::tagged_chars(&c.text));
                    shown = shown.wrapping_add(mem);
                    context = context.wrapping_add(compaction::size_of(p).wrapping_sub(mem));
                }
                Part::Activity(_) | Part::Reasoning(_) => {}
            }
        }
    }
    let raw: Vec<Slice> = [
        ("Voice and instructions", voice),
        ("Rules of the game", rules),
        ("Memory", memory.wrapping_add(shown)),
        ("Skills", skills),
        ("Tools", compaction::tool_chars(tools)),
        ("What the app showed", context),
        ("The conversation", said),
        ("Tools' results", results),
        ("Pictures", pictures),
    ]
    .into_iter()
    .map(|(label, chars)| Slice { label, tokens: i64::from(chars) / i64::from(compaction::CHARS_PER_TOKEN) })
    .collect();
    let estimated = raw.iter().fold(0i64, |sum, s| sum.wrapping_add(s.tokens));
    let kept = raw.into_iter().filter(|s| s.tokens > 0);
    // The provider's count is the truth; the estimate only says how it divides.
    if measured <= 0 || estimated <= 0 {
        return kept.collect();
    }
    let scale = long_to_double(measured) / long_to_double(estimated);
    kept.map(|s| Slice { tokens: double_to_long(long_to_double(s.tokens) * scale), ..s }).collect()
}

/// `ContextBreakdown.total(session, tools)`: the whole, measured when it was, estimated when not.
#[must_use]
pub fn total(session: &AiSession, tools: &[ToolSpec]) -> i64 {
    if session.context > 0 {
        session.context
    } else {
        i64::from(compaction::estimate(&session.system, &session.sent(), tools))
    }
}
