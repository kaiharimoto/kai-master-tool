//! `core/world/desk/WorldHome.kt`: the new-tab page, every page of the world grouped by the run that made it.
//!
//! Parity lane: `world-home`.

use crate::kotlin;

use super::super::world::{Board, EventKind, World, WorldEvent};

/// `WorldHome.Group`: pages made together.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The file that was run, or "Shown by Ai".
    pub title: String,
    /// The run's event's time; none for pages shown on their own.
    pub run: Option<i64>,
    /// When the newest was pinned.
    pub at: i64,
    /// The pages, newest first.
    pub boards: Vec<Board>,
}

/// `groups(w, events, q)`: newest first, filtered by what a board is titled, noted, made by or drawn as.
#[must_use]
pub fn groups(w: &World, events: &[WorldEvent], q: Option<&str>) -> Vec<Group> {
    let needle = q.map(|q| kotlin::lowercase(kotlin::trim(q))).filter(|q| !q.is_empty());
    let holds = |b: &&Board| {
        let has = |text: &str| needle.as_ref().is_some_and(|n| kotlin::lowercase(text).contains(n));
        needle.as_ref().is_none_or(|n| b.kind.contains(n))
            || has(&b.title)
            || has(&b.note)
            || has(b.source.as_deref().unwrap_or_default())
    };
    // The last run that pinned a board.
    let made_by = |id: &str| {
        let pinned = |e: &&WorldEvent| e.run.as_ref().is_some_and(|r| r.boards.iter().any(|b| b == id));
        events.iter().rev().filter(|e| e.kind == EventKind::Run).find(pinned)
    };
    let mut grouped: Vec<(Option<&WorldEvent>, Vec<Board>)> = Vec::new();
    for b in w.boards.iter().filter(holds) {
        let run = made_by(&b.id);
        match grouped.iter_mut().find(|(r, _)| r.map(|e| e.t) == run.map(|e| e.t)) {
            Some((_, all)) => all.push(b.clone()),
            None => grouped.push((run, vec![b.clone()])),
        }
    }
    let title = |e: &WorldEvent| {
        e.path.clone().or_else(|| e.run.as_ref().and_then(|r| r.path.clone())).unwrap_or_else(|| e.text.clone())
    };
    let mut out: Vec<Group> = grouped
        .into_iter()
        .map(|(run, mut boards)| {
            boards.sort_by_key(|b| std::cmp::Reverse(b.updated));
            Group {
                title: run.map_or_else(|| "Shown by Ai".to_string(), title),
                run: run.map(|e| e.t),
                at: boards.first().map_or(0, |b| b.updated),
                boards,
            }
        })
        .collect();
    out.sort_by_key(|g| std::cmp::Reverse(g.at));
    out
}

/// `summary(pages, files, apps)`: `16 pages · 6 files · 1 app`, with nothing said of what there is none of.
#[must_use]
pub fn summary(pages: i32, files: i32, apps: i32) -> String {
    let counted = |(n, word): (i32, &str)| (n > 0).then(|| format!("{n} {word}{}", if n == 1 { "" } else { "s" }));
    let all: Vec<String> = [(pages, "page"), (files, "file"), (apps, "app")].into_iter().filter_map(counted).collect();
    all.join(" \u{b7} ")
}
