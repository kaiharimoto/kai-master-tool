//! `core/sync/SyncMerges.kt`: how two devices' copies of what Ai learned become one, entry by entry, so learning on one
//! never erases another's: a deck's playbook and evidence ledger, Ai's predictions, the person's feedback, and sleep's
//! marks and archive; and a guide's Editor Suggestions. Each takes the files as text and answers the file to write, or
//! none when a side cannot be read, which is never merged into. Memory's files, the reports, the schedules and the
//! guide's book and notes come with their own slices.
//!
//! Parity lanes: `sync-merges`, and `guide-suggestions` for [`suggestions`].

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::ai::brain::sleep::sleep::{self, Archived, BrainMarks};
use crate::ai::distinct_by;
use crate::ai::evidence::ledger::{self, Proven};
use crate::ai::feedback;
use crate::ai::playbook::playbook::{self, Play, Playbook};
use crate::ai::predict::predictions::{self, Prediction};
use crate::ai::report::book::book_suggestions;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map, Set};

/// The rules of `ConflictRule` that this slice's files merge by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LearningRule {
    /// `PREDICTIONS`.
    Predictions,
    /// `PLAYBOOK`.
    Playbook,
    /// `LEDGER`.
    Ledger,
    /// `FEEDBACK`.
    Feedback,
    /// `BRAIN_MARKS`.
    BrainMarks,
    /// `BRAIN_ARCHIVE`.
    BrainArchive,
}

/// `Sync.rule(path)`, where it is one of [`LearningRule`]'s; none for a path another slice's rule takes.
#[must_use]
pub fn rule(path: &str) -> Option<LearningRule> {
    let within = |dir: &str, end: &str| path.starts_with(dir) && path.ends_with(end);
    if path.strip_prefix("ai/") == Some(predictions::PATH) {
        Some(LearningRule::Predictions)
    } else if within("ai/playbooks/", ".json") {
        Some(LearningRule::Playbook)
    } else if within("ai/evidence/", ".json") {
        Some(LearningRule::Ledger)
    } else if path.strip_prefix("ai/") == Some(feedback::FILE) {
        Some(LearningRule::Feedback)
    } else if within("ai/brain/", "/items.json") {
        Some(LearningRule::BrainMarks)
    } else if within("ai/brain/", "/archive.json") {
        Some(LearningRule::BrainArchive)
    } else {
        None
    }
}

/// A set three ways, biased to keep: what both sides still hold of `base`, and what either added since.
fn three_way<T: PartialEq + Clone>(base: &[T], mine: &[T], theirs: &[T]) -> Vec<T> {
    let kept = base.iter().filter(|x| mine.contains(x) && theirs.contains(x));
    let added = mine.iter().chain(theirs).filter(|x| !base.contains(x));
    crate::ai::distinct(kept.chain(added).cloned())
}

/// `brainMarks(base, mine, theirs)`: sleep's marks of a deck. Pins and cold marks each three ways, nothing pinned cold; the
/// guide's forwards by key, one both sides changed going to the greater text. Sorted, so both devices write the same.
#[must_use]
pub fn brain_marks(base: Option<&str>, mine: &str, theirs: &str) -> Option<String> {
    let m = sleep::read_marks(Some(mine))?;
    let t = sleep::read_marks(Some(theirs))?;
    let b = base.and_then(|b| sleep::read_marks(Some(b))).unwrap_or_default();
    let sorted = |mut of: Vec<String>| {
        of.sort_by(|a, b| kotlin::compare(a, b));
        Set(of)
    };
    let pinned = three_way(&b.pinned.0, &m.pinned.0, &t.pinned.0);
    let mut cold = three_way(&b.cold.0, &m.cold.0, &t.cold.0);
    cold.retain(|c| !pinned.contains(c));
    let at = |of: &BrainMarks, k: &str| of.guide_forwards.0.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone());
    let forward = |k: &String| {
        let (bv, mv, tv) = (at(&b, k), at(&m, k), at(&t, k));
        let v = if mv == tv || tv == bv {
            mv
        } else if mv == bv {
            tv
        } else {
            mv.into_iter().chain(tv).max_by(|a, b| kotlin::compare(a, b))
        };
        v.map(|v| (k.clone(), v))
    };
    let keys = [&b, &m, &t].into_iter().flat_map(|s| s.guide_forwards.0.iter().map(|(k, _)| k.clone()));
    let mut forwards: Vec<(String, String)> = crate::ai::distinct(keys).iter().filter_map(forward).collect();
    forwards.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
    Some(sleep::write_marks(&BrainMarks { cold: sorted(cold), pinned: sorted(pinned), guide_forwards: Map(forwards) }))
}

