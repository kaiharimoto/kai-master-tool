//! `core/ai/memory/MemoryBudget.kt`: what of a memory file goes in front of the model. The files keep everything; the
//! prompt gets a budget of them, a share of the model's window ([`chars`]), and a larger file gives its most relevant
//! entries ([`pick`]) and a line saying how many more there are and how to read them ([`index_line`]). And the marks:
//! a memory file put in a context block ([`tagged`]), and how many of a text's characters are such blocks
//! ([`tagged_chars`]), in UTF-16 units.
//!
//! Parity lanes: `ai-windows` (the marks), `ai-memory`.

use crate::ai::compaction::CHARS_PER_TOKEN;
use crate::ai::report::session_report;
use crate::ai::{double_to_long, long_to_double};
use crate::everywhere::ln;
use crate::kotlin;

use super::ai_memory::MemoryKind;
use super::memory_query;

const OPEN: &str = "<memory file=\"";
const CLOSE: &str = "</memory>";

/// `MemoryBudget.tagged(file, body)`: `body` marked as memory from `file`.
#[must_use]
pub fn tagged(file: &str, body: &str) -> String {
    format!("{OPEN}{file}\">\n{}\n{CLOSE}", kotlin::trim(body))
}

/// `MemoryBudget.taggedChars(text)`: how many of `text`'s characters are memory blocks; an unclosed one runs to the end.
#[must_use]
pub fn tagged_chars(text: &str) -> usize {
    let units: Vec<u16> = text.encode_utf16().collect();
    let open: Vec<u16> = OPEN.encode_utf16().collect();
    let close: Vec<u16> = CLOSE.encode_utf16().collect();
    let index_of = |what: &[u16], from: usize| -> Option<usize> {
        (from..=units.len().saturating_sub(what.len())).find(|&i| units.get(i..i + what.len()) == Some(what))
    };
    let mut at = index_of(&open, 0);
    let mut sum = 0;
    while let Some(a) = at {
        let Some(end) = index_of(&close, a) else { return sum + (units.len() - a) };
        sum += end + close.len() - a;
        at = index_of(&open, end);
    }
    sum
}

/// `MemoryBudget.Room`: a kind's room, a share of the window, at least a floor and at most a ceiling.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// The share of the window, in characters.
    pub share: f64,
    /// The fewest characters.
    pub floor: i32,
    /// The most.
    pub ceiling: i32,
}

/// `MemoryBudget.DEFAULT_WINDOW`: when no window is known, a 128k model's.
pub const DEFAULT_WINDOW: i32 = 128_000;

/// `MemoryBudget.room(kind)`.
#[must_use]
pub fn room(kind: MemoryKind) -> Room {
    match kind {
        MemoryKind::User => Room { share: 0.0, floor: kind.limit(), ceiling: kind.limit() },
        MemoryKind::Agent => Room { share: 0.025, floor: 2_000, ceiling: 40_000 },
        MemoryKind::Deck => Room { share: 0.03, floor: 4_000, ceiling: 60_000 },
        MemoryKind::Web => Room { share: 0.04, floor: 6_000, ceiling: 80_000 },
        MemoryKind::Guide => Room { share: 0.10, floor: 12_000, ceiling: 200_000 },
    }
}

/// `MemoryBudget.chars(kind, windowTokens)`: a kind's budget in characters for a model that reads that many tokens.
#[must_use]
pub fn chars(kind: MemoryKind, window_tokens: i32) -> i32 {
    let r = room(kind);
    let window = if window_tokens > 0 { window_tokens } else { DEFAULT_WINDOW };
    let tokens = i64::from(window) * i64::from(CHARS_PER_TOKEN);
    let share = double_to_long(long_to_double(tokens) * r.share);
    i32::try_from(share.clamp(i64::from(r.floor), i64::from(r.ceiling))).unwrap_or(i32::MAX)
}

