//! `core/ai/playbook/PlaybookReview.kt`: what a session that teaches Ai wrote in a deck's playbook, for its review's Keep or
//! Undo all: a [`MemoryChange`] of the playbook's own file, each entry whole as the session left it and as it stood before. The
//! playbook in words beside it is drawn from the data, so an Undo of the words alone changed nothing Ai reads.
//!
//! A check the app ran on an entry, and the time it was written, are no change of the session's: only the entry's words are.
//!
//! Parity lane: `ai-playbook`.

use crate::ai::distinct;
use crate::ai::memory::memory_review::MemoryChange;
use crate::kotlinx::{self, Config};

use super::playbook::{self, Play, Playbook};
use super::playbook_search;

const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: false, ..Config::DEFAULT };

/// `PlaybookReview.isPath(path)`: whether it is a playbook's file.
#[must_use]
pub fn is_path(path: &str) -> bool {
    path.strip_prefix("playbooks/").is_some_and(|name| name.strip_suffix(".json").is_some())
}

/// `PlaybookReview.change(before, after)`: what the session made of `before`; none when it is `after` in every entry's words.
///
/// # Errors
///
/// An entry of it cannot be written down.
pub fn change(before: &Playbook, after: &Playbook) -> Result<Option<MemoryChange>, String> {
    let ids = distinct(before.entries.iter().chain(&after.entries).map(|p| p.id.clone()));
    let moved: Vec<String> = ids.into_iter().filter(|id| !same(before.entry(id), after.entry(id))).collect();
    let of = |book: &Playbook| moved.iter().filter_map(|id| book.entry(id).cloned()).collect::<Vec<Play>>();
    made(&before.deck_id, &of(after), &of(before))
}

/// `PlaybookReview.net(deck, changes, now)`: the changes, one after another, as one, and only what of it still stands in `now`: an
/// entry somebody else changed since is theirs, one written and taken out again is neither. None where the playbook does not
/// read just now: then all of it is listed.
///
/// # Errors
///
/// An entry of it cannot be written down.
pub fn net(deck: &str, changes: &[MemoryChange], now: Option<&Playbook>) -> Result<Option<MemoryChange>, String> {
    // Each entry's id, as it was before the first of them and as the last left it.
    let mut all: Vec<(String, Option<Play>, Option<Play>)> = Vec::new();
    for c in changes {
        let (removed, added) = (read_all(&c.removed), read_all(&c.added));
        for id in ids(&removed, &added) {
            let (was, left) = (of(&removed, &id), of(&added, &id));
            match all.iter_mut().find(|(one, _, _)| *one == id) {
                Some(one) => one.2 = left,
                None => all.push((id, was, left)),
            }
        }
    }
    all.retain(|(id, was, left)| {
        !same(was.as_ref(), left.as_ref()) && now.is_none_or(|now| same(now.entry(id), left.as_ref()))
    });
    let (was, left): (Vec<_>, Vec<_>) = all.into_iter().map(|(_, was, left)| (was, left)).unzip();
    made(deck, &left.into_iter().flatten().collect::<Vec<_>>(), &was.into_iter().flatten().collect::<Vec<_>>())
}

/// `PlaybookReview.Reverted`: a playbook with a session's writes taken back.
#[derive(Debug, Clone, PartialEq)]
pub struct Reverted {
    /// The playbook.
    pub book: Playbook,
    /// The entries left as they are, because somebody changed them since.
    pub left: Vec<Play>,
}

/// `PlaybookReview.revert(now, change, at)`: `now` with `change` taken back, entry by entry, and nothing else in it touched. `at`
/// stamps what was put back, so that it stands on every device.
#[must_use]
pub fn revert(now: &Playbook, change: &MemoryChange, at: i64) -> Reverted {
    let (was, added) = (read_all(&change.removed), read_all(&change.added));
    let mut out = Reverted { book: now.clone(), left: Vec::new() };
    for id in ids(&added, &was) {
        let place = out.book.entries.iter().position(|e| e.id == id);
        let here = place.map(|i| &out.book.entries[i]);
        let wrote = of(&added, &id);
        if !same(here, wrote.as_ref()) {
            out.left.extend(here.cloned().or(wrote));
            continue;
        }
        let before = of(&was, &id).map(|play| Play { updated_at: at, ..play });
        match (place, before) {
            (Some(i), Some(before)) => out.book.entries[i] = before,
            (Some(_), None) => out.book.entries.retain(|e| e.id != id),
            (None, Some(before)) => out.book.entries.push(before),
            (None, None) => {}
        }
    }
    out.book.forwards.0.retain(|(id, _)| !was.iter().any(|p| p.id == *id));
    out
}

/// `PlaybookReview.line(entry)`: one of a change's entries as the review shows it.
#[must_use]
pub fn line(entry: &str) -> String {
    read(entry).map_or_else(|| entry.to_string(), |play| playbook_search::line(&play))
}

fn made(deck: &str, added: &[Play], removed: &[Play]) -> Result<Option<MemoryChange>, String> {
    let all = |plays: &[Play]| plays.iter().map(write).collect::<Result<Vec<_>, _>>();
    let change = MemoryChange { path: playbook::path(deck), added: all(added)?, removed: all(removed)? };
    Ok((!change.is_empty()).then_some(change))
}

/// Whether two entries say the same, their checks and their times aside.
fn same(a: Option<&Play>, b: Option<&Play>) -> bool {
    let words = |p: &Play| Play { check: None, updated_at: 0, ..p.clone() };
    a.map(words) == b.map(words)
}

fn ids(first: &[Play], then: &[Play]) -> Vec<String> {
    distinct(first.iter().chain(then).map(|p| p.id.clone()))
}

/// The entry `id`: the last of that id, as Kotlin's `associateBy` has it.
fn of(plays: &[Play], id: &str) -> Option<Play> {
    plays.iter().rfind(|p| p.id == id).cloned()
}

fn read_all(entries: &[String]) -> Vec<Play> {
    entries.iter().filter_map(|entry| read(entry)).collect()
}

fn write(p: &Play) -> Result<String, String> {
    kotlinx::encode(p, &JSON).map_err(|why| format!("The playbook's entry {} could not be written down: {why}", p.id))
}

fn read(entry: &str) -> Option<Play> {
    kotlinx::decode(entry, &JSON).ok()
}