/// `brainArchive(base, mine, theirs)`: sleep's archive of a deck, by an entry's id and the sleep that archived it, in the
/// order they were archived. One an undo took out on one device stays out where the other left it as it was.
#[must_use]
pub fn brain_archive(base: Option<&str>, mine: &str, theirs: &str) -> Option<String> {
    let m = sleep::read_archive(Some(mine))?;
    let t = sleep::read_archive(Some(theirs))?;
    let b = base.and_then(|b| sleep::read_archive(Some(b))).unwrap_or_default();
    let key = |a: &Archived| (a.play.id.clone(), a.sleep);
    let keys = |of: &[Archived]| of.iter().map(key).collect::<Vec<_>>();
    let keep = three_way(&keys(&b), &keys(&m), &keys(&t));
    let mut all: Vec<Archived> = Vec::new();
    for a in m.iter().chain(&t).filter(|a| keep.contains(&key(a))) {
        match all.iter_mut().find(|held| key(held) == key(a)) {
            Some(held) if held.at < a.at => *held = a.clone(),
            Some(_) => {}
            None => all.push(a.clone()),
        }
    }
    all.sort_by(|a, b| {
        a.at.cmp(&b.at).then_with(|| kotlin::compare(&a.play.id, &b.play.id)).then_with(|| a.sleep.cmp(&b.sleep))
    });
    Some(sleep::write_archive(&all))
}

/// `feedback(mine, theirs)`: every tap either side was given, once each by id, oldest first.
#[must_use]
pub fn feedback(mine: &str, theirs: &str) -> String {
    feedback::write(&feedback::merge(&feedback::read(Some(mine)), &feedback::read(Some(theirs))))
}

/// `predictions(mine, theirs)`: every one either side said, once each by its id, a settled copy over an open one, in the
/// order they were said.
#[must_use]
pub fn predictions(mine: &str, theirs: &str) -> String {
    let mut all: Vec<Prediction> = Vec::new();
    for p in predictions::read(Some(mine)).into_iter().chain(predictions::read(Some(theirs))) {
        match all.iter_mut().find(|held| held.id == p.id) {
            Some(held) if held.open() && !p.open() => *held = p,
            Some(_) => {}
            None => all.push(p),
        }
    }
    all.sort_by_key(|p| p.at);
    predictions::write(&all)
}

/// `playbook(base, mine, theirs)`: a deck's playbook, entry by entry. What either side added stays and what either
/// removed goes; one both changed goes to the newer edit, a tie to the one whose check proves it; an edit to an entry
/// the other side merged away follows its forward.
#[must_use]
pub fn playbook(base: Option<&str>, mine: &str, theirs: &str) -> Option<String> {
    let m = playbook::read(Some(mine), "")?;
    let t = playbook::read(Some(theirs), &m.deck_id)?;
    let b = base.and_then(|b| playbook::read(Some(b), &m.deck_id));
    let base_by = b.as_ref().map(by_id).unwrap_or_default();
    let (mine_by, theirs_by) = (by_id(&m), by_id(&t));
    let gone = |id: &str| base_by.contains_key(id) && !(mine_by.contains_key(id) && theirs_by.contains_key(id));
    let mut forwards = t.forwards.clone();
    for (from, to) in &m.forwards.0 {
        match forwards.0.iter_mut().find(|(k, _)| k == from) {
            Some((_, held)) => held.clone_from(to),
            None => forwards.0.push((from.clone(), to.clone())),
        }
    }
    let forwarded = |id: &str| forwards.0.iter().any(|(k, _)| k == id);
    let mut out: Vec<Play> = Vec::new();
    for e in m.entries.iter().filter(|e| !gone(&e.id) && !forwarded(&e.id)) {
        out.push(match theirs_by.get(e.id.as_str()) {
            Some(other) if *other != e => pick(e, other),
            _ => e.clone(),
        });
    }
    let new = |e: &&Play| !mine_by.contains_key(e.id.as_str()) && !gone(&e.id) && !forwarded(&e.id);
    out.extend(t.entries.iter().filter(new).cloned());
    // An entry the other side merged away, edited here since: the edit lands on its successor when it is the newer.
    let edited = |e: &&Play| forwarded(&e.id) && base_by.get(e.id.as_str()) != Some(e);
    let mut followed: Vec<&Play> = m.entries.iter().chain(&t.entries).filter(edited).collect();
    followed.sort_by_key(|e| e.updated_at);
    let with_forwards = Playbook { forwards: forwards.clone(), ..Playbook::new(&m.deck_id) };
    for e in followed {
        let to = with_forwards.forward(&e.id);
        let Some(s) = out.iter_mut().find(|s| s.id == to) else { continue };
        if e.updated_at <= s.updated_at {
            continue;
        }
        let sources =
            distinct_by(s.sources.iter().chain(&e.sources).cloned(), |x| kotlin::lowercase(kotlin::trim(&x.ref_)));
        let check = e.check.clone().or_else(|| s.check.clone());
        *s = Play { id: s.id.clone(), sources, check, ..e.clone() };
    }
    let next = m.next.max(t.next).max(b.as_ref().map_or(0, |b| b.next));
    let deck_id = if kotlin::is_blank(&m.deck_id) { &t.deck_id } else { &m.deck_id };
    playbook::write(&Playbook { entries: out, next, forwards, ..Playbook::new(deck_id) }).ok()
}

