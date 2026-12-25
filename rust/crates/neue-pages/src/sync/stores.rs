//! The folders whose files travel, each with a mark (`SyncStores.kt`): what the library's mark is for its decks
//! ([`super::memory`]), a hidden file in the folder is for its files. A folder that is gone, that the app made anew and empty as
//! it opened, or an older copy put in its place has not the mark of what was last agreed; then its files are met afresh, taken from the
//! place and never deleted there, nor is what was written since undone.
//!
//! A mark is in each folder the app itself never removes: what the person deletes in it leaves the mark, and is deleted everywhere. One
//! file that is gone cannot be told from one that was deleted. `sync/folders.json` has each folder's mark as it was agreed; a
//! folder that is not in it was agreed before there were marks, and holds.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use neue_core::kotlinx::Map;
use neue_core::sync::sync::{self, STORE_MARK, SyncState, Version};
use neue_profile::DataRoot;

use super::items::{FOLDERS, travels};

/// What was agreed, by folder.
const AGREED: &str = "sync/folders.json";
/// The folders that hold several stores, each in a folder of a name of its own. Below any other a folder is a deck's or a world's, and
/// goes with it.
const SEVERAL: [&str; 3] = ["ai", "duel", "effects"];

/// The folder of this device that the item `path` belongs to; none for what lies in the library.
fn store_of(path: &str) -> Option<String> {
    let (folder, name) = FOLDERS.iter().find(|(_, name)| path.starts_with(name))?;
    let first = path[name.len()..].split_once('/').map(|(first, _)| first);
    Some(match first {
        Some(first) if SEVERAL.contains(folder) => format!("{folder}/{first}"),
        _ => (*folder).to_string(),
    })
}

fn mark_of(root: &DataRoot, folder: &str) -> Option<String> {
    let mark = root.read(&format!("{folder}/{STORE_MARK}")).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    mark.filter(|mark| !mark.is_empty())
}

fn put_mark(root: &DataRoot, folder: &str) -> Option<String> {
    let mark = crate::library::new_id();
    root.write(&format!("{folder}/{STORE_MARK}"), mark.as_bytes()).ok().map(|()| mark)
}

fn is_there(root: &DataRoot, folder: &str) -> bool {
    root.file_path(folder).is_ok_and(|at| std::fs::symlink_metadata(at).is_ok_and(|there| there.is_dir()))
}

fn agreed(root: &DataRoot) -> BTreeMap<String, String> {
    let text = root.read(AGREED).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    text.and_then(|text| sync::decode::<Map<String, String>>(&text).ok()).unwrap_or_default().0.into_iter().collect()
}

fn keep(root: &DataRoot, marks: BTreeMap<String, String>) -> Result<(), String> {
    let text = sync::encode(&Map(marks.into_iter().collect())).map_err(|why| why.what)?;
    let kept = root.create_dir("sync").and_then(|()| root.write(AGREED, text.as_bytes()));
    kept.map_err(|why| format!("What was synced could not be written down on this device: {why}"))
}

/// The folders something of what is agreed lies in, what was deleted left out.
fn held(items: &Map<String, Version>) -> BTreeSet<String> {
    items.0.iter().filter(|(_, v)| v.content().is_some()).filter_map(|(path, _)| store_of(path)).collect()
}

/// The folders as a sync began with them.
pub(crate) struct Stores {
    /// Each that was there, by its mark; none where it could be given none.
    began: BTreeMap<String, Option<String>>,
    /// Those that are not the ones that agreed.
    lost: BTreeSet<String>,
}

