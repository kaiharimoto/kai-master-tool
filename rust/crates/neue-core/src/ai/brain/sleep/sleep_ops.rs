//! `core/ai/brain/sleep/SleepOps.kt`: a sleep's ops applied to a view and undone. An op applies only when every entry it
//! touches is as it was when the op was proposed: an edit made meanwhile wins, and the op is dropped and said.
//!
//! Parity lane: `ai-sleep`.

use crate::ai::brain::brain_checks::{self, BrainCheck};
use crate::ai::brain::brain_items;
use crate::ai::playbook::playbook::{Play, Source, line_print};
use crate::ai::{distinct_by, take};
use crate::kotlin;
use crate::kotlinx::Map;

use super::sleep::{Archived, BrainView, COOL, DISTIL, MERGE, RESTATE, REWORD, SleepOp, rev};

/// `SleepOps.raw(id)`: `p:line-3` to `line-3`.
#[must_use]
pub fn raw(id: &str) -> &str {
    id.strip_prefix("p:").unwrap_or(id)
}

fn key(s: &Source) -> String {
    kotlin::lowercase(kotlin::trim(&s.ref_))
}

/// Every source once, by its reference, in order.
fn once<'a>(sources: impl IntoIterator<Item = &'a Source>) -> Vec<Source> {
    distinct_by(sources, |s| key(s)).into_iter().cloned().collect()
}

/// `List.single()`.
fn single<T>(items: &[T]) -> Result<&T, String> {
    match items {
        [one] => Ok(one),
        [] => Err("List is empty.".to_string()),
        _ => Err("List has more than one element.".to_string()),
    }
}

/// A map with more put in: a key it has keeps its place and takes the new value.
fn joined(map: &Map<String, String>, more: impl IntoIterator<Item = (String, String)>) -> Map<String, String> {
    let mut out = map.clone();
    for (k, v) in more {
        match out.0.iter_mut().find(|(x, _)| *x == k) {
            Some((_, old)) => *old = v,
            None => out.0.push((k, v)),
        }
    }
    out
}

/// The view with a run's records put in: each the latest of its item and kind.
fn put(checks: &[BrainCheck], records: &[BrainCheck]) -> Vec<BrainCheck> {
    records.iter().fold(checks.to_vec(), |all, r| brain_checks::put(&all, r.clone()))
}

/// `SleepOps.apply(view, op, sleep, now)`: the view with the op applied.
///
/// # Errors
///
/// Why not, in words: an entry gone or edited since, a distil that would lose something, an op Sleep does not have.
pub fn apply(view: &BrainView, op: &SleepOp, sleep: i32, now: i64) -> Result<BrainView, String> {
    for (id, was) in &op.revs.0 {
        let p = view.book.entry(raw(id)).ok_or_else(|| format!("{id} is gone since the sleep proposed this"))?;
        if rev(p) != *was {
            return Err(format!("{id} was edited since the sleep proposed this, and the edit wins"));
        }
    }
    let mut out = view.clone();
    match op.kind.as_str() {
        COOL => {
            for id in &op.ids {
                if !out.marks.cold.0.contains(id) {
                    out.marks.cold.0.push(id.clone());
                }
            }
        }
        RESTATE => out.checks = put(&view.checks, &op.records),
        MERGE => merge(&mut out, view, op, (sleep, now))?,
        REWORD => {
            let id = raw(single(&op.ids)?);
            let p = view.book.entry(id).ok_or_else(|| format!("p:{id} is gone"))?;
            let c = op.content.as_ref().ok_or("a reword carries its words")?;
            out.book = view.book.with(&reworded(c, id, p));
            out.archive.push(Archived { play: p.clone(), sleep, into: id.to_string(), at: now });
            out.checks = put(&view.checks, &op.records);
        }
        DISTIL => distil(&mut out, view, op)?,
        kind => return Err(format!("Sleep has no op called {kind}")),
    }
    Ok(out)
}

