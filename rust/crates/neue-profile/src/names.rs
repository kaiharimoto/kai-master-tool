//! The names a disk has as they are written (`FolderNames.kt`). Windows' disks and a Mac's have one file for `Readme.md` and
//! `README.md`, where a tablet's and Linux's have two: there a file can be asked for by a name it does not have, and be written over or
//! removed by it.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;

use crate::{DataRoot, Refusal};

/// For one sync or one restore: each folder is listed once, and only where it matters.
#[derive(Debug, Default)]
pub struct Names {
    /// Whether every disk is taken for one that has one file for both: for a test.
    folds: bool,
    held: RefCell<HashMap<String, HashSet<String>>>,
}

impl Names {
    /// As the disk itself has them, or as one that does not tell capitals apart.
    #[must_use]
    pub fn new(folds: bool) -> Self {
        Self { folds, ..Self::default() }
    }

    /// Whether another file than `relative` is what the disk has by that name, or by a folder's on the way to it. A folder of another
    /// spelling with no file in it is in nobody's way: with `clear` it is given the name asked for.
    ///
    /// # Errors
    ///
    /// The wall refuses the path, or a folder on the way cannot be listed.
    pub fn other(&self, root: &DataRoot, relative: &str, clear: bool) -> Result<bool, Refusal> {
        let ends = relative.match_indices('/').map(|(at, _)| at).chain([relative.len()]);
        let mut folder = "";
        for end in ends {
            let (path, name) = (&relative[..end], relative[folder.len()..end].trim_start_matches('/'));
            if !self.lists(root, folder, name)? {
                let same = |held: &String| held.to_lowercase() == name.to_lowercase();
                let there = if self.folds {
                    self.find(folder, same).is_some()
                } else {
                    fs::symlink_metadata(root.file_path(path)?).is_ok()
                };
                if !there {
                    return Ok(false);
                }
                // One made since the folder was listed is listed now.
                self.held.borrow_mut().remove(folder);
                if !self.lists(root, folder, name)? {
                    let own = self.find(folder, same).unwrap_or_else(|| name.to_string());
                    let own = if folder.is_empty() { own } else { format!("{folder}/{own}") };
                    let is_folder = fs::symlink_metadata(root.file_path(&own)?).is_ok_and(|at| at.is_dir());
                    if end == relative.len() || !is_folder || !root.files(&own)?.is_empty() {
                        return Ok(true);
                    }
                    if !clear {
                        return Ok(false);
                    }
                    // In two steps: to the disk the name asked for is there already.
                    let between = format!("{path}.renamed-{}.tmp", std::process::id());
                    root.rename(&own, &between).and_then(|()| root.rename(&between, path))?;
                    self.held.borrow_mut().clear();
                }
            }
            folder = path;
        }
        Ok(false)
    }

    fn lists(&self, root: &DataRoot, folder: &str, name: &str) -> Result<bool, Refusal> {
        if let Some(names) = self.held.borrow().get(folder) {
            return Ok(names.contains(name));
        }
        let names: HashSet<String> =
            if folder.is_empty() { root.top() } else { root.list(folder) }?.into_iter().collect();
        let listed = names.contains(name);
        self.held.borrow_mut().insert(folder.to_string(), names);
        Ok(listed)
    }

    fn find(&self, folder: &str, same: impl Fn(&String) -> bool) -> Option<String> {
        self.held.borrow().get(folder)?.iter().find(|held| same(held)).cloned()
    }

    /// `relative` was written.
    pub fn made(&self, relative: &str) {
        let mut held = self.held.borrow_mut();
        let ends = relative.match_indices('/').map(|(at, _)| at).chain([relative.len()]);
        let mut folder = "";
        for end in ends {
            if let Some(names) = held.get_mut(folder) {
                names.insert(relative[folder.len()..end].trim_start_matches('/').to_string());
            }
            folder = &relative[..end];
        }
    }

    /// `relative` was removed.
    pub fn gone(&self, relative: &str) {
        let (folder, name) = relative.rsplit_once('/').unwrap_or(("", relative));
        if let Some(names) = self.held.borrow_mut().get_mut(folder) {
            names.remove(name);
        }
    }
}
