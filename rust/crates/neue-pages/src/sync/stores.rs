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
use neue_core::sync::sync::{self, SyncState, Version};
use neue_profile::{Astray, DataRoot, Refusal, STORE_MARK};

use super::items::{FOLDERS, travels};

/// What was agreed, by folder.
const AGREED: &str = "sync/folders.json";
/// How often a file that is held is asked for, and how long after.
const TRIES: u32 = 3;
const TRY_AGAIN: std::time::Duration = std::time::Duration::from_millis(40);
/// `SyncStores.HELD`.
pub(super) const HELD: &str = "What was synced last could not be read on this device, so nothing was synced and nothing was changed. \
                               Another program may be holding it. Sync again.";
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

/// What a file the sync goes by says; none where there is none. One that another program holds is asked for again, and then the sync
/// ends: taken for none, what was edited here since would give way to what the place has (`docs/rust/BUGS.md`, B1417).
///
/// # Errors
///
/// It is held still ([`HELD`]).
pub(super) fn held_text(root: &DataRoot, at: &str) -> Result<Option<String>, String> {
    for again in 1..=TRIES {
        if root.is_none(at) {
            return Ok(None);
        }
        match root.read(at) {
            Ok(bytes) => return Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            // No program lets go of it: what is there has to be put right.
            Err(Refusal::Outside { .. }) => return Err(strayed(root, at).unwrap_or_else(|| HELD.to_string())),
            Err(_) => {}
        }
        if again < TRIES {
            std::thread::sleep(TRY_AGAIN);
        }
    }
    Err(HELD.to_string())
}

/// What to put right where a link, or a file with a second name, stands at `at` or on the way to it, which the app does not follow: it was
/// said to be held by another program, for ever, or to "leave the data folder" (B1760). None where it is neither.
pub(super) fn strayed(root: &DataRoot, at: &str) -> Option<String> {
    Some(match root.astray(at)? {
        Astray::Link(link) if FOLDERS.iter().any(|(folder, _)| *folder == link) => no_folder(&link),
        Astray::Link(link) => format!(
            "Put the file or folder itself back at \u{201c}{link}\u{201d} in the data folder. A link stands in its place, which Neue does not follow, so sync \
             has stopped. Nothing was changed."
        ),
        Astray::Names(file) => format!(
            "Put a plain copy in the place of \u{201c}{file}\u{201d} in the data folder. The file there has a second name elsewhere, as programs that save space \
             give it, so sync has stopped. Nothing was changed."
        ),
    })
}

/// Where a folder that travels is not there as one.
pub(super) fn no_folder(at: &str) -> String {
    format!(
        "Put the folder \u{201c}{at}\u{201d} back in the data folder. A link or a file stands in its place, so sync has stopped: going on \
         would delete what it holds on your other devices."
    )
}

/// The files a sync goes by that are there and cannot be read, for the log: what [`HELD`] says stops it names none.
pub(super) fn unreadable(root: &DataRoot) -> Vec<String> {
    let own = root.list("sync").unwrap_or_default().into_iter().map(|name| format!("sync/{name}"));
    let marks =
        FOLDERS.iter().filter(|(folder, _)| is_there(root, folder).is_ok_and(|there| there)).flat_map(|(folder, _)| {
            let inside = if SEVERAL.contains(folder) { root.list(folder).unwrap_or_default() } else { Vec::new() };
            let inside = inside.into_iter().map(move |name| format!("{folder}/{name}/{STORE_MARK}"));
            inside.chain([format!("{folder}/{STORE_MARK}")])
        });
    own.chain(marks).filter(|at| !root.is_none(at) && root.read(at).is_err()).collect()
}

/// The mark in the folder; none where it has none.
///
/// # Errors
///
/// It is there and cannot be read: the folder may be the one that agreed.
fn mark_of(root: &DataRoot, folder: &str) -> Result<Option<String>, String> {
    // One that is gone, or that something else stands in the place of, has none.
    if !is_there(root, folder)? {
        return Ok(None);
    }
    Ok(held_text(root, &format!("{folder}/{STORE_MARK}"))?.filter(|mark| !mark.is_empty()))
}

