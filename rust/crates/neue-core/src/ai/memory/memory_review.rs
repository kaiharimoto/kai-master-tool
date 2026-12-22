//! `core/ai/memory/MemoryReview.kt`: what Ai learned, for the person to keep or undo. The memory files before and
//! after, entry by entry; a skill Ai wrote is compared line by line, its description first.
//!
//! Borrowed from `core/ai/skills/Skills.kt`: how a skill's file is read ([`crate::ai::skills::skills`]).
//!
//! Parity lane: `ai-memory`.

use std::collections::HashSet;

use crate::ai::skills::skills;
use crate::kotlin;

use super::ai_memory::{self, MemoryDoc};

/// `MemoryChange`: what changed in one memory file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryChange {
    /// The file.
    pub path: String,
    /// The entries added.
    pub added: Vec<String>,
    /// The entries gone.
    pub removed: Vec<String>,
}

impl MemoryChange {
    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }
}

/// `MemoryReview.diff(before, after)`: each file's entries added and gone, the files in their paths' order.
#[must_use]
pub fn diff(before: &[(String, Option<String>)], after: &[(String, Option<String>)]) -> Vec<MemoryChange> {
    let mut paths: Vec<&String> = Vec::new();
    for (p, _) in before.iter().chain(after) {
        if !paths.contains(&p) {
            paths.push(p);
        }
    }
    paths.sort_by(|a, b| kotlin::compare(a, b));
    let get = |m: &[(String, Option<String>)], p: &str| {
        // `Map.get`: a path given twice keeps its last text, as a map built from pairs does.
        m.iter().rev().find(|(k, _)| k == p).and_then(|(_, v)| v.clone())
    };
    paths
        .into_iter()
        .map(|path| {
            let was = lines(path, get(before, path).as_deref());
            let now = lines(path, get(after, path).as_deref());
            let was_set: HashSet<&String> = was.iter().collect();
            let now_set: HashSet<&String> = now.iter().collect();
            MemoryChange {
                path: path.clone(),
                added: now.iter().filter(|e| !was_set.contains(e)).cloned().collect(),
                removed: was.iter().filter(|e| !now_set.contains(e)).cloned().collect(),
            }
        })
        .filter(|c| !c.is_empty())
        .collect()
}

/// `MemoryReview.revert(text, change)`: `text` with `change` taken back, entry by entry.
#[must_use]
pub fn revert(text: Option<&str>, change: &MemoryChange) -> Option<String> {
    apply(
        text,
        &MemoryChange { path: change.path.clone(), added: change.removed.clone(), removed: change.added.clone() },
    )
}

/// `MemoryReview.apply(text, change)`: `text` with `change` made; none when nothing is left.
#[must_use]
pub fn apply(text: Option<&str>, change: &MemoryChange) -> Option<String> {
    let doc = text.map(ai_memory::parse).unwrap_or_default();
    let removed: HashSet<&String> = change.removed.iter().collect();
    let kept: Vec<String> = doc.entries.iter().filter(|e| !removed.contains(e)).cloned().collect();
    let mut kept_set: HashSet<String> = kept.iter().cloned().collect();
    let added: Vec<String> = change.added.iter().filter(|e| kept_set.insert((*e).clone())).cloned().collect();
    let next = MemoryDoc { preamble: doc.preamble, entries: kept.into_iter().chain(added).collect() };
    if next.preamble.iter().all(|l| kotlin::is_blank(l)) && next.entries.is_empty() {
        None
    } else {
        Some(next.render())
    }
}

/// `MemoryReview.merge(base, theirs, mine)`: the person's own change made on what is on disk now; both sides' entries
/// stay, and the person's preamble wins.
#[must_use]
pub fn merge(base: Option<&str>, theirs: Option<&str>, mine: &str) -> String {
    if theirs == base {
        return mine.to_string();
    }
    let f = "f".to_string();
    let Some(change) =
        diff(&[(f.clone(), base.map(str::to_string))], &[(f, Some(mine.to_string()))]).into_iter().next()
    else {
        return theirs.unwrap_or(mine).to_string();
    };
    let Some(merged) = apply(theirs, &change) else { return mine.to_string() };
    let preamble = ai_memory::parse(mine).preamble;
    MemoryDoc { preamble, entries: ai_memory::parse(&merged).entries }.render()
}

/// `MemoryReview.count(changes)`: how many entries changed, in all.
#[must_use]
pub fn count(changes: &[MemoryChange]) -> usize {
    changes.iter().map(|c| c.added.len() + c.removed.len()).sum()
}

fn lines(path: &str, text: Option<&str>) -> Vec<String> {
    match text {
        None => Vec::new(),
        Some(t) if skills::is_path(path) => {
            let name = path.strip_prefix("skills/").unwrap_or(path);
            let name = name.split('/').next().unwrap_or(name);
            skills::parse(t, Some(name), false)
                .map(|skill| {
                    let mut out = vec![format!("When to use it: {}", skill.description)];
                    out.extend(
                        kotlin::lines(&skill.body)
                            .into_iter()
                            .map(kotlin::trim)
                            .filter(|l| !l.is_empty())
                            .map(str::to_string),
                    );
                    out
                })
                .unwrap_or_default()
        }
        Some(t) => ai_memory::parse(t).entries,
    }
}
