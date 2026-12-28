//! What came in a sync that ended early (`SyncTaken.kt`): the lines this device writes down as each thing comes and before each goes,
//! laid over what it last agreed (`docs/rust/BUGS.md`, B551, B907 and B1285).

use std::collections::HashMap;

use super::sync::{LocalItem, SyncState, Version};
use crate::kotlinx::Map;
use crate::kotlinx_class;

kotlinx_class! {
    /// `Was`: a thing as it was here when it was about to go.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Was {
        /// Its content's hash.
        "hash" => pub hash: String,
        /// When it was last changed here: one put back since holds the same, and is another.
        "at" => pub at: i64,
    }
}

impl Was {
    /// `item` as it is.
    #[must_use]
    pub fn of(item: &LocalItem) -> Self {
        Self { hash: item.hash.clone(), at: item.at }
    }
}

kotlinx_class! {
    /// `Taken`: one line. An app of before reads it as a [`SyncState`], and passes over the rest.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Taken {
        /// The library it is of, by its mark.
        "device" => pub device: String,
        /// What came, or is about to go.
        "items" => pub items: Map<String, Version> = Map::default(),
        /// When the state it is laid over was agreed.
        "lastSync" => pub last_sync: i64 = 0,
        /// What was about to go, as it was; none in a line of an app of before B1285.
        "was" => pub was: Map<String, Was> = Map::default(),
    }
}

/// A deletion that was written down before it was done, and may not have been.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    path: String,
    was: Was,
    said: Version,
    before: Option<Version>,
}

impl Undone {
    /// What was to go, and the version that said so.
    #[must_use]
    pub fn said(&self) -> (String, Version) {
        (self.path.clone(), self.said.clone())
    }
}

/// `SyncTaken.over(state, taken)`: `taken` laid over `state`, and which deletions of it may not have been done. The last word on a thing
/// is what is here, though it be the older: an older deletion, met while the list with the newer edit was away. One left behind once the
/// state was written, or of an app that did not say which it was laid over, says only what is newer.
pub fn lay_over(state: &mut SyncState, taken: impl Iterator<Item = Taken>) -> Vec<Undone> {
    let mut undone: Vec<Undone> = Vec::new();
    for taken in taken {
        let over = taken.last_sync == state.last_sync;
        for (path, version) in taken.items.0 {
            let known = state.items.0.iter_mut().find(|(known, _)| *known == path);
            if known.as_ref().is_some_and(|(_, known)| !over && !version.newer_than(known)) {
                continue;
            }
            let earlier = undone.iter().position(|one| one.path == path).map(|at| undone.remove(at));
            // A line that does not say what was to go is of what came, or of a deletion that was done.
            if let Some((_, was)) = taken.was.0.iter().find(|(of, _)| *of == path) {
                // Said twice of the very same, it was not done the first time either.
                let before = match earlier {
                    Some(earlier) if earlier.was == *was => earlier.before,
                    _ => known.as_ref().map(|(_, known)| known.clone()),
                };
                undone.push(Undone { path: path.clone(), was: was.clone(), said: version.clone(), before });
            }
            match known {
                Some(known) => known.1 = version,
                None => state.items.0.push((path, version)),
            }
        }
    }
    undone
}

/// `SyncTaken.stands(items, undone, snapshot)`: what was agreed, where of `undone` the very thing that was to go is here still. The app
/// ended between the word and the deed: it is as if it had not been said, and what is to become of it is asked again. One that is here as
/// something else was made or put back since, and stays.
#[must_use]
pub fn stands<S: std::hash::BuildHasher>(
    items: &Map<String, Version>,
    undone: &[Undone],
    snapshot: &HashMap<String, LocalItem, S>,
) -> Map<String, Version> {
    let mut out = items.clone();
    for one in undone.iter().filter(|one| snapshot.get(&one.path).is_some_and(|here| Was::of(here) == one.was)) {
        let Some(at) = out.0.iter().position(|(path, said)| *path == one.path && *said == one.said) else { continue };
        match &one.before {
            Some(before) => out.0[at].1 = before.clone(),
            None => drop(out.0.remove(at)),
        }
    }
    out
}
