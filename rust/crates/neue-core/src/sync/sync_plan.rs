//! `core/sync/SyncPlan.kt`: what to do with each item, decided three ways: what this device last agreed on, what it holds
//! now, and the newest any device has published. An edit always beats a deletion, whichever came later.
//!
//! Parity lanes: `sync-plan`, `sync-engine`.
#![allow(clippy::implicit_hasher)]

use std::collections::{HashMap, HashSet};

use super::guide_history;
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
    },
}

/// `SyncPlan.plan(base, local, remote)`: a step for each item that needs one, by path.
#[must_use]
pub fn plan(
    base: &HashMap<String, Version>,
    local: &HashMap<String, LocalMeta>,
    remote: &HashMap<String, Version>,
) -> Vec<Step> {
    let paths: HashSet<&String> = base.keys().chain(local.keys()).chain(remote.keys()).collect();
    let mut paths: Vec<&String> = paths.into_iter().collect();
    paths.sort_by(|a, b| kotlin::compare(a, b));
    paths.into_iter().filter_map(|path| step(path, base.get(path), local.get(path), remote.get(path))).collect()
}

fn step(path: &str, b: Option<&Version>, l: Option<&LocalMeta>, r: Option<&Version>) -> Option<Step> {
    let base_hash = b.and_then(Version::content);
    let local_hash = l.map(|l| l.hash.as_str());
    let remote_hash = r.and_then(Version::content);
    let send = |l: &LocalMeta| Step::Send { path: path.to_string(), hash: l.hash.clone(), at: l.at };
    if local_hash == remote_hash {
        return match r {
            Some(r) if b == Some(r) => None,
            Some(r) => Some(Step::Agree { path: path.to_string(), version: r.clone() }),
            None => None,
        };
    }
    let local_changed = local_hash != base_hash;
    // An item no device has published, or a store emptied since: what this device holds goes out.
    let Some(r) = r else { return l.map(send) };
    let take = |republish: bool| Some(Step::Take { path: path.to_string(), version: r.clone(), republish });
    let conflict = |l: &LocalMeta, base: Option<Version>, local_wins: bool| {
        Some(Step::Conflict { path: path.to_string(), local: l.clone(), remote: r.clone(), base, local_wins })
    };
    if let Some(b) = b.filter(|b| guide_deck(path).is_some() && guide_history::diverge(b, r)) {
        // Each device already published its own edit, and neither is what both began from.
        let Some(l) = l else { return take(true) };
        if remote_hash.is_none() {
            return Some(send(l));
        }
        let theirs = r.guide.as_ref().map_or(&[][..], |g| &g.bases);
        let common = b.guide.iter().flat_map(|g| &g.bases).find(|h| theirs.contains(h));
        let common = common.map(|hash| Version { hash: hash.clone(), ..Version::default() });
        return conflict(l, common, if local_changed { l.at > r.at } else { b.newer_than(r) });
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
        Some(l) => conflict(l, b.cloned(), b.is_some() && l.at > r.at),
    }
}
