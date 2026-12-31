//! `core/ai/swarm/keep/KeepApply.kt`: a kept draft applied to the playbook and taken back from it, all or nothing: an add takes
//! the store's next id, an edit goes only over the revision it read, and an entry changed since is never written over.
//!
//! Parity lane: `swarm-keep`.

use super::draft::{self, ADD, Draft, EDIT, item, play};
use crate::ai::brain::sleep::sleep::rev;
use crate::ai::crew::crew_review::{self, CrewWrite, EntryChange};
use crate::ai::playbook::playbook::{self, Confidence, Play, Playbook, line_print};
use crate::ai::playbook::playbook_edits;
use crate::ai::playbook::playbook_ids;
use crate::ai::take;
use crate::ai::web::one_line;

/// `KeepApply.Applied`.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// The playbook with the draft in it.
    pub book: Playbook,
    /// Each op's id in the draft, and in the store.
    pub ids: Vec<(String, String)>,
    /// What takes it back.
    pub undo: Vec<EntryChange>,
}

impl Applied {
    /// `items`: the store's items it wrote, as the brain names them.
    #[must_use]
    pub fn items(&self) -> Vec<String> {
        self.ids.iter().map(|(_, id)| item(id)).collect()
    }
}

fn very_line(id: &str, e: &Play) -> String {
    format!("{id} is the very line {} (“{}”) in the playbook already", e.id, take(&e.title, 60))
}

/// `KeepApply.apply(book, draft, now)`; `again` is the same, on today's store.
///
/// # Errors
///
/// An edit whose entry changed or left since the unit read it, or an op that does not read: why, in words.
pub fn apply(book: &Playbook, draft: &Draft, now: i64) -> Result<Applied, String> {
    let written = |p: &Play| draft::encode(p).map_err(|f| f.what);
    let mut out = Applied { book: book.clone(), ids: Vec::new(), undo: Vec::new() };
    for op in &draft.ops {
        let after = play(Some(&op.after)).ok_or_else(|| format!("{} could not be read", op.id))?;
        let after = Play { title: one_line::joined(&after.title), against: one_line::joined(&after.against), ..after };
        let (id, before) = match op.op.as_str() {
            ADD => {
                // Two units may have drafted one line, neither with the other's in sight.
                if let Some(e) = playbook_edits::same_line(&out.book, &after) {
                    return Err(very_line(&op.id, e));
                }
                let id = playbook_ids::of(&after, out.book.next);
                let p = Play { id: id.clone(), updated_at: now, ..after };
                out.undo.push(EntryChange { id: id.clone(), before: None, after: Some(written(&p)?) });
                out.book.entries.push(p);
                out.book.next = out.book.next.wrapping_add(1);
                (id, None)
            }
            EDIT => {
                let was =
                    out.book.entry(&op.id).ok_or_else(|| format!("{} is no longer in the playbook", op.id))?.clone();
                if rev(&was) != op.rev {
                    return Err(format!("{} changed since the unit read it", op.id));
                }
                if let Some(e) =
                    playbook_edits::same_line(&out.book, &after).filter(|_| line_print(&after) != line_print(&was))
                {
                    return Err(very_line(&op.id, e));
                }
                (was.id.clone(), Some((was, after)))
            }
            other => return Err(format!("{other} is not a draft's op")),
        };
        if let Some((was, after)) = before {
            let p = Play { id: id.clone(), updated_at: now, ..after };
            out.book = out.book.with(&p);
            out.undo.push(EntryChange { id: id.clone(), before: Some(written(&was)?), after: Some(written(&p)?) });
        }
        match out.ids.iter_mut().find(|(from, _)| *from == op.id) {
            Some((_, to)) => *to = id,
            None => out.ids.push((op.id.clone(), id)),
        }
    }
    Ok(out)
}

