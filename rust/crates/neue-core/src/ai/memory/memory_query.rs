//! `core/ai/memory/MemoryQuery.kt`: reading a memory file a part at a time, by a query, a label or a range
//! (`memory_read`), and every memory file searched (`recall` with scope memory). Each answer fits one tool result and
//! says where to read on.
//!
//! Parity lane: `ai-memory`.

use crate::ai::context_windows;
use crate::ai::long_to_double;
use crate::ai::report::session_report;
use crate::kotlin;

use super::ai_memory::{self, MemoryDoc};
use super::memory_budget;

/// `MemoryQuery.PAGE`: what one read returns at most, in characters.
pub const PAGE: i32 = 12_000;

const STOP: &[&str] = &[
    "the", "and", "for", "you", "your", "with", "that", "this", "what", "how", "are", "was", "but", "not", "can",
    "its", "it's", "from", "have", "has", "they", "them", "when", "why", "who", "which", "would", "should", "could",
    "about", "into", "out", "all", "any", "one", "our", "his", "her", "their", "there", "then", "than", "also", "just",
    "some", "more", "most", "does", "did", "will", "may", "use", "using", "want", "need", "please", "tell", "me", "my",
    "is", "to", "of", "in", "on", "or", "an", "be", "do", "if", "so", "at", "by", "as", "we", "us", "it", "no", "yes",
];

/// `MemoryQuery.terms(query)`: the words of `query` that can say what an entry is about.
#[must_use]
pub fn terms(query: &str) -> Vec<String> {
    context_windows::recall_words(query).into_iter().filter(|w| !STOP.contains(&w.as_str())).collect()
}

/// `MemoryQuery.wordAt(lower, word)`.
#[must_use]
pub fn word_at(lower: &str, word: &str) -> i32 {
    context_windows::word_at(lower, word)
}

/// `MemoryQuery.labelOf(entry)`: the label an entry begins with, its guide section when the guide knows it.
#[must_use]
pub fn label_of(entry: &str) -> Option<String> {
    let (section, _) = session_report::split(entry);
    if section != "Notes" {
        return Some(section);
    }
    let t = kotlin::trim(entry);
    let clean = t.strip_prefix("**").unwrap_or(t);
    let colon = clean.find(':')?;
    if !(1..=24).contains(&kotlin::length(&clean[..colon])) {
        return None;
    }
    let raw = &clean[..colon];
    let label = kotlin::trim(raw.strip_suffix("**").unwrap_or(raw));
    (!label.is_empty() && !label.starts_with('[') && !label.contains("http")).then(|| label.to_string())
}

/// `MemoryQuery.hasLabel(entry, label)`: whether `entry` is under `label`, the guide's section or the label as written.
#[must_use]
pub fn has_label(entry: &str, label: &str) -> bool {
    let t = kotlin::trim(label);
    let asked = t.strip_suffix(':').unwrap_or(t);
    if asked.is_empty() {
        return false;
    }
    let (s, _) = session_report::split(&format!("{asked}: x"));
    let section = if s == "Notes" { asked.to_string() } else { s };
    let own = match label_of(entry) {
        Some(own) => own,
        None if kotlin::equals_ignore_case(&section, "Notes") => "Notes".to_string(),
        None => return false,
    };
    kotlin::equals_ignore_case(&own, &section) || kotlin::equals_ignore_case(&own, asked)
}

/// `MemoryQuery.Match`: an entry a query matched, its place (from 1) and how many of the words it holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    /// Its place in the file, from 1.
    pub number: usize,
    /// The entry.
    pub entry: String,
    /// How many of the query's words it holds.
    pub found: usize,
    /// What it is ranked by.
    pub score: f64,
}

fn words_of(query: &str) -> Vec<String> {
    let t = terms(query);
    if t.is_empty() { context_windows::recall_words(query) } else { t }
}

fn count(n: usize) -> f64 {
    long_to_double(i64::try_from(n).unwrap_or(i64::MAX))
}

