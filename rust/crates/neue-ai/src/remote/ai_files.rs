//! `AiFiles`, as the remote and what stands behind it at the desk read and write it: the files under Ai's folder in the data
//! folder, each checked to be inside it, and none written half.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_profile::STORE_MARK;
use neue_profile::together::Together;
use neue_profile::{DataRoot, Refusal};

use super::Files;

/// Ai's folder in the data folder.
const FOLDER: &str = "ai";

/// Said of what the disk would not take: to a phone too, so never with where the person's files are.
fn unwritten(_: Refusal) -> String {
    "It could not be written to this computer's disk.".to_string()
}

/// `FileUnread`: said of a write over a file that is there and did not read, whose words would be lost.
const UNREAD: &str = "What stands there could not be read just now, so nothing is written over it. Try again.";

/// The files under Ai's folder.
///
/// One whose last read failed is not written over (`AiFiles.write`): what was made of it was made of nothing. It is the last
/// guard, and not the first: whoever stands on a file asks [`super::kept`], and does not begin.
#[derive(Debug, Clone)]
pub struct AiFiles {
    root: DataRoot,
    unread: Arc<Mutex<BTreeSet<String>>>,
}

impl AiFiles {
    /// Those of the data folder `root`.
    #[must_use]
    pub fn new(root: DataRoot) -> Self {
        Self { root, unread: Arc::default() }
    }

    fn unread(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.unread.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn at(path: &str) -> String {
        format!("{FOLDER}/{path}")
    }

    fn folder(&self, path: &str) -> Result<(), String> {
        self.root.create_dir(path.rsplit_once('/').map_or(FOLDER, |(folder, _)| folder)).map_err(unwritten)
    }
}

impl Files for AiFiles {
    fn read(&self, path: &str) -> Option<String> {
        // As Kotlin's `readText` reads: a byte that is no letter spoils that letter, and not the file.
        let read = self.root.read(&Self::at(path)).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        if read.is_none() && !self.is_none(path) {
            self.unread().insert(path.to_string());
        } else {
            self.unread().remove(path);
        }
        read
    }

    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
        let at = Self::at(path);
        self.root.file_path(&at).map_err(unwritten)?;
        let there = !self.root.is_none(&at);
        if there && text.is_some() && self.unread().contains(path) {
            return Err(UNREAD.to_string());
        }
        let done = match text {
            Some(text) => {
                self.folder(&at)?;
                self.root.write(&at, text.as_bytes())
            }
            None if there => self.root.remove_file(&at),
            None => Ok(()),
        };
        done.map_err(unwritten)
    }

    fn write_all(&self, files: &[(String, String)]) -> Result<(), String> {
        let files: Vec<(&str, String)> = files.iter().map(|(path, text)| (text.as_str(), Self::at(path))).collect();
        if files.iter().any(|(_, at)| !self.root.is_none(at) && self.unread().contains(&at[FOLDER.len() + 1..])) {
            return Err(UNREAD.to_string());
        }
        let mut together = Together::new(&self.root);
        together.ahead(files.iter().map(|(text, at)| (at.as_str(), text.as_bytes().to_vec())));
        for (text, at) in &files {
            self.folder(at)?;
            together.write(at, text.as_bytes()).map_err(unwritten)?;
        }
        together.settle();
        Ok(())
    }

    fn size(&self, path: &str) -> Option<u64> {
        self.root.size(&Self::at(path)).ok()
    }

    fn is_none(&self, path: &str) -> bool {
        self.root.is_none(&Self::at(path))
    }

    fn changed(&self, path: &str) -> Option<i64> {
        let (_, at) = self.root.stamp(&Self::at(path)).ok()?;
        i64::try_from(at.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).ok()
    }

    fn list(&self, folder: &str) -> Vec<String> {
        self.root.list(&Self::at(folder)).unwrap_or_default()
    }

    fn remove_folder(&self, folder: &str) {
        if let Ok(path) = self.root.file_to_write(&Self::at(folder)) {
            // Sync's mark stays, and with it the folder: one without it would be taken for lost, and brought back.
            for name in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                if name.file_name() != STORE_MARK {
                    let folder = name.file_type().is_ok_and(|kind| kind.is_dir());
                    let _ =
                        if folder { std::fs::remove_dir_all(name.path()) } else { std::fs::remove_file(name.path()) };
                }
            }
            let _ = std::fs::remove_dir(path);
        }
    }

    fn remove_empty(&self, folder: &str) {
        if let Ok(path) = self.root.file_to_write(&Self::at(folder)) {
            // The system refuses it for one that holds anything.
            let _ = std::fs::remove_dir(path);
        }
    }

    fn is_folder(&self, folder: &str) -> bool {
        self.root.file_path(&Self::at(folder)).is_ok_and(|path| path.is_dir())
    }

    fn append_line(&self, path: &str, line: &str) -> Result<(), String> {
        let at = Self::at(path);
        self.folder(&at)?;
        self.root.append_line(&at, line.as_bytes()).map_err(unwritten)
    }

    fn append(&self, path: &str, line: &str) -> Result<(), String> {
        let at = Self::at(path);
        self.folder(&at)?;
        self.root.append_entry(&at, line.as_bytes()).map_err(unwritten)
    }
}
