//! `core/sync/SyncPlan.kt`: what to do with each item, decided three ways: what this device last agreed on, what it holds
//! now, and the newest any device has published. An edit always beats a deletion, whichever came later.
//!
//! Parity lanes: `sync-plan`, `sync-engine`.
#![allow(clippy::implicit_hasher)]

use std::collections::{HashMap, HashSet};

use super::guide_history;
use super::lineage;
use super::sync::Version;
use crate::backup::paths::guide_deck;
use crate::kotlin;

/// `SyncPlan.LocalMeta`: an item here, by its hash and when it changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalMeta {
    /// Its content's hash.
    pub hash: String,
    /// When it changed.
    pub at: i64,
}

/// `SyncPlan.Step`: what is done with one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// This device's version goes out.
    Send {
        /// The item.
        path: String,
        /// Its hash.
        hash: String,
        /// When it changed here.
        at: i64,
    },
    /// This device deleted it, and the deletion goes out.
    Tombstone {
        /// The item.
        path: String,
    },
    /// Another device's version comes in, a deletion when that device took it out.
    Take {
        /// The item.
        path: String,
        /// What comes in.
        version: Version,
        /// Whether it goes out again as this device's own.
        republish: bool,
    },
    /// Both sides hold the same.
    Agree {
        /// The item.
        path: String,
        /// What is remembered.
        version: Version,
    },
    /// Both changed it, each its own way.
    Conflict {
        /// The item.
        path: String,
        /// What is here.
        local: LocalMeta,
        /// What another device published.
        remote: Version,
        /// What both began from, where it is known.
        base: Option<Version>,
        /// Whether what is here is the newer.
        local_wins: bool,
        /// Whether each had published its own before either saw the other's, so that both devices settle it.
        apart: bool,
    },
}

impl Step {
    /// The item.
    #[must_use]
    pub fn path(&self) -> &str {
        let (Self::Send { path, .. }
        | Self::Tombstone { path }
        | Self::Take { path, .. }
        | Self::Agree { path, .. }
        | Self::Conflict { path, .. }) = self;
        path
    }
}

/// Where what a file holds is not the app's to look into: a world's files, a skill's, and a guide's original, which is kept because it
/// does not read.
const NOT_JUDGED: [&str; 3] = ["world/", "ai/skills/", "ai/guide-recovery/"];

/// `SyncPlan.judged(path)`: whether what is at `path` is the app's own to look into.
#[must_use]
pub(crate) fn judged(path: &str) -> bool {
    !NOT_JUDGED.iter().any(|folder| path.starts_with(folder))
}

/// `SyncPlan.plan(base, local, remote)`: a step for each item that needs one, by path. `me` is this device.
#[must_use]
pub fn plan(
    base: &HashMap<String, Version>,
    local: &HashMap<String, LocalMeta>,
    remote: &HashMap<String, Version>,
    me: &str,
    lines: bool,
) -> Vec<Step> {
    let paths: HashSet<&String> = base.keys().chain(local.keys()).chain(remote.keys()).collect();
    let mut paths: Vec<&String> = paths.into_iter().collect();
    paths.sort_by(|a, b| kotlin::compare(a, b));
    let step = |path: &String| step(path, base.get(path), local.get(path), remote.get(path), me, lines);
    paths.into_iter().filter_map(step).collect()
}

fn step(
    path: &str,
    b: Option<&Version>,
    l: Option<&LocalMeta>,
    r: Option<&Version>,
    me: &str,
    lines: bool,
) -> Option<Step> {
    // Whatever the clock says, it was made after what it was made of (B1009).
    let after = |at: i64| b.filter(|_| lines).map_or(at, |b| at.max(b.at.saturating_add(1)));
    let l = l.map(|l| LocalMeta { hash: l.hash.clone(), at: after(l.at) });
    let l = l.as_ref();
    let base_hash = b.and_then(Version::content);
    let local_hash = l.map(|l| l.hash.as_str());
    let remote_hash = r.and_then(Version::content);
    let send = |l: &LocalMeta| Step::Send { path: path.to_string(), hash: l.hash.clone(), at: l.at };
    if local_hash == remote_hash {
        return match r {
            Some(r) if b == Some(r) => None,
            // The same by chance: what this device made since is not in it, and agreed as it stands nobody would hear of it.
            Some(r) if lines && lineage::forgets(path, b, l.is_some_and(|l| Some(l.hash.as_str()) != base_hash), r) => {
                l.map(send)
            }
            Some(r) => Some(Step::Agree { path: path.to_string(), version: r.clone() }),
            None => None,
        };
    }
    let local_changed = local_hash != base_hash;
    // An item no device has published, or a store emptied since: what this device holds goes out.
    let Some(r) = r else { return l.map(send) };
    let take = |republish: bool| Some(Step::Take { path: path.to_string(), version: r.clone(), republish });
    let conflict = |l: &LocalMeta, base: Option<Version>, local_wins: bool, apart: bool| {
        Some(Step::Conflict { path: path.to_string(), local: l.clone(), remote: r.clone(), base, local_wins, apart })
    };
    if let Some(b) = b.filter(|b| guide_history::apart(path, b, r)) {
        // Each device already published its own edit, and neither is what both began from. One taken from another device is that
        // one's to answer for, unless something was made of it here.
        let answers = guide_deck(path).is_some() || b.device == me;
        if !answers && !local_changed {
            return take(false);
        }
        // Sent out again as made here, it would say that the one taken is in it.
        let Some(l) = l else { return take(answers) };
        if remote_hash.is_none() {
            return Some(send(l));
        }
        let common = guide_history::common(path, b, r).into_iter().next();
        if guide_deck(path).is_none() && !(lines && lineage::keeps(path)) && common.is_some() {
            // Two devices that settled the same two hold the same under two versions: what was made of either is made of both.
            if common == guide_history::name(path, r) && !guide_history::gone_back(path, r, b) {
                return Some(send(l));
            }
            if !local_changed && common == guide_history::name(path, b) && !guide_history::gone_back(path, b, r) {
                return take(false);
            }
        }
        let common = common.map(|hash| Version { hash, ..Version::default() });
        return conflict(l, common, if local_changed { l.at > r.at } else { b.newer_than(r) }, true);
    }
    let remote_changed = remote_hash != base_hash || b.is_none();
    match l {
        l if local_changed && !remote_changed => {
            Some(l.map_or_else(|| Step::Tombstone { path: path.to_string() }, send))
        }
        // An edit beats a deletion, whichever came later.
        None => take(false),
        _ if !local_changed => take(false),
        Some(l) if remote_hash.is_none() => Some(send(l)),
        // A device meeting the store for the first time takes what is there.
        Some(l) => conflict(l, b.cloned(), b.is_some() && l.at > r.at, false),
    }
}