/// `MemoryQuery.matches(entries, query)`: the entries holding at least half the query's words, the most first.
#[must_use]
pub fn matches(entries: &[String], query: &str) -> Vec<Match> {
    let words = words_of(query);
    if words.is_empty() {
        return Vec::new();
    }
    let need = words.len().div_ceil(2);
    let mut out: Vec<Match> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let lower = kotlin::lowercase(e);
            let found = words.iter().filter(|w| word_at(&lower, w) >= 0).count();
            (found != 0 && found >= need).then(|| Match {
                number: i + 1,
                entry: e.clone(),
                found,
                score: count(found) + count(i + 1) / count(entries.len() + 1),
            })
        })
        .collect();
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out
}

fn units_of(text: &str) -> i32 {
    i32::try_from(kotlin::length(text)).unwrap_or(i32::MAX)
}

/// `MemoryQuery.read(doc, title, query, label, from, count, page)`: what `memory_read` answers for a file.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn read(
    doc: &MemoryDoc,
    title: &str,
    query: Option<&str>,
    label: Option<&str>,
    from: Option<i32>,
    count: Option<i32>,
    page: i32,
) -> String {
    let entries = &doc.entries;
    let n = entries.len();
    let head = format!(
        "{title} \u{2014} {n} {}, {} characters.",
        if n == 1 { "entry" } else { "entries" },
        memory_budget::grouped(doc.used())
    );
    if entries.is_empty() {
        return format!("{head}\n(empty)");
    }
    let start = usize::try_from(from.unwrap_or(1).max(1)).unwrap_or(1);
    let want = count.map_or(usize::MAX, |c| usize::try_from(c.max(1)).unwrap_or(1));
    let mut out = format!("{head}\n");
    let line = |out: &mut String, s: &str| {
        out.push_str(s);
        out.push('\n');
    };
    let query = query.filter(|q| !kotlin::is_blank(q));
    let label = label.filter(|l| !kotlin::is_blank(l));
    if let Some(q) = query {
        let mut all = matches(entries, q);
        if let Some(l) = label {
            all.retain(|m| has_label(&m.entry, l));
        }
        if all.is_empty() {
            let under = label.map(|l| format!(" under {l}")).unwrap_or_default();
            out.push_str(&format!(
                "No entry holds \u{201c}{}\u{201d}{under}. Try other words, a label, or a range.",
                kotlin::trim(q)
            ));
        } else {
            let picked: Vec<(usize, String)> =
                all.iter().filter(|m| m.number >= start).take(want).map(|m| (m.number, m.entry.clone())).collect();
            let shown = fit(&picked, page - units_of(&out));
            line(
                &mut out,
                &format!("Entries holding \u{201c}{}\u{201d}: {}, the best first.", kotlin::trim(q), all.len()),
            );
            for (k, e) in &shown {
                line(&mut out, &format!("[{k}] {e}"));
            }
            let more = all.iter().filter(|m| m.number >= start).count() - shown.len();
            if more > 0 {
                out.push_str(&format!("({more} more match: narrow the query, add a label, or read a range.)"));
            }
        }
    } else if let Some(l) = label {
        let under: Vec<(usize, String)> =
            entries.iter().enumerate().filter(|(_, e)| has_label(e, l)).map(|(i, e)| (i + 1, e.clone())).collect();
        if under.is_empty() {
            let mut known: Vec<(String, usize)> = Vec::new();
            for lab in entries.iter().filter_map(|e| label_of(e)) {
                match known.iter_mut().find(|(k, _)| *k == lab) {
                    Some((_, c)) => *c += 1,
                    None => known.push((lab, 1)),
                }
            }
            known.sort_by_key(|c| std::cmp::Reverse(c.1));
            let known = known.iter().take(12).map(|(k, c)| format!("{k} {c}")).collect::<Vec<_>>().join(", ");
            let here = if known.is_empty() { String::new() } else { format!(" Labels here: {known}.") };
            out.push_str(&format!("No entry is under \u{201c}{}\u{201d}.{here}", kotlin::trim(l)));
        } else {
            let after: Vec<(usize, String)> = under.iter().filter(|(k, _)| *k >= start).cloned().collect();
            let picked: Vec<(usize, String)> = after.iter().take(want).cloned().collect();
            let shown = fit(&picked, page - units_of(&out));
            let from_word = shown.first().map(|(k, _)| format!(", from [{k}]")).unwrap_or_default();
            line(&mut out, &format!("Entries under \u{201c}{}\u{201d}: {}{from_word}.", kotlin::trim(l), under.len()));
            for (k, e) in &shown {
                line(&mut out, &format!("[{k}] {e}"));
            }
            let more = after.len() - shown.len();
            if more > 0 {
                out.push_str(&format!(
                    "({more} more under it: read on with label \u{201c}{}\u{201d} from {}.)",
                    kotlin::trim(l),
                    after[shown.len()].0
                ));
            }
        }
    } else if start > n {
        out.push_str(&format!("There is no entry {start}: the file holds {n}."));
    } else {
        let last = if want == usize::MAX { n } else { n.min(start.saturating_add(want) - 1) };
        let range: Vec<(usize, String)> = (start..=last).map(|k| (k, entries[k - 1].clone())).collect();
        let shown = fit(&range, page - units_of(&out));
        let first = shown.first().map_or(0, |(k, _)| *k);
        let end = shown.last().map_or(0, |(k, _)| *k);
        line(&mut out, &format!("Entries {first}\u{2013}{end}:"));
        for (k, e) in &shown {
            line(&mut out, &format!("[{k}] {e}"));
        }
        let next = end + 1;
        if next <= n {
            out.push_str(&format!("({} more: read on from {next}.)", n - next + 1));
        }
    }
    kotlin::trim_end(&out).to_string()
}

