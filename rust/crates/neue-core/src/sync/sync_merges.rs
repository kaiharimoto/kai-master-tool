//! `core/sync/SyncMerges.kt`: how two devices' copies of what Ai learned become one, entry by entry, so learning on one
//! never erases another's: a deck's playbook and evidence ledger, Ai's predictions, the person's feedback, and sleep's
//! marks and archive; a memory file, a deck's session reports and Ai's schedules; and a guide's Editor Suggestions. Each
//! takes the files as text and answers the file to write, or none when a side cannot be read, which is never merged into.
//! Which file takes which is [`super::sync::rule`]'s; a guide's book and marks are [`super::guide_merge`]'s.
//!
//! Parity lanes: `sync-merges`, `sync-files`, and `guide-suggestions` for [`suggestions`].

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use super::playbook_twins;
use crate::ai::better::skill_versions;
use crate::ai::brain::sleep::sleep::{self, Archived, BrainMarks};
use crate::ai::crew::schedules::{self, Schedule};
use crate::ai::distinct_by;
use crate::ai::evidence::ledger::{self, Proven};
use crate::ai::feedback;
use crate::ai::goal::{merge, record};
use crate::ai::lint;
use crate::ai::memory::ai_memory::{self, MemoryDoc};
use crate::ai::memory::remembered;
use crate::ai::playbook::playbook::{self, Play, Playbook, Source};
use crate::ai::playbook::playbook_ids;
use crate::ai::predict::predictions::{self, Prediction};
use crate::ai::questions::tray;
use crate::ai::report::book::{book_suggestions, own_words};
use crate::ai::report::session_report;
use crate::json::{self, Element};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map, Set};
use crate::shootout::store::shootout_log;

use super::guide_merge;
use super::sync::ConflictRule;
use super::sync_plan::judged;

/// A set three ways, biased to keep: what both sides still hold of `base`, and what either added since.
fn three_way<T: PartialEq + Clone>(base: &[T], mine: &[T], theirs: &[T]) -> Vec<T> {
    let kept = base.iter().filter(|x| mine.contains(x) && theirs.contains(x));
    let added = mine.iter().chain(theirs).filter(|x| !base.contains(x));
    crate::ai::distinct(kept.chain(added).cloned())
}

/// One value three ways: the side that changed it, and of two that both did the greater, so every device lands on the same.
fn agreed(bv: Option<&String>, mv: Option<String>, tv: Option<String>) -> Option<String> {
    if mv == tv || tv.as_ref() == bv {
        mv
    } else if mv.as_ref() == bv {
        tv
    } else {
        mv.into_iter().chain(tv).max_by(|a, b| kotlin::compare(a, b))
    }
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
        agreed(bv.as_ref(), mv, tv).map(|v| (k.clone(), v))
    };
    let keys = [&b, &m, &t].into_iter().flat_map(|s| s.guide_forwards.0.iter().map(|(k, _)| k.clone()));
    let mut forwards: Vec<(String, String)> = crate::ai::distinct(keys).iter().filter_map(forward).collect();
    forwards.sort_by(|a, b| kotlin::compare(&a.0, &b.0));
    sleep::write_marks(&BrainMarks { cold: sorted(cold), pinned: sorted(pinned), guide_forwards: Map(forwards) }).ok()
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
    sleep::write_archive(&all).ok()
}

/// `takesTheirs(base, mine, theirs)`: whose copy of one entry stands, by the version both started from: true for theirs, false for
/// this device's, none where both changed it or there is no such version. Only then does a time decide: what one device alone
/// changed is that device's, whatever either clock said (`docs/rust/BUGS.md`, B808).
pub(crate) fn takes_theirs<T: PartialEq>(base: Option<&T>, mine: &T, theirs: &T) -> Option<bool> {
    let base = base?;
    if theirs == base {
        Some(false)
    } else if mine == base {
        Some(true)
    } else {
        None
    }
}

