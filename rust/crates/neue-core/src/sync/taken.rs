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
        /// What is about to come over what is here, and may not have: an app of before passes over it.
        "comes" => pub comes: Map<String, Version> = Map::default(),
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

/// What a sync that ended early wrote down ahead of the deed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Unended {
    /// The deletions that may not have been done.
    pub undone: Vec<Undone>,
    /// What was about to come, and is not said to have.
    pub coming: Vec<(String, Version)>,
}

/// `SyncTaken.over(state, taken)`: `taken` laid over `state`, and what of it may not have been done. The last word on a thing
/// is what is here, though it be the older: an older deletion, met while the list with the newer edit was away. One left behind once the
/// state was written, or of an app that did not say which it was laid over, says only what is newer.
pub fn lay_over(state: &mut SyncState, taken: impl Iterator<Item = Taken>) -> Unended {
    let Unended { mut undone, mut coming } = Unended::default();
    for taken in taken {
        let over = taken.last_sync == state.last_sync;
        for (path, version) in taken.items.0 {
            let known = state.items.0.iter_mut().find(|(known, _)| *known == path);
            if known.as_ref().is_some_and(|(_, known)| !over && !version.newer_than(known)) {
                continue;
            }
            // What was to go had come as an earlier sync ended, which could not say so: it was agreed by then.
            let came = taken.was.0.iter().find(|(of, _)| *of == path).and_then(|(_, was)| {
                let of = |(of, said): &&(String, Version)| *of == path && said.content() == Some(was.hash.as_str());
                coming.iter().rfind(of).map(|(_, said)| said.clone())
            });
            coming.retain(|(of, _)| *of != path);
            let earlier = undone.iter().position(|one| one.path == path).map(|at| undone.remove(at));
            // A line that does not say what was to go is of what came, or of a deletion that was done.
            if let Some((_, was)) = taken.was.0.iter().find(|(of, _)| *of == path) {
                // Said twice of the very same, it was not done the first time either.
                let before = match earlier {
                    Some(earlier) if earlier.was == *was => earlier.before,
                    _ if came.is_some() => came,
                    _ => known.as_ref().map(|(_, known)| known.clone()),
                };
                undone.push(Undone { path: path.clone(), was: was.clone(), said: version.clone(), before });
            }
            match known {
                Some(known) => known.1 = version,
                None => state.items.0.push((path, version)),
            }
        }
        for (path, version) in taken.comes.0 {
            let known = state.items.0.iter().find(|(known, _)| *known == path);
            if over || known.is_none_or(|(_, known)| version.newer_than(known)) {
                // Beside what an earlier one had said: whichever of them came is known by what is here.
                coming.push((path, version));
            }
        }
    }
    Unended { undone, coming }
}

/// `SyncTaken.stands(items, unended, snapshot)`: what was agreed, where of `undone` the very thing that was to go is here still. The app
/// ended between the word and the deed: it is as if it had not been said, and what is to become of it is asked again. One that is here as
/// something else was made or put back since, and stays. And of what was about to come, what is here to the letter came: the app ended
/// before it could say so, and it is no edit of this device's, which would stand over an edit made elsewhere before it came.
#[must_use]
pub fn stands<S: std::hash::BuildHasher>(
    items: &Map<String, Version>,
    unended: &Unended,
    snapshot: &HashMap<String, LocalItem, S>,
) -> Map<String, Version> {
    let mut out = items.clone();
    for one in unended.undone.iter().filter(|one| snapshot.get(&one.path).is_some_and(|here| Was::of(here) == one.was))
    {
        let Some(at) = out.0.iter().position(|(path, said)| *path == one.path && *said == one.said) else { continue };
        match &one.before {
            Some(before) => out.0[at].1 = before.clone(),
            None => drop(out.0.remove(at)),
        }
    }
    for (path, version) in &unended.coming {
        if snapshot.get(path).is_some_and(|here| version.content() == Some(here.hash.as_str())) {
            match out.0.iter_mut().find(|(of, _)| of == path) {
                Some(known) => known.1 = version.clone(),
                None => out.0.push((path.clone(), version.clone())),
            }
        }
    }
    out
}