/// As many of `items` as fit `room` characters, at least one (cut, when one alone is longer).
fn fit(items: &[(usize, String)], room: i32) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let mut used = 0i32;
    for (k, e) in items {
        let c = units_of(e) + units_of(&k.to_string()) + 4;
        if !out.is_empty() && used + c > room - 120 {
            break;
        }
        let shown = if out.is_empty() && c > room - 120 {
            format!("{} [\u{2026}]", ai_memory::take_units(e, (room - 200).max(400)))
        } else {
            e.clone()
        };
        out.push((*k, shown));
        used += c;
    }
    out
}

/// `MemoryQuery.Hit`: one entry found by [`search`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// The file it is in.
    pub path: String,
    /// Its place there, from 1.
    pub number: usize,
    /// The words around the find.
    pub excerpt: String,
    /// How many of the query's words it holds.
    pub found: usize,
}

/// `MemoryQuery.search(files, query, limit)`: the query across every memory file (path and text, in the map's order),
/// the entries holding the most of its words first, then the best ranked.
#[must_use]
pub fn search(files: &[(String, String)], query: &str, limit: usize) -> Vec<Hit> {
    let mut hits: Vec<(String, Match)> = Vec::new();
    for (path, text) in files {
        let entries = ai_memory::parse(text).entries;
        hits.extend(matches(&entries, query).into_iter().map(|m| (path.clone(), m)));
    }
    let words = words_of(query);
    hits.sort_by(|(_, a), (_, b)| b.found.cmp(&a.found).then(b.score.total_cmp(&a.score)));
    hits.into_iter()
        .take(limit)
        .map(|(path, m)| {
            let lower = kotlin::lowercase(&m.entry);
            let at = words.iter().map(|w| word_at(&lower, w)).filter(|a| *a >= 0).min().unwrap_or(0);
            let at = context_windows::place_in(&m.entry, at);
            let len = units_of(&m.entry);
            let excerpt = if len <= 400 {
                m.entry.clone()
            } else {
                let a = (at - 120).max(0);
                let units = crate::ai::units(&m.entry);
                let from = usize::try_from(a).unwrap_or(0).min(units.len());
                let to = usize::try_from((a + 400).min(len)).unwrap_or(0).max(from);
                format!(
                    "{}{}{}",
                    if a > 0 { "\u{2026}" } else { "" },
                    crate::ai::text_of(&units[from..to]),
                    if a + 400 < len { "\u{2026}" } else { "" }
                )
            };
            Hit { path, number: m.number, excerpt, found: m.found }
        })
        .collect()
}
