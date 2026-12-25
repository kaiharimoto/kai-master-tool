//! `core/sync/PlaybookTwins.kt`: two different entries of a playbook under one id, told apart before the two sides are merged
//! (B400): builds before [`playbook_ids`] numbered new entries on each device alone, so two that learned at once both have a
//! `line-7`. The newer keeps the id, the other gets one of its own, both the same whichever device merges, and every later merge
//! knows the moved one again.
//!
//! Parity lane: `sync-merges`.

use std::cmp::Ordering;

use super::sync_merges::written;
use crate::ai::distinct;
use crate::ai::playbook::playbook::{Play, Playbook};
use crate::ai::playbook::{playbook_edits, playbook_ids};
use crate::kotlin;

/// `PlaybookTwins.apart(base, mine, theirs)`.
pub(super) fn apart(base: &mut Option<Playbook>, mine: &mut Playbook, theirs: &mut Playbook) {
    let follows = base.as_mut().map(|b| follow(b, mine, theirs)).unwrap_or_default();
    let ids: Vec<String> = mine.entries.iter().map(|e| e.id.clone()).filter(|id| playbook_ids::shared(id)).collect();
    for id in &ids {
        let (Some(x), Some(y)) = (at(mine, id).cloned(), at(theirs, id).cloned()) else { continue };
        if playbook_ids::same(&x, &y) {
            continue;
        }
        let was = base.as_ref().and_then(|b| at(b, id)).cloned();
        // Told apart by an earlier merge, on one side or on both: what still has the old id follows.
        let (x_now, y_now) = (moved(&x, theirs), moved(&y, mine));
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
        // One entry changed on either side is one both had: changed on both to two titles, it may be another's by now, and both
        // stay. With nothing known of before it reads as one by the same title, and a source in common, since an entry's
        // sources are only ever added to.
        let is_one = match &was {
            Some(was) => !parted(&x, &y, was),
            None => (base.is_none() || follows.contains(id)) && one(&x, &y),
        };
        if is_one {
            continue;
        }
        let order = x.updated_at.cmp(&y.updated_at).then_with(|| kotlin::compare(&written(&x), &written(&y)));
        // The newer keeps the id, as builds before this one leave it there.
        if order == Ordering::Less {
            rename(mine, id, &playbook_ids::apart(&x));
        } else {
            rename(theirs, id, &playbook_ids::apart(&y));
        }
        if let Some(b) = base {
            b.entries.retain(|e| e.id != *id);
        }
    }
}

/// What both had, under the id a side has it by now: told apart there from another that took its old id. Where it was taken out
/// or merged away on one side meanwhile, that is said of it and never of the other. Gives the ids it no longer has.
fn follow(base: &mut Playbook, mine: &mut Playbook, theirs: &mut Playbook) -> Vec<String> {
    let had = base.clone();
    let (ours, others) = (strangers(&had, mine, theirs), strangers(&had, theirs, mine));
    for (side, ids) in [(&mut *theirs, ours), (&mut *mine, others)] {
        for (id, to) in ids {
            rename(side, &id, &to);
        }
    }
    let mut follows = Vec::new();
    for was in had.entries.iter().filter(|e| playbook_ids::shared(&e.id)) {
        let id = &was.id;
        let (x, y) = (at(mine, id).cloned(), at(theirs, id).cloned());
        let now = [new_id(was, theirs, &had), new_id(was, mine, &had)];
        let now = now.into_iter().flatten().min_by(|a, b| kotlin::compare(a, b));
        // No sign of it is left, and what has its id on the only side that has one is another's.
        let only = if x.is_some() == y.is_some() { None } else { x.as_ref().or(y.as_ref()) };
        let alone = now.is_none() && only.is_some_and(|other| !playbook_edits::same(&other.title, &was.title));
        let to = match now {
            Some(to) => to,
            None if alone => playbook_ids::apart(was),
            None => continue,
        };
        // It has the new id where it has the old one still, or was merged away; what took its id keeps it.
        let has = |side: &Playbook, own: Option<&Play>, other: Option<&Play>| {
            if alone { own.is_none() } else { at(side, &to).is_none() && its(was, own, other) }
        };
        if has(mine, x.as_ref(), y.as_ref()) {
            rename(mine, id, &to);
        }
        if has(theirs, y.as_ref(), x.as_ref()) {
            rename(theirs, id, &to);
        }
        rename(base, id, &to);
        follows.push(id.clone());
    }
    follows
}

