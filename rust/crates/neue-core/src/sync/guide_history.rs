//! `core/sync/GuideHistory.kt`: what an edit already holds of every other writer's, so that two devices that each
//! published from one base before either saw the other are merged, and neither edit is taken for the other's successor.
//!
//! A guide always had one. Everything else that travels has one since B900 (`docs/rust/BUGS.md`): until then the
//! newer of two such edits was taken whole and the other was gone. An app of before writes none for it, and what it made is
//! read as it always was. It hands on the ones it is sent.
//!
//! Parity lanes: `sync-plan`, `sync-engine`.
#![allow(clippy::implicit_hasher)]

use std::collections::HashMap;

use super::lineage::Past;
use super::sync::{self, Manifest, Version};
use super::sync_plan::LocalMeta;
use crate::ai::distinct;
use crate::backup::paths::guide_deck;
use crate::kotlin;
use crate::kotlinx::Map;
use crate::kotlinx_class;

kotlinx_class! {
    /// `GuideHistory`.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct GuideHistory {
        /// The last edit incorporated of each writer.
        "seen" => pub seen: Map<String, i64> = Map::default(),
        /// Recent contents, the newest first, for finding what two edits both began from.
        "bases" => pub bases: Vec<String> = Vec::new(),
        /// Which of what came before was made of which, itself the first: Rust's own ([`super::lineage`]).
        "line" => pub line: Option<Vec<Past>> = None,
    }
}

/// The most ancestors kept. With four, one tangled play in twenty of `tests/sync_apart.rs` brings back a line that was taken out;
/// with sixteen, one in three hundred.
const BASES: usize = 16;

/// How much of a hash stands for it in what is no guide, of which there are thousands in a device's list.
const SHORT: usize = 12;

/// Where [`GuideHistory::seen`] says when the last edit without a history was made that this one was made over. What was made
/// before that is not known: it may be in this one or not.
const UNTOLD: &str = "";

impl GuideHistory {
    fn seen_of(&self, device: &str) -> i64 {
        self.seen.0.iter().find(|(d, _)| d == device).map_or(i64::MIN, |(_, at)| *at)
    }

    /// `includes(version)`: whether this edit was made with `version` already in it.
    #[must_use]
    pub fn includes(&self, version: &Version) -> bool {
        self.seen_of(&version.device) >= version.at
    }

    /// Whether what `device` made at `at` is in this edit.
    pub(super) fn has(&self, device: &str, at: i64) -> bool {
        self.seen_of(device) >= at
    }

    fn untold(&self) -> i64 {
        self.seen_of(UNTOLD)
    }

    fn record(&mut self, device: &str, at: i64) {
        if at > self.seen_of(device) {
            match self.seen.0.iter_mut().find(|(d, _)| d == device) {
                Some(held) => held.1 = at,
                None => self.seen.0.push((device.to_string(), at)),
            }
        }
    }
}

/// `GuideHistory.after(parents)`: the history of an edit made over them.
#[must_use]
pub fn after(parents: &[Option<&Version>]) -> GuideHistory {
    let versions = distinct(parents.iter().flatten().map(|v| (*v).clone()));
    let mut out = GuideHistory::default();
    for v in &versions {
        out.record(&v.device, v.at);
        for (device, at) in v.guide.iter().flat_map(|g| &g.seen.0) {
            out.record(device, *at);
        }
    }
    let own = versions.iter().filter_map(Version::content).map(str::to_string);
    let theirs = versions.iter().flat_map(|v| v.guide.iter().flat_map(|g| g.bases.iter().cloned()));
    out.bases = distinct(own.chain(theirs));
    out.bases.truncate(BASES);
    out
}

/// The history of an edit of `path` made over them.
#[must_use]
pub fn of(path: &str, parents: &[Option<&Version>]) -> GuideHistory {
    let mut out = after(parents);
    if guide_deck(path).is_some() {
        return out;
    }
    for v in parents.iter().flatten().filter(|v| v.guide.is_none()) {
        out.record(UNTOLD, v.at);
    }
    // A hash is hex digits, so none is cut in the middle of one.
    out.bases = distinct(out.bases.iter().map(|hash| hash.get(..SHORT).unwrap_or(hash).to_string()));
    out
}

/// Whether `ours`, which this device agreed, and `theirs` were made without each other. Of what is no guide it is said only
/// where it is sure: neither was made over something without a history that may have held the other.
#[must_use]
pub fn apart(path: &str, ours: &Version, theirs: &Version) -> bool {
    let sure = |a: &Version, b: &Version| a.guide.as_ref().is_some_and(|g| b.at > g.untold());
    diverge(ours, theirs) && (guide_deck(path).is_some() || sure(ours, theirs) && sure(theirs, ours))
}

/// What a version's content is called among the ancestors of `path`.
#[must_use]
pub fn name(path: &str, v: &Version) -> Option<String> {
    let whole = guide_deck(path).is_some();
    v.content().map(|hash| if whole { hash } else { hash.get(..SHORT).unwrap_or(hash) }.to_string())
}