/// Whether `mark` is in the folder now.
pub(super) fn put_mark(root: &DataRoot, folder: &str, mark: &str) -> bool {
    root.write(&format!("{folder}/{STORE_MARK}"), mark.as_bytes()).is_ok()
}

/// Whether `mark` is one of `marks`: a folder is written down by two while it is marked anew.
fn knows(marks: &str, mark: &str) -> bool {
    marks.split(' ').any(|known| known == mark)
}

/// Whether there is such a folder. One of which nothing can be said now is asked for again, and then the sync ends: taken for one that went,
/// what was agreed of all in it would be let go of (B1417).
///
/// # Errors
///
/// Nothing can be said of it still ([`HELD`]).
fn is_there(root: &DataRoot, folder: &str) -> Result<bool, String> {
    for again in 1..=TRIES {
        if root.is_none(folder) {
            return Ok(false);
        }
        match root.file_path(folder) {
            Ok(at) => {
                if let Ok(there) = std::fs::symlink_metadata(at) {
                    return Ok(there.is_dir());
                }
            }
            // A link that leads out of the data folder is no folder here, and is named as what is in them is listed.
            Err(Refusal::Outside { .. }) => return Ok(false),
            Err(_) => {}
        }
        if again < TRIES {
            std::thread::sleep(TRY_AGAIN);
        }
    }
    Err(HELD.to_string())
}

/// The marks as they were agreed: none where there were none yet, and nothing where the file is there and says nothing that reads
/// (`docs/rust/BUGS.md`, B1100).
///
/// # Errors
///
/// As [`held_text`]'s: the sync does not begin.
fn known(root: &DataRoot) -> Result<Option<BTreeMap<String, String>>, String> {
    let Some(text) = held_text(root, AGREED)? else { return Ok(Some(BTreeMap::new())) };
    Ok(sync::decode::<Map<String, String>>(&text).ok().map(|marks| marks.0.into_iter().collect()))
}