fn merge(out: &mut BrainView, view: &BrainView, op: &SleepOp, (sleep, now): (i32, i64)) -> Result<(), String> {
    let book = &view.book;
    let into = raw(&op.into);
    let successor = book.entry(into).ok_or_else(|| format!("its successor {} is gone", op.into))?;
    let gone: Vec<&str> = op.ids.iter().map(|id| raw(id)).filter(|id| *id != into).collect();
    let olds: Vec<&Play> =
        gone.iter().map(|id| book.entry(id).ok_or_else(|| format!("p:{id} is gone"))).collect::<Result<_, _>>()?;
    // Every source of every original carried to the successor, in order and once: nothing a source said is lost.
    let content = op.content.as_ref();
    let sources = once(
        successor
            .sources
            .iter()
            .chain(olds.iter().flat_map(|p| &p.sources))
            .chain(content.into_iter().flat_map(|c| &c.sources)),
    );
    let stamp = successor
        .updated_at
        .max(olds.iter().map(|p| p.updated_at).max().unwrap_or(0))
        .max(content.map_or(0, |c| c.updated_at));
    // Ai's merge writes new words: the successor keeps its check only for the words it ran.
    let merged = match content {
        Some(c) => made(c, into, successor, sources, stamp),
        None => Play { sources, updated_at: stamp, ..successor.clone() },
    };
    // New words archive the successor as it was too: what it said stays in the workspace.
    let archived: Vec<&Play> = olds.iter().copied().chain(content.map(|_| successor)).collect();
    out.book.entries = book
        .entries
        .iter()
        .filter(|p| !gone.contains(&p.id.as_str()))
        .map(|p| if p.id == into { merged.clone() } else { p.clone() })
        .collect();
    out.book.forwards = joined(&book.forwards, gone.iter().map(|id| ((*id).to_string(), into.to_string())));
    out.archive.extend(archived.into_iter().map(|p| Archived {
        play: p.clone(),
        sleep,
        into: into.to_string(),
        at: now,
    }));
    out.checks = put(&view.checks, &op.records);
    Ok(())
}

fn distil(out: &mut BrainView, view: &BrainView, op: &SleepOp) -> Result<(), String> {
    let first = op.guide_before.first().ok_or("a distil names the entries it replaces")?;
    let at = view.guide.iter().position(|e| e == first);
    let (Some(at), true) = (at, op.guide_before.iter().all(|e| view.guide.contains(e))) else {
        return Err("the guide's entries changed since".to_string());
    };
    let new_ids: Vec<String> = op.guide_after.iter().map(|e| brain_items::guide_id(e)).collect();
    // Each old entry forwards to the one that carries it, never to "the label", and each new one carries something.
    for old in &op.guide_before {
        let id = brain_items::guide_id(old);
        let to = op.guide_forwards.0.iter().find(|(k, _)| *k == id).map(|(_, v)| v);
        let to = to.ok_or_else(|| format!("“{}” is carried by no new entry", take(old, 40)))?;
        if !new_ids.contains(to) {
            return Err(format!("“{}” forwards to an entry that is not written", take(old, 40)));
        }
    }
    if new_ids.iter().any(|id| !op.guide_forwards.0.iter().any(|(_, v)| v == id)) {
        return Err("a new entry carries none of the old".to_string());
    }
    // `GuideRewrite`'s floor: a label's words never cut below a tenth.
    let words = |of: &[String]| of.iter().map(|e| kotlin::length(e)).sum::<usize>();
    if words(&op.guide_after) * 10 < words(&op.guide_before) {
        return Err("the label would keep under a tenth of its words".to_string());
    }
    out.guide = replaced(&view.guide, &op.guide_before, at, &op.guide_after);
    out.marks.guide_forwards = joined(&view.marks.guide_forwards, op.guide_forwards.0.clone());
    Ok(())
}

/// The guide with `old` taken out and `new` put in at `at`.
fn replaced(guide: &[String], old: &[String], at: usize, new: &[String]) -> Vec<String> {
    let mut rest: Vec<String> = guide.iter().filter(|e| !old.contains(e)).cloned().collect();
    let at = at.min(rest.len());
    rest.splice(at..at, new.iter().cloned());
    rest
}

/// Ai's words as an entry: its id, every source carried, and the check kept only when it ran these very words.
fn made(c: &Play, id: &str, was: &Play, sources: Vec<Source>, stamp: i64) -> Play {
    let words =
        Play { id: id.to_string(), sources, updated_at: stamp, check: None, confidence: was.confidence, ..c.clone() };
    let ran = line_print(&words);
    let check = was.check.clone().filter(|k| kotlin::is_blank(&k.entry) || k.entry == ran);
    Play { check, ..words }
}

/// A reword's entry as a Keep leaves it.
fn reworded(c: &Play, id: &str, was: &Play) -> Play {
    let sources = once(was.sources.iter().chain(&c.sources));
    made(c, id, was, sources, was.updated_at.max(c.updated_at))
}