/// `MemoryBudget.Focus`: what the moment is about, the person's latest words and the names in scope.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Focus {
    /// The person's latest words.
    pub query: String,
    /// The open deck's and the web's names.
    pub names: Vec<String>,
}

/// `MemoryBudget.Shown`: what was picked from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The entries shown, in the file's order.
    pub entries: Vec<String>,
    /// Each shown entry's place in the file, from 0.
    pub indices: Vec<usize>,
    /// How many entries the file holds.
    pub total: usize,
    /// The characters the shown entries cost.
    pub shown_chars: i32,
    /// The characters every entry costs.
    pub total_chars: i32,
    /// The index line, when entries were left out.
    pub index: Option<String>,
}

impl Shown {
    /// `complete`: the whole file shown.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.index.is_none()
    }

    /// `lines()`: the entries as `- ` lines, the index line last.
    #[must_use]
    pub fn lines(&self) -> String {
        let mut out: Vec<String> = self.entries.iter().map(|e| format!("- {e}")).collect();
        out.extend(self.index.clone());
        out.join("\n")
    }
}

fn cost(entry: &str) -> i32 {
    i32::try_from(kotlin::length(entry)).unwrap_or(i32::MAX).wrapping_add(3)
}

const INDEX_ROOM: i32 = 400;
const MIN_ENTRY: i32 = 24;

/// `MemoryBudget.pick(entries, budget, focus, kind, scope)`: `entries` within `budget` characters, the most relevant
/// first chosen, shown in the file's order.
#[must_use]
pub fn pick(entries: &[String], budget: i32, focus: &Focus, kind: MemoryKind, scope: &str) -> Shown {
    let total_chars = entries.iter().map(|e| cost(e)).fold(0, i32::wrapping_add);
    if total_chars <= budget {
        return Shown {
            entries: entries.to_vec(),
            indices: (0..entries.len()).collect(),
            total: entries.len(),
            shown_chars: total_chars,
            total_chars,
            index: None,
        };
    }
    let scores = scores(entries, focus, kind);
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]).then(b.cmp(a)));
    let mut chosen = vec![false; entries.len()];
    let mut used = 0i32;
    let room = (budget - INDEX_ROOM).max(budget / 2);
    for i in order {
        let c = cost(&entries[i]);
        if used + c > room {
            continue;
        }
        chosen[i] = true;
        used += c;
        if room - used < MIN_ENTRY {
            break;
        }
    }
    let indices: Vec<usize> = (0..entries.len()).filter(|i| chosen[*i]).collect();
    let left: Vec<String> = (0..entries.len()).filter(|i| !chosen[*i]).map(|i| entries[i].clone()).collect();
    let index = index_line(&left, entries.len(), kind, scope);
    Shown {
        entries: indices.iter().map(|i| entries[*i].clone()).collect(),
        indices,
        total: entries.len(),
        shown_chars: used,
        total_chars,
        index: Some(index),
    }
}

/// `MemoryBudget.scores(entries, focus, kind)`: each entry's relevance, the latest words it holds (rarer words count
/// more), the scope's names, its label's place in the guide's reading order, and how recent it is.
#[must_use]
pub fn scores(entries: &[String], focus: &Focus, kind: MemoryKind) -> Vec<f64> {
    let n = entries.len();
    let size = long_to_double(i64::try_from(n).unwrap_or(i64::MAX));
    let lower: Vec<String> = entries.iter().map(|e| kotlin::lowercase(e)).collect();
    let weight: Vec<(String, f64)> = memory_query::terms(&focus.query)
        .into_iter()
        .map(|w| {
            let df = lower.iter().filter(|l| memory_query::word_at(l, &w) >= 0).count();
            let idf = if df == 0 { 0.0 } else { ln((size + 1.0) / long_to_double(i64::try_from(df).unwrap_or(1))) };
            (w, idf)
        })
        .filter(|(_, idf)| *idf > 0.0)
        .collect();
    let mut names: Vec<String> = Vec::new();
    for name in &focus.names {
        let n = kotlin::trim(&kotlin::lowercase(name)).to_string();
        if kotlin::length(&n) >= 2 && !names.contains(&n) {
            names.push(n);
        }
    }
    (0..n)
        .map(|i| {
            let e = &lower[i];
            let mut s = 0.0;
            for (w, idf) in &weight {
                if memory_query::word_at(e, w) >= 0 {
                    s += 4.0 * idf;
                }
            }
            for name in &names {
                if e.starts_with(&format!("[{name}]")) || e.contains(name.as_str()) {
                    s += 6.0;
                }
            }
            if kind == MemoryKind::Guide {
                s += label_weight(&entries[i]);
            }
            let place = long_to_double(i64::try_from(i).unwrap_or(0)) + 1.0;
            s + place / size
        })
        .collect()
}