/// A playbook's entries by their ids, the last of an id standing.
fn by_id(book: &Playbook) -> HashMap<&str, &Play> {
    book.entries.iter().map(|e| (e.id.as_str(), e)).collect()
}

/// Of two copies of one entry: the newer edit; a tie to the one whose check proves what it holds; then the larger
/// encoding, so every device lands on the same.
fn pick(a: &Play, b: &Play) -> Play {
    let written =
        |p: &Play| kotlinx::encode(p, &Config { encode_defaults: true, ..Config::DEFAULT }).unwrap_or_default();
    let order = a.updated_at.cmp(&b.updated_at).then_with(|| a.checked().cmp(&b.checked()));
    let order = order.then_with(|| kotlin::compare(&written(a), &written(b)));
    if order == Ordering::Less { b.clone() } else { a.clone() }
}

/// `ledger(base, mine, theirs)`: a deck's evidence, by entry: either side's proofs of it kept together, its status and
/// note from the side checked last.
#[must_use]
pub fn ledger(base: Option<&str>, mine: &str, theirs: &str) -> Option<String> {
    let m = proven(mine)?;
    let t = proven(theirs)?;
    let b = base.and_then(proven).unwrap_or_default();
    let (base_by, mine_by, theirs_by) = (by_entry(&b), by_entry(&m), by_entry(&t));
    let gone = |e: &str| base_by.contains_key(e) && !(mine_by.contains_key(e) && theirs_by.contains_key(e));
    let mut out: Vec<Proven> = Vec::new();
    for e in m.iter().filter(|e| !gone(&e.entry)) {
        out.push(match theirs_by.get(e.entry.as_str()) {
            Some(o) if *o != e => {
                let proofs =
                    distinct_by(e.proofs.iter().chain(&o.proofs).cloned(), |p| (p.tool.clone(), p.input.clone(), p.at));
                Proven { proofs, ..if o.checked_at > e.checked_at { (*o).clone() } else { e.clone() } }
            }
            _ => e.clone(),
        });
    }
    out.extend(t.iter().filter(|e| !mine_by.contains_key(e.entry.as_str()) && !gone(&e.entry)).cloned());
    ledger::write(&out).ok()
}

fn by_entry(list: &[Proven]) -> HashMap<&str, &Proven> {
    list.iter().map(|p| (p.entry.as_str(), p)).collect()
}

fn proven(text: &str) -> Option<Vec<Proven>> {
    const JSON: Config = Config {
        ignore_unknown_keys: true,
        encode_defaults: true,
        is_lenient: true,
        coerce_input_values: true,
        ..Config::DEFAULT
    };
    if kotlin::is_blank(text) { Some(Vec::new()) } else { kotlinx::decode(text, &JSON).ok() }
}

/// `SyncMerges.suggestions(base, mine, theirs)`: three ways, by suggestion; none when a side will not read.
///
/// # Errors
///
/// A number kept as it was that kotlinx cannot write.
pub fn suggestions(base: Option<&[u8]>, mine: &[u8], theirs: &[u8]) -> Result<Option<Vec<u8>>, Failure> {
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let merged = book_suggestions::merge(base.map(text).as_deref(), &text(mine), &text(theirs))?;
    Ok(merged.map(String::into_bytes))
}
