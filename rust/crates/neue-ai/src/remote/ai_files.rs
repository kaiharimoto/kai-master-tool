//! `AiFiles`, as the remote and what stands behind it at the desk read and write it: the files under Ai's folder in the data
//! folder, each checked to be inside it, and none written half.

use neue_profile::{DataRoot, Refusal};

use super::Files;

/// Ai's folder in the data folder.
const FOLDER: &str = "ai";

/// Said of what the disk would not take: to a phone too, so never with where the person's files are.
fn unwritten(_: Refusal) -> String {
    "It could not be written to this computer's disk.".to_string()
}

/// The files under Ai's folder.
#[derive(Debug, Clone)]
pub struct AiFiles(DataRoot);

impl AiFiles {
    /// Those of the data folder `root`.
    #[must_use]
    pub fn new(root: DataRoot) -> Self {
        Self(root)
    }

    fn at(path: &str) -> String {
        format!("{FOLDER}/{path}")
    }

    fn folder(&self, path: &str) -> Result<(), String> {
        self.0.create_dir(path.rsplit_once('/').map_or(FOLDER, |(folder, _)| folder)).map_err(unwritten)
    }
}

impl Files for AiFiles {
    fn read(&self, path: &str) -> Option<String> {
        // As Kotlin's `readText` reads: a byte that is no letter spoils that letter, and not the file.
        self.0.read(&Self::at(path)).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
        let at = Self::at(path);
        let there = self.0.file_path(&at).map_err(unwritten)?.exists();
        let done = match text {
            Some(text) => {
                self.folder(&at)?;
                self.0.write(&at, text.as_bytes())
            }
            None if there => self.0.remove_file(&at),
            None => Ok(()),
        };
        done.map_err(unwritten)
    }

    fn size(&self, path: &str) -> Option<u64> {
        self.0.size(&Self::at(path)).ok()
    }

    fn list(&self, folder: &str) -> Vec<String> {
        self.0.list(&Self::at(folder)).unwrap_or_default()
    }

    fn remove_folder(&self, folder: &str) {
        if let Ok(path) = self.0.file_path(&Self::at(folder)) {
            let _ = std::fs::remove_dir_all(path);
        }
    }

    fn is_folder(&self, folder: &str) -> bool {
        self.0.file_path(&Self::at(folder)).is_ok_and(|path| path.is_dir())
    }

    fn append_line(&self, path: &str, line: &str) -> Result<(), String> {
        let at = Self::at(path);
        self.folder(&at)?;
        self.0.append_line(&at, line.as_bytes()).map_err(unwritten)
    }

    fn append(&self, path: &str, line: &str) -> Result<(), String> {
        let at = Self::at(path);
        self.folder(&at)?;
        self.0.append(&at, line.as_bytes()).map_err(unwritten)
    }
}