/// `feedback(mine, theirs)`: every tap either side was given, once each by id, oldest first.
#[must_use]
pub fn feedback(mine: &str, theirs: &str) -> String {
    // What this app does not read of it stays as it is, after what it does.
    let passed = feedback::passed_by(Some(mine)).into_iter().chain(feedback::passed_by(Some(theirs)));
    let mut passed = crate::ai::distinct(passed);
    passed.sort_by(|a, b| kotlin::compare(a, b));
    let mut out = feedback::write(&feedback::merge(&feedback::read(Some(mine)), &feedback::read(Some(theirs))));
    for line in passed {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// A deck's questions: every one of either side, and all that became of each. None where one side does not read.
#[must_use]
pub fn questions(mine: &str, theirs: &str) -> Option<String> {
    tray::encode(&tray::join(&tray::read(mine)?, &tray::read(theirs)?)).ok()
}

/// A deck's goals, each once: [`merge::books`]. None when either side does not read.
///
/// # Errors
///
/// A weight is no number.
pub fn goals(mine: &str, theirs: &str) -> Result<Option<String>, Failure> {
    let (Some(mine), Some(theirs)) = (record::read(mine), record::read(theirs)) else { return Ok(None) };
    record::write(&merge::books(&mine, &theirs)).map(Some)
}

/// `reads(path, rule, bytes)`: whether they read as what `rule` merges. What does not, on either side, is never merged, written
/// over or sent: it waits as it is, and everything else syncs (`docs/rust/BUGS.md`, B145, B146). Nor does a document of the app's
/// own that is not merged and is not whole, a presentation cut off in the middle: the newer would stand over the good one. What a
/// person or a script wrote under that ending ([`judged`]) is theirs.
#[must_use]
pub fn reads(path: &str, rule: ConflictRule, bytes: &[u8]) -> bool {
    // A version of a skill is written once: another text never takes the place of one, whoever sends it.
    if let Some(of) = path.strip_prefix("ai/").filter(|of| of.starts_with(skill_versions::FOLDER)) {
        return std::str::from_utf8(bytes).is_ok_and(|text| skill_versions::may_stand(of, text));
    }
    let own = path.strip_suffix(".json").is_some() && judged(path);
    if rule == ConflictRule::KeepBoth || (rule == ConflictRule::Newer && !own) {
        return true;
    }
    let Ok(text) = std::str::from_utf8(bytes) else { return false };
    match rule {
        ConflictRule::Reports => session_report::read_or_none(Some(text)).is_some(),
        ConflictRule::Predictions => predictions::read_or_none(Some(text)).is_some(),
        ConflictRule::Playbook => playbook::read(Some(text), "").is_some(),
        ConflictRule::Ledger => proven(text).is_some(),
        ConflictRule::Rules => lint::rule::read(Some(text)).is_some(),
        ConflictRule::Schedules => schedules(None, text, text).is_ok_and(|out| out.is_some()),
        ConflictRule::BrainMarks => sleep::read_marks(Some(text)).is_some(),
        ConflictRule::BrainArchive => sleep::read_archive(Some(text)).is_some(),
        ConflictRule::Suggestions => suggestions(None, bytes, bytes).is_ok_and(|out| out.is_some()),
        ConflictRule::GuideBook | ConflictRule::GuideNotes => guide_merge::read(rule, bytes).is_some(),
        ConflictRule::Questions => tray::read(text).is_some(),
        ConflictRule::Remembered => remembered::read(Some(text)).is_some(),
        ConflictRule::OwnWords => own_words::read(Some(text)).is_some(),
        ConflictRule::Merge => matches!(json::parse_strict(text), Ok(Element::Object(_))),
        ConflictRule::Shootout => shootout_log::decode(Some(text)).is_some(),
        ConflictRule::Goals => record::read(text).is_some(),
        ConflictRule::Newer => json::parse_strict(text).is_ok(),
        _ => true,
    }
}

/// `predictions(base, mine, theirs)`: every one either side said, once each by its id, a settled copy over an open one, in the
/// order they were said. Where both are settled or both open, the one changed since `base` stands.
///
/// # Errors
///
/// One holds a number that no document can hold.
pub fn predictions(base: Option<&str>, mine: &str, theirs: &str) -> Result<String, Failure> {
    let b = base.map(|b| predictions::read(Some(b))).unwrap_or_default();
    let (m, t) = (predictions::read(Some(mine)), predictions::read(Some(theirs)));
    let one = |of: &[Prediction], id: &str| of.iter().filter(|p| p.id == id).count() == 1;
    let was = |p: &Prediction| b.iter().rev().find(|b| b.id == p.id && one(&m, &p.id) && one(&t, &p.id));
    let mut all: Vec<Prediction> = Vec::new();
    for p in m.iter().chain(&t).cloned() {
        match all.iter_mut().find(|held| held.id == p.id) {
            Some(held) if held.open() && !p.open() => *held = p,
            Some(held) if held.open() == p.open() && takes_theirs(was(&p), held, &p) == Some(true) => *held = p,
            Some(_) => {}
            None => all.push(p),
        }
    }
    all.sort_by_key(|p| p.at);
    predictions::write(&all)
}

/// `playbook(base, mine, theirs)`: a deck's playbook, entry by entry. What either side added stays and what either
/// removed goes; one only one side changed is that side's; one both changed goes to the newer edit, a tie to the one whose check
/// proves it; an edit to an entry
/// the other side merged away follows its forward.
#[must_use]
pub fn playbook(base: Option<&str>, mine: &str, theirs: &str) -> Option<String> {
    let mut m = playbook::read(Some(mine), "")?;
    let mut t = playbook::read(Some(theirs), &m.deck_id)?;
    let mut b = base.and_then(|b| playbook::read(Some(b), &m.deck_id));
    // Two different entries under one id both stay.
    playbook_twins::apart(&mut b, &mut m, &mut t);
    let base_by = b.as_ref().map(by_id).unwrap_or_default();
    let (mine_by, theirs_by) = (by_id(&m), by_id(&t));
    // Each forward three ways, as the guide's are: a merge undone on one device stays undone.
    let at = |of: Option<&Playbook>, k: &str| -> Option<String> {
        of?.forwards.0.iter().find(|(key, _)| key == k).map(|(_, to)| to.clone())
    };
    let forward = |k: &String| {
        let (bv, mv, tv) = (at(b.as_ref(), k), at(Some(&m), k), at(Some(&t), k));
        let to = agreed(bv.as_ref(), mv, tv);
        to.map(|to| (k.clone(), to))
    };
    let keys = t.forwards.0.iter().chain(&m.forwards.0).map(|(k, _)| k.clone());
    let mut forwards: Map<String, String> = Map(crate::ai::distinct(keys).iter().filter_map(forward).collect());
    // Two devices that merged the same entries, each into another of them: the first by its id is the one that stays.
    let mut stays: Vec<String> = Vec::new();
    loop {
        let rounds = forwards.0.iter().filter_map(|(id, _)| round(&forwards, id));
        let Some(first) = rounds.min_by(|a, b| kotlin::compare(a, b)) else { break };
        forwards.0.retain(|(k, _)| *k != first);
        stays.push(first);
    }
    let gone = |id: &str| {
        let both = mine_by.contains_key(id) && theirs_by.contains_key(id);
        base_by.contains_key(id) && !both && !stays.iter().any(|s| s == id)
    };
    let forwarded = |id: &str| forwards.0.iter().any(|(k, _)| k == id);
    let mut out: Vec<Play> = Vec::new();
    for e in m.entries.iter().filter(|e| !gone(&e.id) && !forwarded(&e.id)) {
        out.push(match theirs_by.get(e.id.as_str()) {
            Some(other) if *other != e => stands(base_by.get(e.id.as_str()).copied(), e, other),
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
        let sources = distinct_by(s.sources.iter().chain(&e.sources).cloned(), named);
        let check = e.check.clone().or_else(|| s.check.clone());
        *s = Play { id: s.id.clone(), sources, check, ..e.clone() };
    }
    let next = m.next.max(t.next).max(b.as_ref().map_or(0, |b| b.next));
    let deck_id = if kotlin::is_blank(&m.deck_id) { &t.deck_id } else { &m.deck_id };
    playbook::write(&Playbook { entries: out, next, forwards, ..Playbook::new(deck_id) }).ok()
}

/// Where the forwards followed from `id` come round to it again: the first by id of that circle; none when they end, or it
/// is not on one.
fn round(forwards: &Map<String, String>, id: &str) -> Option<String> {
    let mut seen: Vec<&str> = Vec::new();
    let mut at = id;
    while !seen.contains(&at) {
        seen.push(at);
        at = forwards.0.iter().find(|(k, _)| k == at).map(|(_, to)| to.as_str())?;
    }
    let first = seen.iter().min_by(|a, b| kotlin::compare(a, b))?;
    (at == id).then(|| (*first).to_string())
}

/// A playbook's entries by their ids, the last of an id standing.
fn by_id(book: &Playbook) -> HashMap<&str, &Play> {
    book.entries.iter().map(|e| (e.id.as_str(), e)).collect()
}

/// Of two copies of one entry, the one changed since `base`, or [`pick`]'s where both were. No time moved is no edit: an older app
/// that writes the file drops every field it does not know from every entry, and one of 1.2.5 to 1.2.7 swept checks away.
fn stands(base: Option<&Play>, e: &Play, other: &Play) -> Play {
    let one = takes_theirs(base, e, other).map(|theirs| if theirs { other } else { e });
    let swept = |one: &Play| base.is_some_and(|was| one.updated_at == was.updated_at);
    match one {
        Some(one) if !swept(one) => one.clone(),
        _ => pick(e, other, base),
    }
}

/// Of two copies of one entry, `was` the one both had: where only one of them changed its words since, that is the change,
/// whatever the stamps say (an undo puts the old one back). Both sides' sources stand, but for one a side took away: a source
/// added here outlives new words there.
fn pick(a: &Play, b: &Play, was: Option<&Play>) -> Play {
    let one = match was {
        Some(was) if playbook_ids::same(a, was) != playbook_ids::same(b, was) => {
            let changed = if playbook_ids::same(a, was) { b } else { a };
            // No time moved is no edit: the fuller copy stands ([`stands`]).
            if changed.updated_at == was.updated_at { newer(a, b) } else { changed.clone() }
        }
        None if !playbook_ids::same(a, b) => return newer(a, b),
        _ => newer(a, b),
    };
    let has = |p: &Play, name: &String| p.sources.iter().any(|x| named(x) == *name);
    let taken = |name: &String| was.is_some_and(|was| has(was, name)) && !(has(a, name) && has(b, name));
    let all = one.sources.iter().chain(&a.sources).chain(&b.sources).filter(|x| !taken(&named(x))).cloned();
    let sources = distinct_by(all, named);
    Play { sources, ..one }
}

/// What a source is known by, however it is spelt.
fn named(x: &Source) -> String {
    kotlin::lowercase(kotlin::trim(&x.ref_))
}

/// `p` whole, as two are put in one order on every device.
pub(super) fn written(p: &Play) -> String {
    kotlinx::encode(p, &Config { encode_defaults: true, ..Config::DEFAULT }).unwrap_or_default()
}

/// The newer edit; a tie to the one whose check proves what it holds; then the larger encoding, so every device lands on the
/// same.
fn newer(a: &Play, b: &Play) -> Play {
    let order = a.updated_at.cmp(&b.updated_at).then_with(|| a.checked().cmp(&b.checked()));
    let order = order.then_with(|| kotlin::compare(&written(a), &written(b)));
    if order == Ordering::Less { b.clone() } else { a.clone() }
}

/// `ledger(base, mine, theirs)`: a deck's evidence, by entry: either side's proofs of it kept together, its status and
/// note from the side checked last, where both changed it, and one side's whole where it alone did.
#[must_use]
pub fn ledger(base: Option<&str>, mine: &str, theirs: &str) -> Option<String> {
    let m = proven(mine)?;
    let t = proven(theirs)?;
    let b = base.and_then(proven).unwrap_or_default();
    let (base_by, mine_by, theirs_by) = (by_entry(&b), by_entry(&m), by_entry(&t));
    let gone = |e: &str| base_by.contains_key(e) && !(mine_by.contains_key(e) && theirs_by.contains_key(e));
    let mut out: Vec<Proven> = Vec::new();
    for e in m.iter().filter(|e| !gone(&e.entry)) {
        let one = theirs_by.get(e.entry.as_str()).and_then(|o| takes_theirs(base_by.get(e.entry.as_str()), &e, o));
        out.push(match theirs_by.get(e.entry.as_str()) {
            Some(o) if one == Some(true) => (*o).clone(),
            Some(o) if *o != e && one.is_none() => {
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
    let text = |b: &[u8]| kotlin::decode_to_string(b);
    let merged = book_suggestions::merge(base.map(text).as_deref(), &text(mine), &text(theirs))?;
    Ok(merged.map(String::into_bytes))
}

/// `SyncMerges.shootout(base, mine, theirs)`: a deck's judged hands three ways, hand by hand (B681); none when a side is not a
/// log.
#[must_use]
pub fn shootout(base: Option<&str>, mine: &str, theirs: &str) -> Option<String> {
    let read = |text: &str| shootout_log::decode(Some(text));
    let (m, t) = (read(mine)?, read(theirs)?);
    shootout_log::encode(&m.joined(base.and_then(read).as_ref(), &t, true)).ok()
}

/// `entries(base, mine, theirs, mineNewer)`: a memory file. This side's entries in their order, then the other's new ones; an
/// entry either took out since `base` is gone. What stands above the entries is the newer side's.
#[must_use]
pub fn entries(base: Option<&str>, mine: &str, theirs: &str, mine_newer: bool) -> String {
    let b = base.map(ai_memory::parse).unwrap_or_default();
    let (m, t) = (ai_memory::parse(mine), ai_memory::parse(theirs));
    let set = |of: &'_ MemoryDoc| of.entries.iter().cloned().collect::<HashSet<String>>();
    let (base_set, mine_set, theirs_set) = (set(&b), set(&m), set(&t));
    let kept = m.entries.iter().filter(|e| !base_set.contains(*e) || theirs_set.contains(*e));
    let mut entries: Vec<String> = kept.cloned().collect();
    let mut seen: HashSet<&String> = HashSet::new();
    for e in t.entries.iter().filter(|e| !mine_set.contains(*e) && !base_set.contains(*e)) {
        if seen.insert(e) {
            entries.push(e.clone());
        }
    }
    MemoryDoc { preamble: if mine_newer { m.preamble } else { t.preamble }, entries }.render()
}

/// `reports(mine, theirs)`: a deck's session reports: every filing on either side, once each, oldest first.
///
/// # Errors
///
/// A report's number that is not finite, which kotlinx refuses to write.
pub fn reports(mine: &str, theirs: &str) -> Result<String, Failure> {
    let all = session_report::read(Some(mine)).into_iter().chain(session_report::read(Some(theirs)));
    session_report::write(&distinct_by(all, |r| (r.at, r.started_at)))
}

/// `schedules(base, mine, theirs)`: Ai's standing schedules, by id. One either side took out is gone. Within one the later run
/// gives its time and conversation, a pause changed on either side stands, and anything else is the side's that alone changed it, or
/// goes to the larger encoding.
///
/// # Errors
///
/// A budget of dollars that is no number, which kotlinx refuses to write.
pub fn schedules(base: Option<&str>, mine: &str, theirs: &str) -> Result<Option<String>, Failure> {
    let read = |text: &str| kotlinx::decode::<Vec<Schedule>>(text, &SCHEDULES).ok();
    let (Some(m), Some(t)) = (read(mine), read(theirs)) else { return Ok(None) };
    let b = base.and_then(read).unwrap_or_default();
    // The last of an id stands, as it does in a table by id.
    let of = |list: &'_ [Schedule], id: &str| list.iter().rev().find(|s| s.id == id).cloned();
    let gone = |id: &str| of(&b, id).is_some() && (of(&m, id).is_none() || of(&t, id).is_none());
    let mut out: Vec<Schedule> = Vec::new();
    for x in m.iter().filter(|x| !gone(&x.id)) {
        out.push(match of(&t, &x.id) {
            Some(y) if y != *x => one_schedule(of(&b, &x.id).as_ref(), x, &y)?,
            _ => x.clone(),
        });
    }
    out.extend(t.iter().filter(|x| of(&m, &x.id).is_none() && !gone(&x.id)).cloned());
    schedules::write(&out).map(Some)
}

const SCHEDULES: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

fn one_schedule(base: Option<&Schedule>, a: &Schedule, b: &Schedule) -> Result<Schedule, Failure> {
    let words = |s: &Schedule| Schedule { last_run: 0, last_conversation: String::new(), paused: false, ..s.clone() };
    let (mine, theirs) = (words(a), words(b));
    let written = |s: &Schedule| kotlinx::encode(s, &SCHEDULES);
    let larger = kotlin::compare(&written(&mine)?, &written(&theirs)?) == Ordering::Less;
    let body = if takes_theirs(base.map(words).as_ref(), &mine, &theirs).unwrap_or(larger) { b } else { a };
    // One side's alone moved: that is the run, even back from a clock that stood ahead (B418).
    let ran = match base.map(|base| base.last_run) {
        Some(was) if a.last_run == was => b,
        Some(was) if b.last_run == was => a,
        _ if a.last_run >= b.last_run => a,
        _ => b,
    };
    let paused = match base {
        None => a.paused || b.paused,
        Some(base) if a.paused != base.paused => a.paused,
        Some(_) => b.paused,
    };
    let (created_at, last_run) = (a.created_at.min(b.created_at), ran.last_run);
    Ok(Schedule { created_at, last_run, last_conversation: ran.last_conversation.clone(), paused, ..body.clone() })
}