/// `KeepApply.undo(now, undo)`: each entry put back only if it reads as the Keep left it, a check run on it since aside.
///
/// # Errors
///
/// An entry changed since: why, in words.
pub fn undo(now: &Playbook, undo: &[EntryChange]) -> Result<Playbook, String> {
    let mut book = now.clone();
    for c in undo {
        let Some(want) = play(c.after.as_deref()) else { continue };
        let checked_since = book.entry(&c.id).is_some_and(|have| *have != want && same(have, &want));
        if checked_since {
            book = book.with(&want);
        }
    }
    let write = CrewWrite {
        n: 0,
        task: String::new(),
        role: String::new(),
        tool: String::new(),
        resource: format!("playbook:{}", now.deck_id),
        words: String::new(),
        at: 0,
        path: playbook::path(&now.deck_id),
        kind: crew_review::PLAYBOOK.to_string(),
        added: Vec::new(),
        removed: Vec::new(),
        entries: undo.to_vec(),
        before: None,
        after: None,
        state: crew_review::PENDING.to_string(),
        why: String::new(),
        outside: Vec::new(),
    };
    crew_review::undo_playbook(&write, &book)
}

/// `KeepApply.checkedSince(stored, undo)`: each entry as `stored` holds it now where that is what the Keep set and a check run on
/// it since; otherwise as the Keep set it, so that what another hand made of it is never taken for the Keep's own, and never
/// taken back with it.
#[must_use]
pub fn checked_since(stored: Option<&Playbook>, undo: &[EntryChange]) -> Vec<EntryChange> {
    let now = |c: &EntryChange| {
        let (have, want) = (stored?.entry(&c.id)?, play(c.after.as_deref())?);
        same(have, &want).then(|| draft::encode(have).ok())?
    };
    undo.iter().map(|c| EntryChange { after: now(c).or_else(|| c.after.clone()), ..c.clone() }).collect()
}

/// `KeepApply.same(a, b)`: the same entry but for what a check sets on it.
#[must_use]
pub fn same(a: &Play, b: &Play) -> bool {
    let bare = |p: &Play| Play { check: None, confidence: Confidence::Stated, updated_at: 0, ..p.clone() };
    bare(a) == bare(b)
}

/// `KeepApply.landed(stored, undo)`: whether a Keep's changes are in the store already, so that one the app stopped under is
/// never applied twice. An add's id is the Keep's own, whatever was edited since.
#[must_use]
pub fn landed(stored: &Playbook, undo: &[EntryChange]) -> bool {
    let there = |c: &EntryChange| {
        let (Some(now), Some(want)) = (stored.entry(&c.id), play(c.after.as_deref())) else { return false };
        same(now, &want) || (c.before.is_none() && now.kind == want.kind)
    };
    !undo.is_empty() && undo.iter().all(there)
}

/// `KeepApply.stands(stored, undo)`: whether every entry a Keep changed reads as the Keep set it, a check run on it since aside.
/// Stricter than [`landed`]: a Keep that never came to the playbook leaves its id free, and somebody else's entry may have it.
#[must_use]
pub fn stands(stored: &Playbook, undo: &[EntryChange]) -> bool {
    let reads =
        |c: &EntryChange| stored.entry(&c.id).zip(play(c.after.as_deref())).is_some_and(|(now, want)| same(now, &want));
    !undo.is_empty() && undo.iter().all(reads)
}

/// `KeepApply.stillIn(stored, undo)`: whether any entry the Keep added is still there, by its id.
#[must_use]
pub fn still_in(stored: &Playbook, undo: &[EntryChange]) -> bool {
    undo.iter().any(|c| c.before.is_none() && stored.entry(&c.id).is_some())
}

/// `KeepApply.leftIn(stored, undo)`: whether any change is still there: an add, or an edit that does not read as before it.
#[must_use]
pub fn left_in(stored: &Playbook, undo: &[EntryChange]) -> bool {
    undo.iter().any(|c| {
        let Some(now) = stored.entry(&c.id) else { return false };
        play(c.before.as_deref()).is_none_or(|was| !same(now, &was))
    })
}
