//! A folder some other app already keeps in sync, as a place (`:neue`'s `sync/FolderStore.kt`): iCloud Drive, Dropbox,
//! `OneDrive`, Syncthing. The files go in a `NeueMasterTool` folder inside it, each written whole beside itself and then
//! moved into place, so the syncing app never sends half a file.
//!
//! What is in the folder came from other devices, and none of it is trusted: a name is a plain file's in a real folder of
//! this one, and a file is measured before it is read.
//!
//! Where it is not Kotlin's: a folder that cannot be read is an error, where Kotlin takes it for an empty one.
//!
//! Rust's own shape, held by `tests/folder_place.rs`.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use neue_core::sync::sync::{SyncError, SyncStore};
use neue_core::sync::web_dav_store::ROOT;
use neue_profile::{in_its_place, system_words};

/// The most a file in the folder may be: as much as an answer from a server may.
pub const MOST: u64 = 200 * 1024 * 1024;

const GONE: &str = "The sync folder is not there any more. Choose it again in Settings › Data & offline › Device sync.";

/// `FileFolderStore`.
pub struct FolderPlace {
    folder: PathBuf,
}

impl FolderPlace {
    /// The place in `folder`, which the person chose.
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self { folder: folder.to_path_buf() }
    }

    /// Where `name`'s file is, its parts plain names. Each folder on the way down from the person's own is a real one.
    fn at(&self, name: &str) -> Result<PathBuf, SyncError> {
        plain(name)?;
        if !self.folder.is_dir() {
            return Err(SyncError::said(GONE));
        }
        let mut at = self.folder.clone();
        for part in std::iter::once(ROOT).chain(name.split('/')) {
            if at != self.folder && is_link(&at)? {
                return Err(SyncError::said(
                    "The app's folder in the sync folder is a link to another place. Remove it.",
                ));
            }
            at.push(part);
        }
        Ok(at)
    }
}

/// Refuses a name whose parts are not all plain ones.
pub(crate) fn plain(name: &str) -> Result<(), SyncError> {
    let plain = |part: &str| {
        !part.is_empty() && !part.starts_with('.') && !part.contains(['\\', ':']) && !part.chars().any(char::is_control)
    };
    if name.split('/').all(plain) {
        return Ok(());
    }
    Err(SyncError::said("A name in the sync folder is not one the app writes. Check the sync folder."))
}

/// What is at `path` itself, a link not followed; none where nothing is.
fn there(path: &Path) -> Result<Option<fs::Metadata>, SyncError> {
    match fs::symlink_metadata(path) {
        Ok(meta) => Ok(Some(meta)),
        Err(e) if absent(&e) => Ok(None),
        Err(e) => Err(unread(&e)),
    }
}

fn is_link(path: &Path) -> Result<bool, SyncError> {
    Ok(there(path)?.is_some_and(|meta| meta.file_type().is_symlink()))
}

fn absent(e: &io::Error) -> bool {
    matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory)
}

fn unread(e: &io::Error) -> SyncError {
    SyncError::Said(format!("A file in the folder could not be read: {}", system_words(&e.to_string())))
}

fn unsaved(e: &io::Error) -> SyncError {
    SyncError::Said(format!("A file could not be saved in the sync folder: {}", system_words(&e.to_string())))
}

impl SyncStore for FolderPlace {
    fn label(&self) -> String {
        self.folder.display().to_string()
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        let folder = self.at(folder)?;
        if is_link(&folder)? {
            return Err(SyncError::said("The app's folder in the sync folder is a link to another place. Remove it."));
        }
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(e) if absent(&e) => return Ok(Vec::new()),
            Err(e) => return Err(unread(&e)),
        };
        let mut out = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|e| unread(&e))?;
            // A name that is no text is no name the app writes.
            let Some(name) = entry.file_name().to_str().map(str::to_string) else { continue };
            let half = Path::new(&name).extension().is_some_and(|end| end == "tmp");
            if !name.starts_with('.') && !half && entry.file_type().map_err(|e| unread(&e))?.is_file() {
                out.push(name);
            }
        }
        out.sort();
        Ok(out)
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        let path = self.at(name)?;
        let Some(meta) = there(&path)?.filter(fs::Metadata::is_file) else { return Ok(None) };
        let large =
            || SyncError::said("A file in the sync folder is too large to be the app's. Check the sync folder.");
        if meta.len() > MOST {
            return Err(large());
        }
        let mut bytes = Vec::new();
        File::open(&path).and_then(|f| f.take(MOST + 1).read_to_end(&mut bytes)).map_err(|e| unread(&e))?;
        // It grew as it was read.
        if bytes.len() as u64 > MOST { Err(large()) } else { Ok(Some(bytes)) }
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let path = self.at(name)?;
        let (Some(folder), Some(file)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
            return Err(SyncError::Fault(format!("{name} is no file's name")));
        };
        fs::create_dir_all(folder).map_err(|e| unsaved(&e))?;
        let beside = folder.join(format!(".{file}.tmp"));
        let whole = || {
            // One left by a sync that was cut off, or a link in its place, goes first.
            match fs::remove_file(&beside) {
                Err(e) if !absent(&e) => return Err(e),
                _ => {}
            }
            let mut out = File::options().write(true).create_new(true).open(&beside)?;
            out.write_all(bytes)?;
            out.sync_all()?;
            drop(out);
            in_its_place(&beside, &path)
        };
        whole().map_err(|e| {
            let _ = fs::remove_file(&beside);
            unsaved(&e)
        })
    }

    fn delete(&self, name: &str) -> Result<(), SyncError> {
        match fs::remove_file(self.at(name)?) {
            Err(e) if !absent(&e) => Err(unsaved(&e)),
            _ => Ok(()),
        }
    }
}
