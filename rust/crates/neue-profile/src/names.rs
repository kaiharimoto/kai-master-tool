//! The names a disk has as they are written (`FolderNames.kt`). Windows' disks and a Mac's have one file for `Readme.md` and
//! `README.md`, where a tablet's and Linux's have two: there a file can be asked for by a name it does not have, and be written over or
//! removed by it.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::fs;

use crate::{DataRoot, Refusal};

/// For one sync or one restore: each folder is listed once, and only where it matters, however many files of it are asked for.
#[derive(Debug, Default)]
pub struct Names {
    /// Whether every disk is taken for one that has one file for both: for a test.
    folds: bool,
    held: RefCell<HashMap<String, HashSet<String>>>,
    /// The folders asked for by a spelling they do not have, each with the one it has: they hold files, and so stand in the way.
    stand: RefCell<HashMap<String, String>>,
    /// How many folders were listed.
    listings: Cell<usize>,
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
            if self.stand.borrow().contains_key(path) {
                return Ok(true);
            }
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
                    if end == relative.len() || !is_folder {
                        return Ok(true);
                    }
                    if self.files(root, &own)? {
                        self.stand.borrow_mut().insert(path.to_string(), own);
                        return Ok(true);
                    }
                    if !clear {
                        return Ok(false);
                    }
                    // In two steps: to the disk the name asked for is there already.
                    let between = format!("{path}.renamed-{}.tmp", std::process::id());
                    root.rename(&own, &between).and_then(|()| root.rename(&between, path))?;
                    self.held.borrow_mut().clear();
                    self.stand.borrow_mut().clear();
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
        let names: HashSet<String> = self.list(root, folder)?.into_iter().collect();
        let listed = names.contains(name);
        self.held.borrow_mut().insert(folder.to_string(), names);
        Ok(listed)
    }

    fn list(&self, root: &DataRoot, folder: &str) -> Result<Vec<String>, Refusal> {
        self.listings.set(self.listings.get() + 1);
        if folder.is_empty() { root.top() } else { root.list(folder) }
    }

    /// Whether `folder` has a file in it, at any depth, as [`DataRoot::files`] tells them: looked for no further than the first.
    #[allow(clippy::case_sensitive_file_extension_comparisons)] // As they are written: case for case.
    fn files(&self, root: &DataRoot, folder: &str) -> Result<bool, Refusal> {
        let mut folders = vec![folder.to_string()];
        while let Some(folder) = folders.pop() {
            let path = root.file_path(&folder)?;
            for name in self.list(root, &folder)? {
                if name.starts_with('.') || name.contains(".writing-") {
                    continue;
                }
                // Looked at as it stands in its folder, before the wall resolves it: a link is passed by, wherever it points.
                match fs::symlink_metadata(path.join(&name)) {
                    Ok(at) if at.is_dir() => folders.push(format!("{folder}/{name}")),
                    Ok(at) if at.is_file() && !name.ends_with(".tmp") => return Ok(true),
                    _ => {}
                }
            }
        }
        Ok(false)
    }

    /// How many folders were listed so far: what a test counts.
    #[must_use]
    pub fn listings(&self) -> usize {
        self.listings.get()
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
        // The folder it was in may be empty now.
        let inside = |own: &str| relative.strip_prefix(own).is_some_and(|rest| rest.starts_with('/'));
        self.stand.borrow_mut().retain(|_, own| !inside(own));
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    use super::*;

    /// A folder of many files renamed in its capitals alone elsewhere: each of its files is asked for by the new name while the old one
    /// stands. The folder is looked at once, and again once one of its files is gone.
    #[test]
    fn a_folder_of_many_files_is_looked_at_once() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        root.create_dir("world/w/files/notes/deep").expect("made");
        let files = |folder: &str| (0..300).map(|n| format!("world/w/files/{folder}/{n}.md")).collect::<Vec<_>>();
        let old = files("notes");
        for file in &old {
            root.write(file, b"made up").expect("written");
        }
        let names = Names::new(true);
        for _ in 0..3 {
            for file in files("Notes") {
                assert!(names.other(&root, &file, true).expect("asked"), "{file}");
            }
        }
        assert!(names.listings() < 12, "{}", names.listings());
        // One gone at a time: what stands is looked at again, and is in nobody's way with the last.
        for (n, file) in old.iter().enumerate() {
            assert!(!names.other(&root, file, false).expect("asked"), "it is here by its own name");
            root.remove_file(file).expect("gone");
            names.gone(file);
            let now = names.other(&root, "world/w/files/Notes/0.md", false).expect("asked");
            assert_eq!(now, n + 1 < old.len(), "{file}");
        }
        assert!(!names.other(&root, "world/w/files/Notes/0.md", true).expect("asked"));
        assert_eq!(root.list("world/w/files").expect("listed"), ["Notes"]);
        let before = names.listings();
        for file in files("Notes") {
            assert!(!names.other(&root, &file, true).expect("asked"), "{file}");
            root.write(&file, b"made up").expect("written");
            names.made(&file);
        }
        assert!(names.listings() - before < 6, "{}", names.listings() - before);
    }

    /// A link is no file of the folder it stands in, wherever it points: out of the data folder too, which the wall would refuse.
    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_data_folder_is_in_nobodys_way() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        root.create_dir("world/w/files/notes").expect("made");
        let outside = dir.path().join("outside.md");
        fs::write(&outside, b"made up").expect("written");
        let link = root.file_path("world/w/files/notes").expect("inside").join("0.md");
        std::os::unix::fs::symlink(&outside, link).expect("linked");
        assert_eq!(Names::new(true).other(&root, "world/w/files/Notes/0.md", false).ok(), Some(false));
    }

    /// A folder of nothing but empty folders gives way to a file of its name. One with a link in it does not: neither the link nor what
    /// it points to is touched (B1081).
    #[cfg(unix)]
    #[test]
    fn a_folder_with_a_link_in_it_is_not_emptied_for_a_file() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        root.create_dir("world/w/files/notes/deep").expect("made");
        let outside = dir.path().join("outside");
        fs::create_dir_all(outside.join("empty")).expect("made");
        let link = root.file_path("world/w/files/notes").expect("inside").join("link");
        std::os::unix::fs::symlink(&outside, &link).expect("linked");
        for clear in [false, true] {
            assert_eq!(root.no_place("world/w/files/notes", clear).ok(), Some(true));
        }
        assert!(fs::symlink_metadata(&link).expect("there").is_symlink() && outside.join("empty").is_dir());
        assert!(link.with_file_name("deep").is_dir());
        fs::remove_file(&link).expect("gone");
        assert_eq!(root.no_place("world/w/files/notes", true).ok(), Some(false));
        assert_eq!(root.list("world/w/files").expect("listed"), Vec::<String>::new());
    }
}