const LABELS: &[(&str, f64)] = &[
    ("Goals", 5.0),
    ("Game plan", 5.0),
    ("Lines", 4.0),
    ("Card roles", 3.5),
    ("Weak points", 3.5),
    ("Connections", 2.5),
    ("Side deck", 2.5),
    ("Matchups", 3.0),
    ("Insights", 2.5),
    ("Open questions", 1.5),
    ("Notes", 1.0),
    ("Sources", 0.0),
];

fn label_weight(entry: &str) -> f64 {
    let (section, _) = session_report::split(entry);
    LABELS.iter().find(|(l, _)| *l == section).map_or(1.0, |(_, w)| *w)
}

/// `MemoryBudget.indexLine(left, total, kind, scope)`: the line that stands for the entries left out.
#[must_use]
pub fn index_line(left: &[String], total: usize, kind: MemoryKind, scope: &str) -> String {
    let chars = left.iter().map(|e| i32::try_from(kotlin::length(e)).unwrap_or(i32::MAX)).fold(0, i32::wrapping_add);
    let mut counts: Vec<(String, usize)> = Vec::new();
    for e in left {
        let label = memory_query::label_of(e).unwrap_or_else(|| "unlabelled".to_string());
        match counts.iter_mut().find(|(k, _)| *k == label) {
            Some((_, n)) => *n += 1,
            None => counts.push((label, 1)),
        }
    }
    // `sortedByDescending`: stable, so labels of one count keep the order first met.
    counts.sort_by_key(|c| std::cmp::Reverse(c.1));
    let labels = counts.iter().take(8).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ");
    let what = match kind {
        MemoryKind::Guide => "the deck's guide",
        MemoryKind::Web => "the web's notes",
        MemoryKind::Deck => "the deck's notes",
        MemoryKind::Agent => "your notes",
        MemoryKind::User => "the profile",
    };
    let by = if labels.is_empty() { String::new() } else { format!("; by label: {labels}") };
    format!(
        "({INDEX_MARK} {} more of {total} entries in {what} are not shown here, {} characters{by}. Read them with memory_read scope {scope} \u{2014} a query, a label, or from and count \u{2014} or recall scope memory.)",
        left.len(),
        grouped(chars)
    )
}

/// `MemoryBudget.INDEX_MARK`: what every index line begins with.
pub const INDEX_MARK: &str = "Memory index:";

/// `MemoryBudget.grouped(n)` and `GuideBudget.grouped(n)`: 20000 as "20,000", the digits in threes from the end, a
/// minus sign counted among them as Kotlin's reversal counts it.
#[must_use]
pub fn grouped(n: i32) -> String {
    grouped_long(i64::from(n))
}

/// `GuideBudget.grouped(n)`: in threes, the sign before them (B50).
pub(crate) fn grouped_long(n: i64) -> String {
    let reversed: Vec<char> = n.unsigned_abs().to_string().chars().rev().collect();
    let joined = reversed.chunks(3).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(",");
    let sign = if n < 0 { "-" } else { "" };
    format!("{sign}{}", joined.chars().rev().collect::<String>())
}
