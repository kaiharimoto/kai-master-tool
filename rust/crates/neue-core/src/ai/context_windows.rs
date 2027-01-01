//! `core/ai/ContextWindows.kt`: how many tokens a model can read at once, read off its name ([`of`]), a number of
//! tokens as people read it ([`words`]), and what fills a conversation's window part by part (`ContextBreakdown`).
//!
//! The providers and model families it names are Kotlin's own fixed list. `Recall`, in the same file, is the `recall`
//! tool's search ([`recall_words`], [`word_at`], [`recall`]): its words are split on Java's `\p{L}` and `\p{N}`.
//!
//! Parity lanes: `ai-windows`, `ai-memory` (`Recall`).

use std::sync::LazyLock;

use crate::kotlin::{self, regex::Regex};

use super::chat::{AiSession, Part, Role};
use super::compaction;
use super::memory::memory_budget;
use super::operator_words;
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

/// What is said in place of "48k of 32k tokens" where a model is sent more than its window holds. None where it all fits, where the two
/// would be one figure, or where the window is not known.
#[must_use]
pub fn over(name: &str, window: i64, used: i64, measured: bool) -> Option<String> {
    let about = if measured { "" } else { "about " };
    let (told, reads) = (words(used), words(window));
    (window > 0 && used > window && told != reads)
        .then(|| format!("{name} is told {about}{told} tokens, and this model can read {reads} at once."))
}

/// What is said where a model whose window is `window` tokens, as the person gave it, is told `told` of them before a word of theirs: how
/// much of that it can read, and what to do. None where it reads all of it, or where either is not known.
#[must_use]
pub fn too_small(name: &str, window: i32, told: i64) -> Option<String> {
    if window <= 0 || told <= i64::from(window) {
        return None;
    }
    let share = f64::from(window) / super::long_to_double(told);
    let parts = [
        (0.25, "about a quarter"),
        (1.0 / 3.0, "about a third"),
        (0.5, "about half"),
        (2.0 / 3.0, "about two thirds"),
        (0.75, "about three quarters"),
    ];
    let near = |part: f64| (part - share).abs();
    let words = if share < 0.2 {
        "a small part"
    } else if share > 0.85 {
        "most"
    } else {
        parts.iter().min_by(|a, b| near(a.0).total_cmp(&near(b.0))).map_or("most", |(_, words)| *words)
    };
    Some(format!(
        "This model can read {words} of what {name} is told here, so it may miss things. Choose another, or give it a larger window where you run it, and write that here too."
    ))
}

static NOT_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]+", false));

/// `Recall.words(query)`: the query lowercased, split on runs of what is no letter or number (code points, as Java's
/// `\p{L}` and `\p{N}` read them), each of two units or more, once.
#[must_use]
pub fn recall_words(query: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in NOT_WORD.split(&kotlin::lowercase(query)) {
        if kotlin::length(&w) >= 2 && !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// `Recall.wordAt(lower, word)`: where `word` first stands in `lower` as a word of its own, no letter or digit (a
/// UTF-16 unit, as `Char.isLetterOrDigit` reads one) either side, in units; -1 when it does not.
#[must_use]
pub fn word_at(lower: &str, word: &str) -> i32 {
    let text: Vec<u16> = super::units(lower);
    let w: Vec<u16> = super::units(word);
    let mut from = 0usize;
    loop {
        // `indexOf(word, from)`: an empty word stands where the search starts.
        let at = if w.is_empty() {
            (from <= text.len()).then_some(from)
        } else {
            text.get(from..).and_then(|rest| rest.windows(w.len()).position(|x| x == w.as_slice()).map(|p| p + from))
        };
        let Some(at) = at else { return -1 };
        let end = at + w.len();
        let before = at == 0 || !kotlin::is_letter_or_digit(text[at - 1]);
        let after = end == text.len() || !kotlin::is_letter_or_digit(text[end]);
        if before && after {
            return i32::try_from(at).unwrap_or(i32::MAX);
        }
        from = at + 1;
    }
}

/// `Recall.Hit`: a turn that holds the words, where and who said it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The conversation's id.
    pub session: String,
    /// Its title.
    pub title: String,
    /// When the turn was added.
    pub at: i64,
    /// Who said the words.
    pub who: Role,
    /// The words around the find.
    pub excerpt: String,
    /// How many of the query's words it holds.
    pub score: i32,
    /// Whose words these are where they stand in the person's place and are not theirs ([`super::chat::ChatTurn::by`]), else empty.
    pub by: String,
}

impl Hit {
    /// `speaker`: who said it, as Ai is told. Never the person for words another put in their place (a cue, a schedule,
    /// Claude's).
    #[must_use]
    pub fn speaker(&self) -> &'static str {
        match (self.by.as_str(), self.who) {
            (operator_words::BY, _) => "Claude",
            ("", Role::User) => "the person",
            ("", _) => "you",
            _ => "the app",
        }
    }
}

