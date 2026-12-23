//! `core/sync/GuideHistory.kt`: what a guide's edit already holds of every other writer's, so that two devices that each
//! published from one base before either saw the other are merged, and neither edit is taken for the other's successor.
//!
//! Parity lanes: `sync-plan`, `sync-engine`.
#![allow(clippy::implicit_hasher)]

use std::collections::HashMap;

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
    }
}

/// The most ancestors kept.
const BASES: usize = 16;

impl GuideHistory {
    fn seen_of(&self, device: &str) -> i64 {
        self.seen.0.iter().find(|(d, _)| d == device).map_or(i64::MIN, |(_, at)| *at)
    }

    /// `includes(version)`: whether this edit was made with `version` already in it.
    #[must_use]
    pub fn includes(&self, version: &Version) -> bool {
        self.seen_of(&version.device) >= version.at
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

/// `GuideHistory.diverge(a, b)`: two edits, neither made with the other in it.
#[must_use]
pub fn diverge(a: &Version, b: &Version) -> bool {
    match (&a.guide, &b.guide) {
        (Some(ga), Some(gb)) => a.content() != b.content() && !ga.includes(b) && !gb.includes(a),
        _ => false,
    }
}

/// `GuideHistory.resume(state, published, snapshot)`: what this device agreed, with each guide's edit it had published
/// before its state could be saved, so that edit is never merged into a later one as another device's.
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
        if guide_deck(path).is_none() {
            continue;
        }
        if version.newer_than(before) && guide.includes(before) && Some(here.hash.as_str()) != before.content() {
            out.0[*i].1 = version.clone();
        }
    }
    out
}

/// `GuideHistory.peers(manifests, state)`: the newest of every item, but that another device's edit of a guide is not
/// hidden behind this device's own newer one, nor this device's own put back by a stale listing.
#[must_use]
pub fn peers(manifests: &[Manifest], state: &Map<String, Version>) -> HashMap<String, Version> {
    let mut latest = sync::latest(manifests);
    for (path, ours) in &state.0 {
        let Some(guide) = ours.guide.as_ref().filter(|_| guide_deck(path).is_some()) else { continue };
        let Some(winner) = latest.get(path) else { continue };
        if winner != ours {
            // A stale listing after the last good write must not roll the book back.
            if guide.includes(winner) {
                latest.insert(path.clone(), ours.clone());
            }
            continue;
        }
        let mut other: Option<&Version> = None;
        for v in manifests.iter().filter_map(|m| m.items.0.iter().find(|(p, _)| p == path)).map(|(_, v)| v) {
            let later = |o: &Version| (v.at.cmp(&o.at)).then_with(|| kotlin::compare(&v.device, &o.device)).is_gt();
            if diverge(ours, v) && other.is_none_or(later) {
                other = Some(v);
            }
        }
        if let Some(other) = other {
            let other = other.clone();
            latest.insert(path.clone(), other);
        }
    }
    latest
}