/// The contents both were made of, the newest first, where the short lists still say. What is no guide may be the other's
/// ancestor itself, by its content, but not where it went back to that one: what it went back from is the newer of the two.
#[must_use]
pub fn common(path: &str, ours: &Version, theirs: &Version) -> Vec<String> {
    let line = |v: &Version| -> Vec<String> {
        let own = name(path, v).filter(|_| guide_deck(path).is_none());
        own.into_iter().chain(v.guide.iter().flat_map(|g| g.bases.iter().cloned())).collect()
    };
    let returned = gone_back(path, ours, theirs);
    let theirs = line(theirs);
    let back = usize::from(guide_deck(path).is_none() && returned);
    line(ours).into_iter().skip(back).filter(|hash| theirs.contains(hash)).collect()
}

/// Whether `one`, whose content `other` was made of, is that content made again: the other was made of something newer that both
/// came from too, so whoever made this went back to what stood before, and it is an edit like any.
#[must_use]
pub fn gone_back(path: &str, one: &Version, other: &Version) -> bool {
    let own = name(path, one);
    let (Some(ones), Some(others)) = (&one.guide, &other.guide) else { return false };
    others.bases.iter().take_while(|hash| Some(*hash) != own.as_ref()).any(|hash| ones.bases.contains(hash))
}

/// `GuideHistory.diverge(a, b)`: two edits, neither made with the other in it.
#[must_use]
pub fn diverge(a: &Version, b: &Version) -> bool {
    match (&a.guide, &b.guide) {
        (Some(ga), Some(gb)) => a.content() != b.content() && !ga.includes(b) && !gb.includes(a),
        _ => false,
    }
}

/// `GuideHistory.resume(state, published, snapshot)`: what this device agreed, with each edit it had published
/// before its state could be saved, so that edit is never merged into a later one as another device's. Only for a list `published`
/// by a sync that ended there: a device put back to an older copy of itself finds a newer list of its own too, and what it lacks of
/// that was never taken out (`docs/rust/BUGS.md`, B902).
#[must_use]
pub fn resume(
    state: &Map<String, Version>,
    published: Option<&Manifest>,
    snapshot: &HashMap<String, LocalMeta>,
) -> Map<String, Version> {
    let mut out = state.clone();
    let Some(published) = published else { return out };
    let at: HashMap<&str, usize> = state.0.iter().enumerate().map(|(i, (path, _))| (path.as_str(), i)).collect();
    for (path, version) in &published.items.0 {
        let (Some(i), Some(here)) = (at.get(path.as_str()), snapshot.get(path)) else { continue };
        let before = &state.0[*i].1;
        let Some(guide) = version.guide.as_ref().filter(|_| version.device == published.device) else { continue };
        if version.newer_than(before) && guide.includes(before) && Some(here.hash.as_str()) != before.content() {
            out.0[*i].1 = version.clone();
        }
    }
    out
}

/// What this device's own list has and what it agreed lacks, it said before it was put back to an older copy of itself. Its next list takes
/// that one's place, so what nobody else has of it is made one with what is here first; the others' are there at the next sync still.
fn own_first(manifests: &[Manifest], state: &Map<String, Version>, me: &str, latest: &mut HashMap<String, Version>) {
    let Some(own) = manifests.iter().rev().filter(|m| m.device == me).max_by_key(|m| m.at) else { return };
    let agreed: HashMap<&str, &Version> = state.0.iter().map(|(path, v)| (path.as_str(), v)).collect();
    for (path, said) in &own.items.0 {
        let holds = |v: &Version| v == said || v.guide.as_ref().is_some_and(|g| g.includes(said));
        let known = |v: Option<&Version>| v.is_some_and(holds);
        if said.guide.is_some() && !known(agreed.get(path.as_str()).copied()) && !known(latest.get(path)) {
            latest.insert(path.clone(), said.clone());
        }
    }
}

/// `GuideHistory.peers(manifests, state)`: the newest of every item, but that another device's edit is not hidden behind this
/// device's own newer one, nor this device's own put back by a stale listing. `me` is this device: it answers for what it made
/// itself, and what it took from another is that one's to answer for. A guide's edits it answers for whoever made them.
#[must_use]
pub fn peers(manifests: &[Manifest], state: &Map<String, Version>, me: &str) -> HashMap<String, Version> {
    let mut latest = sync::latest(manifests);
    let lists: Vec<HashMap<&str, &Version>> =
        manifests.iter().map(|m| m.items.0.iter().rev().map(|(path, v)| (path.as_str(), v)).collect()).collect();
    for (path, ours) in &state.0 {
        let Some(history) = &ours.guide else { continue };
        let Some(winner) = latest.get(path) else { continue };
        if winner != ours {
            // A stale listing after the last good write must not roll it back.
            if history.includes(winner) {
                latest.insert(path.clone(), ours.clone());
            }
            continue;
        }
        if guide_deck(path).is_none() && ours.device != me {
            continue;
        }
        let mut other: Option<&Version> = None;
        for v in lists.iter().filter_map(|list| list.get(path.as_str())) {
            let later = |o: &Version| (v.at.cmp(&o.at)).then_with(|| kotlin::compare(&v.device, &o.device)).is_gt();
            if apart(path, ours, v) && other.is_none_or(later) {
                other = Some(v);
            }
        }
        if let Some(other) = other {
            let other = other.clone();
            latest.insert(path.clone(), other);
        }
    }
    own_first(manifests, state, me, &mut latest);
    latest
}
