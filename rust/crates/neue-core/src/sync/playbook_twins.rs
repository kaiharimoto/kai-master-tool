//! `core/sync/PlaybookTwins.kt`: two different entries of a playbook under one id, told apart before the two sides are merged
//! (B400): builds before [`playbook_ids`] numbered new entries on each device alone, so two that learned at once both have a
//! `line-7`. The newer keeps the id, the other gets one of its own, both the same whichever device merges, and every later merge
//! knows the moved one again.
//!
//! Parity lane: `sync-merges`.

use std::cmp::Ordering;

use super::sync_merges::written;
use crate::ai::playbook::playbook::{Play, Playbook};
use crate::ai::playbook::{playbook_edits, playbook_ids};
use crate::kotlin;

/// `PlaybookTwins.apart(base, mine, theirs)`.
pub(super) fn apart(base: &mut Option<Playbook>, mine: &mut Playbook, theirs: &mut Playbook) {
    let ids: Vec<String> = mine.entries.iter().map(|e| e.id.clone()).filter(|id| playbook_ids::shared(id)).collect();
    for id in &ids {
        let (Some(x), Some(y)) = (at(mine, id).cloned(), at(theirs, id).cloned()) else { continue };
        if playbook_ids::same(&x, &y) {
            continue;
        }
        let was = base.as_ref().and_then(|b| at(b, id)).cloned();
        // Told apart by an earlier merge, on one side or on both: what still has the old id follows.
        let (x_now, y_now) = (moved(&x, was.as_ref(), theirs), moved(&y, was.as_ref(), mine));
        if x_now.is_some() || y_now.is_some() {
            if let Some(to) = &x_now {
                rename(mine, id, to);
            }
            if let Some(to) = &y_now {
                rename(theirs, id, to);
            }
            // Neither side took out what had the id: it is not to be read as gone.
            if let Some(b) = base {
                match &x_now {
                    Some(to) => rename(b, id, to),
                    None => b.entries.retain(|e| e.id != *id),
                }
            }
            continue;
        }
        // One entry changed on either side is one both had, or, with nothing known of before, reads as one: the same title,
        // and a source in common, since an entry's sources are only ever added to.
        if was.is_some() || (base.is_none() && one(&x, &y)) {
            continue;
        }
        let order = x.updated_at.cmp(&y.updated_at).then_with(|| kotlin::compare(&written(&x), &written(&y)));
        // The newer keeps the id, as builds before this one leave it there.
        if order == Ordering::Less {
            rename(mine, id, &playbook_ids::apart(&x));
        } else {
            rename(theirs, id, &playbook_ids::apart(&y));
        }
    }
}

/// The id `entry` has in `other`, where a merge told it apart from the entry that kept its id; none when none did. It is known
/// by its words, now or as both had it. One edited before it met the other again is known by neither and stays beside its
/// older words: two versions, and nothing lost.
fn moved(entry: &Play, was: Option<&Play>, other: &Playbook) -> Option<String> {
    std::iter::once(entry).chain(was).map(playbook_ids::apart).find(|id| at(other, id).is_some())
}

fn one(a: &Play, b: &Play) -> bool {
    let of = |s: &str| kotlin::lowercase(kotlin::trim(s));
    let common = || a.sources.iter().any(|x| b.sources.iter().any(|y| of(&x.ref_) == of(&y.ref_)));
    a.kind == b.kind
        && playbook_edits::same(&a.title, &b.title)
        && (a.sources.is_empty() || b.sources.is_empty() || common())
}

fn at<'a>(book: &'a Playbook, id: &str) -> Option<&'a Play> {
    book.entries.iter().rev().find(|e| e.id == id)
}

/// The entry `id` called `to`, and what Sleep merged into it with it; let go of where `to` is there already.
fn rename(book: &mut Playbook, id: &str, to: &str) {
    if at(book, to).is_some() {
        book.entries.retain(|e| e.id != id);
    }
    for e in book.entries.iter_mut().filter(|e| e.id == id) {
        e.id = to.to_string();
    }
    for (_, follows) in book.forwards.0.iter_mut().filter(|(_, follows)| follows == id) {
        *follows = to.to_string();
    }
}