/// The same for what comes after: what is not known then is only marked anew.
fn agreed(root: &DataRoot) -> BTreeMap<String, String> {
    known(root).ok().flatten().unwrap_or_default()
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
    /// The marks could not be written down, or another program holds them.
    pub fn begin(root: &DataRoot, items: &Map<String, Version>) -> Result<Self, String> {
        let known = known(root)?;
        let reads = known.is_some();
        let mut agreed = known.unwrap_or_default();
        let mut lost = BTreeSet::new();
        for (folder, marks) in &agreed {
            if !mark_of(root, folder)?.is_some_and(|mark| knows(marks, &mark)) {
                lost.insert(folder.clone());
            }
        }
        // Where the marks do not read, a folder that has none of its own went, and may stand there made anew: it would pass for one that
        // was emptied. One that has its mark is the one that agreed, and what was changed in it since is told on.
        if !reads {
            for folder in held(items) {
                if mark_of(root, &folder)?.is_none() {
                    lost.insert(folder);
                }
            }
        }
        let unmarked: Vec<String> = held(items).into_iter().filter(|folder| !agreed.contains_key(folder)).collect();
        // A folder that is not there at all is lost whatever was agreed; but Kotlin's Forget everything took those in Ai's away whole, and
        // never Ai's own.
        let ai = is_there(root, "ai")?;
        for folder in unmarked.iter().filter(|folder| !(ai && folder.starts_with("ai/"))) {
            if !is_there(root, folder)? {
                lost.insert(folder.clone());
            }
        }
        let mut there: Vec<String> = Vec::new();
        for (folder, _) in FOLDERS {
            if !is_there(root, folder)? {
                continue;
            }
            there.push(folder.to_string());
            if SEVERAL.contains(&folder) {
                let inside = root.list(folder).map_err(|_| HELD.to_string())?.into_iter();
                let inside = inside.filter(|name| !name.starts_with('.') && travels(folder, &format!("{name}/x.json")));
                for at in inside.map(|name| format!("{folder}/{name}")) {
                    if is_there(root, &at)? {
                        there.push(at);
                    }
                }
            }
        }
        let marked = |folder: String| {
            let mark = mark_of(root, &folder)?.or_else(|| {
                let mark = crate::library::new_id();
                put_mark(root, &folder, &mark).then_some(mark)
            });
            Ok((folder, mark))
        };
        let began = there.into_iter().map(marked).collect::<Result<BTreeMap<String, Option<String>>, String>>()?;
        let first = unmarked
            .into_iter()
            .filter(|_| reads)
            .filter_map(|folder| Some((folder.clone(), began.get(&folder)?.clone()?)));
        let first: Vec<(String, String)> = first.collect();
        if !first.is_empty() {
            agreed.extend(first);
            keep(root, agreed)?;
        }
        Ok(Stores { began, lost })
    }

    /// Whether each is still the one that was there. Asked once what is in them was listed: of a folder that went in between, every file
    /// would be told as deleted in this very sync.
    ///
    /// # Errors
    ///
    /// A mark cannot be read.
    pub fn stand(&self, root: &DataRoot) -> Result<bool, String> {
        for (folder, mark) in &self.began {
            if !is_there(root, folder)? || *mark != mark_of(root, folder)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// What was agreed of the files in a folder that is not the one that agreed, let go of. Whether there is such a folder.
    pub fn forget_lost(&self, state: &mut SyncState) -> bool {
        state.items.0.retain(|(path, _)| store_of(path).is_none_or(|folder| !self.lost.contains(&folder)));
        !self.lost.is_empty()
    }

    /// Whether every folder that holds something agreed has a mark that was, and one alone.
    pub fn settled(root: &DataRoot, items: &Map<String, Version>) -> bool {
        let agreed = agreed(root);
        held(items).iter().all(|folder| agreed.get(folder).is_some_and(|marks| !marks.contains(' ')))
    }

    /// Marks each folder in which something was agreed anew, `next` in place of `was`, once the state is written. Each is written down
    /// by the mark it has and by the one it is to have, then marked, then written down by its own alone: ended anywhere in between, or
    /// where a mark cannot be put in it, a folder is known for what it is. Taken for another, what was edited in it since would
    /// give way to what the place has. `every`: each is marked, since a sync that ended may have left any unmarked. `put` is
    /// [`put_mark`].
    ///
    /// # Errors
    ///
    /// What was agreed could not be written down.
    pub fn write(
        &self,
        root: &DataRoot,
        was: &Map<String, Version>,
        next: &Map<String, Version>,
        every: bool,
        put: impl Fn(&DataRoot, &str, &str) -> bool,
    ) -> Result<(), String> {
        let before = agreed(root);
        let old: HashMap<&str, &Version> = was.0.iter().map(|(path, v)| (path.as_str(), v)).collect();
        let new: HashMap<&str, &Version> = next.0.iter().map(|(path, v)| (path.as_str(), v)).collect();
        let moved = new.iter().filter(|(path, v)| old.get(*path) != Some(*v)).map(|(path, _)| *path);
        let moved: BTreeSet<String> =
            moved.chain(old.keys().copied().filter(|path| !new.contains_key(path))).filter_map(store_of).collect();
        // Each as it is to be written down at last, and those to be marked, by the mark they have and the new one.
        let (mut all, mut anew, mut made) = (BTreeMap::new(), Vec::new(), Vec::new());
        for folder in held(next) {
            let has = mark_of(root, &folder)?;
            // One that stood here as the sync began is still that one, or it is lost.
            let same = self.began.get(&folder).is_none_or(|began| *began == has);
            match has {
                Some(has) if same => {
                    if every || moved.contains(&folder) || !before.get(&folder).is_some_and(|marks| knows(marks, &has))
                    {
                        anew.push((folder.clone(), has.clone(), crate::library::new_id()));
                    }
                    all.insert(folder, has);
                }
                // Made by this sync; or one that could not be marked before. Until it has a mark it is as one from before the marks.
                None if same && is_there(root, &folder)? => made.push((folder, crate::library::new_id())),
                // A mark no folder has.
                _ => {
                    all.insert(folder, crate::library::new_id());
                }
            }
        }
        if !anew.is_empty() || !made.is_empty() {
            let mut both = all.clone();
            both.extend(anew.iter().map(|(folder, has, next)| (folder.clone(), format!("{has} {next}"))));
            keep(root, both)?;
            for (folder, next) in anew.into_iter().map(|(folder, _, next)| (folder, next)).chain(made) {
                if put(root, &folder, &next) {
                    all.insert(folder, next);
                }
            }
        }
        if all == before { Ok(()) } else { keep(root, all) }
    }
}