/// The entries of `other` that `one` cannot mean by its forwards, each with an id of its own to have: Sleep merged away there
/// what never left that device, or into it, and what has its old id here is another's. Told of the base both started from.
fn strangers(base: &Playbook, one: &Playbook, other: &Playbook) -> Vec<(String, String)> {
    let forwards = |book: &Playbook, id: &str| book.forwards.0.iter().any(|(of, _)| of == id);
    let known = |id: &str| at(base, id).is_some() || at(one, id).is_some() || forwards(base, id) || forwards(other, id);
    let named = one.forwards.0.iter().map(|(of, _)| of).chain(one.forwards.0.iter().map(|(_, into)| into));
    let ids = distinct(named.filter(|id| playbook_ids::shared(id) && !known(id)).cloned());
    ids.into_iter().filter_map(|id| at(other, &id).map(|e| (id.clone(), playbook_ids::apart(e)))).collect()
}

/// Whether `own`, what one side has under the id of `was`, is that entry still and not the `other` side's; or is none at all.
fn its(was: &Play, own: Option<&Play>, other: Option<&Play>) -> bool {
    own.is_none_or(|own| {
        playbook_edits::same(&own.title, &was.title)
            || other.is_none_or(|other| !playbook_edits::same(&own.title, &other.title))
    })
}

/// The id `was` has in `other` since it was told apart there: known by its words, or, edited since, by its title and its
/// number. None when it was not.
fn new_id(was: &Play, other: &Playbook, base: &Playbook) -> Option<String> {
    let titled = |e: &&Play| playbook_edits::same(&e.title, &was.title);
    if let Some(id) = moved(was, other).filter(|id| at(base, id).is_none()) {
        return Some(id);
    }
    if at(other, &was.id).is_some_and(|e| titled(&e)) {
        return None;
    }
    let is_it = |e: &&Play| e.id.contains("-x-") && playbook_ids::plain(&e.id) == was.id && titled(e);
    other.entries.iter().rev().find(|e| is_it(e) && at(base, &e.id).is_none()).map(|e| e.id.clone())
}

/// The id `entry` has in `other`, where a merge told it apart from the entry that kept its id; none when none did. It is known
/// by its words. One edited before it met the other again is not, and stays beside its older words: two versions, and nothing
/// lost.
fn moved(entry: &Play, other: &Playbook) -> Option<String> {
    Some(playbook_ids::apart(entry)).filter(|id| at(other, id).is_some())
}

fn parted(a: &Play, b: &Play, was: &Play) -> bool {
    !playbook_ids::same(a, was) && !playbook_ids::same(b, was) && !playbook_edits::same(&a.title, &b.title)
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

/// The entry `id` called `to`, and with it what Sleep merged into it, or it into; let go of where `to` is there already.
fn rename(book: &mut Playbook, id: &str, to: &str) {
    if at(book, to).is_some() {
        book.entries.retain(|e| e.id != id);
    }
    for e in book.entries.iter_mut().filter(|e| e.id == id) {
        e.id = to.to_string();
    }
    let called = |name: String| if name == id { to.to_string() } else { name };
    // As a map of Kotlin's: of two of one name the last stands, in the place of the first.
    let mut forwards: Vec<(String, String)> = Vec::new();
    for (of, into) in std::mem::take(&mut book.forwards.0) {
        let (of, into) = (called(of), called(into));
        match forwards.iter_mut().find(|(k, _)| *k == of) {
            Some((_, there)) => *there = into,
            None => forwards.push((of, into)),
        }
    }
    book.forwards.0 = forwards;
}