impl Stores {
    /// Looks at each, before anything in them is, and gives one that has no mark yet a mark: a folder that is another by the end is known
    /// by it. `items` is what was agreed. What was agreed before there were marks is marked and written down now, so that a folder that
    /// goes while this sync runs is known even if it never ends.
    ///
    /// # Errors
    ///
    /// The marks could not be written down.
    pub fn begin(root: &DataRoot, items: &Map<String, Version>) -> Result<Self, String> {
        let mut agreed = agreed(root);
        let lost = agreed.iter().filter(|(folder, mark)| mark_of(root, folder).as_ref() != Some(*mark));
        let mut lost: BTreeSet<String> = lost.map(|(folder, _)| folder.clone()).collect();
        let unmarked: Vec<String> = held(items).into_iter().filter(|folder| !agreed.contains_key(folder)).collect();
        // A folder that is not there at all is lost whatever was agreed; but Kotlin's Forget everything took Ai's own away whole.
        lost.extend(unmarked.iter().filter(|folder| !folder.starts_with("ai/") && !is_there(root, folder)).cloned());
        let mut there: Vec<String> = Vec::new();
        for (folder, _) in FOLDERS.iter().filter(|(folder, _)| is_there(root, folder)) {
            there.push((*folder).to_string());
            if SEVERAL.contains(folder) {
                let inside = root.list(folder).unwrap_or_default().into_iter();
                let inside = inside.filter(|name| !name.starts_with('.') && travels(folder, &format!("{name}/x.json")));
                there.extend(inside.map(|name| format!("{folder}/{name}")).filter(|at| is_there(root, at)));
            }
        }
        let marked = |folder: String| {
            let mark = mark_of(root, &folder).or_else(|| put_mark(root, &folder));
            (folder, mark)
        };
        let began: BTreeMap<String, Option<String>> = there.into_iter().map(marked).collect();
        let first = unmarked.into_iter().filter_map(|folder| Some((folder.clone(), began.get(&folder)?.clone()?)));
        let first: Vec<(String, String)> = first.collect();
        if !first.is_empty() {
            agreed.extend(first);
            keep(root, agreed)?;
        }
        Ok(Stores { began, lost })
    }

    /// Whether each is still the one that was there. Asked once what is in them was listed: of a folder that went in between, every file
    /// would be told as deleted in this very sync.
    pub fn stand(&self, root: &DataRoot) -> bool {
        self.began.iter().all(|(folder, mark)| is_there(root, folder) && *mark == mark_of(root, folder))
    }

    /// What was agreed of the files in a folder that is not the one that agreed, let go of. Whether there is such a folder.
    pub fn forget_lost(&self, state: &mut SyncState) -> bool {
        state.items.0.retain(|(path, _)| store_of(path).is_none_or(|folder| !self.lost.contains(&folder)));
        !self.lost.is_empty()
    }

    /// Whether every folder that holds something agreed has a mark that was.
    pub fn settled(root: &DataRoot, items: &Map<String, Version>) -> bool {
        let agreed = agreed(root);
        held(items).iter().all(|folder| agreed.contains_key(folder))
    }

    /// Marks each folder in which something was agreed anew, `next` in place of `was`, once the state is written: until then, and where a
    /// mark cannot be written, the folder is met afresh.
    ///
    /// # Errors
    ///
    /// What was agreed could not be written down, and nothing of it holds.
    pub fn write(
        &self,
        root: &DataRoot,
        was: &Map<String, Version>,
        next: &Map<String, Version>,
    ) -> Result<(), String> {
        let before = agreed(root);
        let old: HashMap<&str, &Version> = was.0.iter().map(|(path, v)| (path.as_str(), v)).collect();
        let new: HashMap<&str, &Version> = next.0.iter().map(|(path, v)| (path.as_str(), v)).collect();
        let moved = new.iter().filter(|(path, v)| old.get(*path) != Some(*v)).map(|(path, _)| *path);
        let moved: BTreeSet<String> =
            moved.chain(old.keys().copied().filter(|path| !new.contains_key(path))).filter_map(store_of).collect();
        let folders = held(next);
        let mark = |folder: String| {
            // One that stood here as the sync began is still that one, or it is lost.
            let same = self.began.get(&folder).is_none_or(|began| began.is_some() && *began == mark_of(root, &folder));
            let holds = before.get(&folder).is_some_and(|mark| Some(mark) == mark_of(root, &folder).as_ref());
            let mark = if !same || !is_there(root, &folder) {
                None
            } else if holds && !moved.contains(&folder) {
                before.get(&folder).cloned()
            } else {
                put_mark(root, &folder)
            };
            // One that no folder has.
            (folder, mark.unwrap_or_else(crate::library::new_id))
        };
        let all: BTreeMap<String, String> = folders.into_iter().map(mark).collect();
        if all == before {
            return Ok(());
        }
        keep(root, all)
    }
}