/// `SleepOps.undo(view, op)`: the view with the op taken back: a cooled item warm again, a merge's originals back by id,
/// whole, and their forwards gone.
///
/// # Errors
///
/// Why not, in words: an original already back, an entry changed since it was kept.
pub fn undo(view: &BrainView, op: &SleepOp) -> Result<BrainView, String> {
    let mut out = view.clone();
    match op.kind.as_str() {
        COOL => out.marks.cold.0.retain(|id| !op.ids.contains(id)),
        // Only what the restate replaced comes back, and only where no newer record has come since.
        RESTATE => out.checks = put_back(view, op),
        MERGE => {
            let into = raw(&op.into);
            let gone: Vec<&str> = op.ids.iter().map(|id| raw(id)).filter(|id| *id != into).collect();
            if gone.iter().any(|id| view.book.entry(id).is_some()) {
                return Err("an original is already back".to_string());
            }
            // The successor as it was before the merge, unless it was edited since: then the edit stays.
            let before = op.before.iter().find(|p| p.id == into);
            let latest = op.before.iter().map(|p| p.updated_at).max().unwrap_or(0);
            let edited = view.book.entry(into).is_some_and(|now| now.updated_at > latest);
            let back = |p: &Play| match before {
                Some(b) if p.id == into && !edited => b.clone(),
                _ => p.clone(),
            };
            let mut entries: Vec<Play> = view.book.entries.iter().map(back).collect();
            entries.extend(op.before.iter().filter(|p| gone.contains(&p.id.as_str())).cloned());
            // The book's own order: the originals where they stood, by id's number when it has one.
            entries.sort_by_key(|p| order(p, &op.before));
            out.book.entries = entries;
            out.book.forwards.0.retain(|(k, _)| !gone.contains(&k.as_str()));
            let theirs = |id: &str| gone.contains(&id) || (op.content.is_some() && id == into);
            out.archive.retain(|a| !(theirs(&a.play.id) && a.into == into));
            out.checks = put_back(view, op);
        }
        REWORD => {
            let id = raw(single(&op.ids)?);
            let was = single(&op.before)?;
            // Never over a later edit or a new check: the entry must read as the Keep left it.
            let c = op.content.as_ref().ok_or("a reword carries its words")?;
            if view.book.entry(id) != Some(&reworded(c, id, was)) {
                return Err(format!("p:{id} changed since it was kept: undo it by hand, or keep it"));
            }
            out.book = view.book.with(was);
            out.archive.retain(|a| !(a.play == *was && a.into == id));
            out.checks = put_back(view, op);
        }
        DISTIL => {
            let first = op.guide_after.first().ok_or("nothing to undo")?;
            let at = view.guide.iter().position(|e| e == first);
            let (Some(at), true) = (at, op.guide_after.iter().all(|e| view.guide.contains(e))) else {
                return Err("the distilled entries changed since".to_string());
            };
            out.guide = replaced(&view.guide, &op.guide_after, at, &op.guide_before);
            out.marks.guide_forwards.0.retain(|(k, _)| !op.guide_forwards.0.iter().any(|(x, _)| x == k));
        }
        kind => return Err(format!("Sleep has no op called {kind}")),
    }
    Ok(out)
}

/// The view's records less the op's own, and the op's from before, less any whose item and kind has a newer record since
/// that is not the op's.
fn put_back(view: &BrainView, op: &SleepOp) -> Vec<BrainCheck> {
    let mut out: Vec<BrainCheck> = view.checks.iter().filter(|c| !op.records.contains(c)).cloned().collect();
    let newer =
        |c: &BrainCheck| view.checks.iter().any(|x| !op.records.contains(x) && x.item == c.item && x.kind == c.kind);
    let back: Vec<BrainCheck> =
        op.records_before.iter().filter(|c| !view.checks.contains(c) && !newer(c)).cloned().collect();
    out.extend(back);
    out
}

/// An entry's place: its id's number, else after every number, as the op's originals stood.
fn order(p: &Play, before: &[Play]) -> i32 {
    let number = p.id.rsplit_once('-').map_or(p.id.as_str(), |(_, n)| n);
    kotlin::to_int_or_null(number).unwrap_or_else(|| {
        let at = before.iter().position(|b| b.id == p.id).and_then(|i| i32::try_from(i).ok());
        100_000 + at.unwrap_or(-1)
    })
}