/// `Recall.placeIn(text, at)`: where the place `at` of `text` in lower case is in `text` itself. A letter may be longer in
/// lower case (`İ` is two units there), and all after it stands further on.
#[must_use]
pub fn place_in(text: &str, at: i32) -> i32 {
    let (mut lower, mut place) = (0, 0);
    for c in text.chars() {
        let low: i32 = c.to_lowercase().map(|l| if l.len_utf16() == 2 { 2 } else { 1 }).sum();
        lower += low;
        if lower > at {
            // The second half of a letter beyond the first plane is a place of its own.
            return if c.len_utf16() == 2 && low == 2 && lower == at + 1 { place + 1 } else { place };
        }
        place += if c.len_utf16() == 2 { 2 } else { 1 };
    }
    place
}

/// `Recall.search(sessions, query, limit)`: the conversations' own past searched, the turns holding the most of the
/// query's words first, then the newest.
#[must_use]
pub fn recall(sessions: &[AiSession], query: &str, limit: usize) -> Vec<Hit> {
    let words = recall_words(query);
    if words.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<Hit> = Vec::new();
    for s in sessions {
        for t in &s.turns {
            let mine = t.person_words();
            let mut texts: Vec<(String, Role)> = Vec::new();
            for p in &t.parts {
                match p {
                    Part::Text(text) => {
                        let words = super::queued::of(p).map_or_else(|| text.text.clone(), str::to_string);
                        texts.push((words, if t.role == Role::User { Role::User } else { t.role }));
                    }
                    Part::ToolResult(r) => texts.push((r.content.clone(), Role::Assistant)),
                    _ => {}
                }
            }
            for r in t.tool_results() {
                texts.extend(r.queued.iter().map(|q| (q.clone(), Role::User)));
            }
            for (text, who) in texts {
                let lower = kotlin::lowercase(&text);
                let at: Vec<i32> = words.iter().map(|w| word_at(&lower, w)).collect();
                let found = i32::try_from(at.iter().filter(|a| **a >= 0).count()).unwrap_or(i32::MAX);
                if found == 0 || found < (i32::try_from(words.len()).unwrap_or(i32::MAX) + 1) / 2 {
                    continue;
                }
                let first = place_in(&text, at.iter().copied().filter(|a| *a >= 0).min().unwrap_or(0));
                let units = super::units(&text);
                let start = usize::try_from((first - 100).max(0)).unwrap_or(0);
                let end = usize::try_from(first + 260).unwrap_or(0).min(units.len());
                let excerpt = super::text_of(&units[start..end]).replace('\n', " ");
                let by = if who != Role::User || mine.contains(&text) {
                    String::new()
                } else if operator_words::is_led(&text) {
                    operator_words::BY.to_string()
                } else {
                    t.by.clone()
                };
                hits.push(Hit {
                    session: s.id.clone(),
                    title: s.title.clone(),
                    at: t.at,
                    who: if mine.contains(&text) { Role::User } else { who },
                    excerpt: kotlin::trim(&excerpt).to_string(),
                    score: found,
                    by,
                });
            }
        }
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then(b.at.cmp(&a.at)));
    hits.truncate(limit);
    hits
}
