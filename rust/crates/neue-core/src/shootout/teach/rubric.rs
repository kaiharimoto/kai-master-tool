//! `core/shootout/teach/Rubric.kt`: how this person judges this matchup, in words, kept as markdown entries; and the
//! notes that keep coming back.

use crate::ai::memory::ai_memory::{self, MemoryDoc, MemoryWrite};
use crate::kotlin;
use crate::shootout::fnv_name;
use crate::shootout::store::shootout_log::TrialNote;

/// `LIMIT`: the whole rubric, in characters.
pub const LIMIT: i32 = 6_000;
/// `ENTRY`: one entry.
pub const ENTRY: i32 = 600;
/// `FILE_SLACK_MS`: how much later than its file's time a rubric is taken to have changed.
pub const FILE_SLACK_MS: i64 = 2_000;

/// `title(deck, opponent)`.
#[must_use]
pub fn title(deck: &str, opponent: Option<&str>) -> String {
    match opponent {
        Some(o) => format!("Rubric: {deck} against {o}"),
        None => format!("Rubric: {deck} on its own"),
    }
}

/// `read(text, deck, opponent)`: a blank one under its title when there is none.
#[must_use]
pub fn read(text: Option<&str>, deck: &str, opponent: Option<&str>) -> MemoryDoc {
    match text.filter(|t| !kotlin::is_blank(t)) {
        Some(t) => ai_memory::parse(t),
        None => MemoryDoc::blank(&title(deck, opponent)),
    }
}

/// `add(doc, entry)`.
#[must_use]
pub fn add(doc: &MemoryDoc, entry: &str) -> MemoryWrite {
    ai_memory::add(doc, entry, LIMIT, ENTRY)
}

/// `replace(doc, old, entry)`.
#[must_use]
pub fn replace(doc: &MemoryDoc, old: &str, entry: &str) -> MemoryWrite {
    ai_memory::replace(doc, old, entry, LIMIT, ENTRY)
}

/// `remove(doc, old)`.
#[must_use]
pub fn remove(doc: &MemoryDoc, old: &str) -> MemoryWrite {
    ai_memory::remove(doc, old)
}

fn entries(text: Option<&str>) -> Vec<String> {
    text.map(|t| ai_memory::parse(t).entries).unwrap_or_default()
}

/// `hash(text)`: a short stable name for what a rubric says; none when there is none yet.
#[must_use]
pub fn hash(text: Option<&str>) -> Option<String> {
    let entries = entries(text);
    (!entries.is_empty()).then(|| fnv_name(&entries.join("\n")))
}

/// `before(rubricAt, answeredAt)`: a rubric changed since may come from the hand's own notes; a time not known hands
/// none.
#[must_use]
pub fn before(rubric_at: Option<i64>, answered_at: i64) -> bool {
    rubric_at.is_some_and(|at| at < answered_at)
}

/// `fileTime(modified)`: when a rubric read from disk last changed, a little late rather than early.
#[must_use]
pub fn file_time(modified: i64) -> Option<i64> {
    (modified > 0).then(|| modified.wrapping_add(FILE_SLACK_MS))
}

/// `forPrompt(text)`.
#[must_use]
pub fn for_prompt(text: Option<&str>) -> String {
    let entries = entries(text);
    if entries.is_empty() {
        return "(No rubric yet: judge from the examples and the cards.)".to_string();
    }
    let lines: Vec<String> = entries.iter().map(|e| format!("- {e}")).collect();
    lines.join("\n")
}

/// `RubricNotes.Theme`: a word that keeps coming back, and the notes behind it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Theme {
    /// The word.
    pub word: String,
    /// One note a trial.
    pub notes: Vec<TrialNote>,
}

/// `RubricNotes.recurring(notes, min, max)`: a word in the notes of at least `min` trials, the most first; one whose
/// notes another already holds is left out. Kotlin's defaults are 3 and 5.
#[must_use]
pub fn recurring(notes: &[TrialNote], min: usize, max: usize) -> Vec<Theme> {
    let mut themes: Vec<Theme> = Vec::new();
    for note in notes {
        for word in words(&note.text) {
            let at = themes.iter().position(|t| t.word == word).unwrap_or_else(|| {
                themes.push(Theme { word, notes: Vec::new() });
                themes.len() - 1
            });
            if !themes[at].notes.iter().any(|n| n.trial == note.trial) {
                themes[at].notes.push(note.clone());
            }
        }
    }
    themes.retain(|t| t.notes.len() >= min);
    themes.sort_by(|a, b| b.notes.len().cmp(&a.notes.len()).then_with(|| kotlin::compare(&a.word, &b.word)));
    let mut out: Vec<Theme> = Vec::new();
    for theme in themes {
        let held = |o: &Theme| theme.notes.iter().all(|n| o.notes.iter().any(|kept| kept.trial == n.trial));
        if out.iter().any(held) {
            continue;
        }
        out.push(theme);
        if out.len() == max {
            break;
        }
    }
    out
}

/// `RubricNotes.words(text)`: four letters or more, lower case, not one of the common ones, each once.
#[must_use]
pub fn words(text: &str) -> Vec<String> {
    let lower = kotlin::lowercase(text);
    let joins = |c: char| {
        let point = u32::from(c);
        kotlin::is_letter_code_point(point) || kotlin::is_number_code_point(point)
    };
    let mut out: Vec<String> = Vec::new();
    for word in lower.split(|c: char| !joins(c)) {
        if kotlin::length(word) >= 4 && !COMMON.contains(&word) && !out.iter().any(|w| w == word) {
            out.push(word.to_string());
        }
    }
    out
}

const COMMON: [&str; 53] = [
    "this", "that", "with", "they", "them", "their", "there", "then", "than", "have", "only", "when", "what", "will",
    "would", "could", "should", "into", "from", "your", "just", "hand", "hands", "wins", "win", "lose", "loses",
    "card", "cards", "game", "turn", "does", "doesn", "unless", "because", "even", "more", "less", "much", "very",
    "still", "also", "some", "were", "been", "being", "here", "make", "makes", "going", "first", "second", "opponent",
];
