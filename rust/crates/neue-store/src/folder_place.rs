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

use std::cell::{Cell, RefCell};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use neue_core::sync::sync::{BLOBS, DEVICES, SyncError, SyncStore};
use neue_core::sync::web_dav_store::ROOT;
use neue_profile::together::{Ahead, written};
use neue_profile::{in_its_place, system_words};

/// The most a file in the folder may be: as much as an answer from a server may.
pub const MOST: u64 = 200 * 1024 * 1024;

const GONE: &str = "The sync folder is not there any more. Choose it again in Settings › Data & offline › Device sync.";

/// `FileFolderStore`.
pub struct FolderPlace {
    folder: PathBuf,
    /// Whether what was chosen is the app's own folder and not the one it lies in; none until it was looked at.
    itself: Cell<Option<bool>>,
    /// The file of this device's own list, where it is known.
    list: Option<String>,
    ahead: RefCell<Ahead>,
    /// A word no other device has: of the files it writes ahead there.
    own: String,
}

/// How the name of a file ends that lies beside its place, waiting for its turn (`WholeBatch.LEFT`).
pub(crate) const LEFT: &str = ".ahead.tmp";

/// How long after it was written such a one is nobody's: one of today's may be another device's, at it now.
const A_DAY: Duration = Duration::from_hours(24);

impl FolderPlace {
    /// The place in `folder`, which the person chose.
    #[must_use]
    pub fn new(folder: &Path) -> Self {
        Self {
            folder: folder.to_path_buf(),
            itself: Cell::new(None),
            list: None,
            ahead: RefCell::default(),
            own: own(),
        }
    }

    /// The same, looked at by `device`, which stays in the set its own list is in.
    #[must_use]
    pub fn of(self, device: &str) -> Self {
        Self { list: list_of(device), ..self }
    }

    /// Where a file is written before it takes `path`'s place, under a name no other device writes to: another may be at the same
    /// content in the same folder, on a share, and one of two took the other's half-written file.
    fn beside(&self, path: &Path) -> Option<PathBuf> {
        Some(path.with_file_name(format!(".{}.{}{LEFT}", path.file_name()?.to_str()?, self.own)))
    }

    /// On another device the app's own folder is what the shared one shows, and whoever chose that got a second set inside it, which no other
    /// device ever met (LATER 66). One that is of a second set by now goes on with it.
    fn is_ours(&self) -> bool {
        self.itself.get().unwrap_or_else(|| {
            let has = |name: &str| self.folder.join(name).is_dir();
            let ours = self.chosen_is_set()
                && (!has(ROOT)
                    || self.list.as_ref().is_some_and(|list| {
                        let listed = |folder: &Path| folder.join(DEVICES).join(list).is_file();
                        listed(&self.folder) && !listed(&self.folder.join(ROOT))
                    }));
            self.itself.set(Some(ours));
            ours
        })
    }

    /// Whether the folder that was chosen is a set of the app's by what is in it, whatever lies in it besides.
    fn chosen_is_set(&self) -> bool {
        let named = self.folder.file_name().is_some_and(|name| name == ROOT);
        is_set(named, &|name| self.folder.join(name).is_dir())
    }

    /// Where `name`'s file is, its parts plain names. Each folder on the way down from the person's own is a real one.
    fn at(&self, name: &str) -> Result<PathBuf, SyncError> {
        plain(name)?;
        if !self.folder.is_dir() {
            return Err(SyncError::said(GONE));
        }
        let mut at = self.folder.clone();
        let root = (!self.is_ours()).then_some(ROOT);
        for part in root.into_iter().chain(name.split('/')) {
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

/// This device is of a set that has another inside it ([`SyncStore::beside`]).
pub(crate) const OUTER: &str = "outer";
/// Or of the one inside.
pub(crate) const INNER: &str = "inner";

/// Whether a folder is the app's own, by its name, or, called otherwise, by what is in it: the devices' lists and what they name. Where another
/// set lies in it, it is so only to a device whose own list is in this one and not in that: an older app makes such a second one.
pub(crate) fn is_set(named: bool, has: &dyn Fn(&str) -> bool) -> bool {
    has(DEVICES) && (named || has(BLOBS))
}

/// What `device`'s own list is called, where it has a name.
pub(crate) fn list_of(device: &str) -> Option<String> {
    let list = format!("{device}.json");
    (!device.is_empty() && !device.contains('/') && plain(&list).is_ok()).then_some(list)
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

fn own() -> String {
    use std::hash::{BuildHasher, RandomState};
    format!("{:016x}", RandomState::new().hash_one(std::process::id()))
}

/// Whether `name` is a file an app of ours was writing there: under its device's own word, or as those before Kotlin's 1.3.8 called it,
/// by the file's name alone. Another program's in the folder is not (Syncthing's begin with its name).
fn half_of_ours(name: &str) -> bool {
    let Some(name) = name.strip_prefix('.') else { return false };
    let old = |name: &str| {
        let hash = name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        hash || name.strip_suffix(".json").is_some_and(|id| !id.is_empty() && !id.contains('.'))
    };
    name.ends_with(LEFT) || name.strip_suffix(".tmp").is_some_and(old)
}

/// Whether `entry` was left by a sync that was ended.
fn left(entry: &fs::DirEntry) -> bool {
    let old = |meta: fs::Metadata| meta.modified().ok().and_then(|at| at.elapsed().ok()).is_some_and(|ago| ago > A_DAY);
    entry.file_name().to_str().is_some_and(half_of_ours) && entry.metadata().is_ok_and(old)
}

/// One left by a sync that was cut off, or a link in its place, goes first.
fn clear(beside: &Path) -> io::Result<()> {
    match fs::remove_file(beside) {
        Err(e) if !absent(&e) => Err(e),
        _ => Ok(()),
    }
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
            if left(&entry) {
                let _ = fs::remove_file(entry.path());
                continue;
            }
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

    fn near(&self) -> bool {
        true
    }

    fn beside(&self) -> Option<&'static str> {
        let holds_one = |folder: &Path| folder.join(ROOT).join(DEVICES).is_dir();
        let ours = self.is_ours();
        let outer = if ours { holds_one(&self.folder) } else { holds_one(&self.folder.join(ROOT)) };
        if outer { Some(OUTER) } else { (!ours && self.chosen_is_set()).then_some(INNER) }
    }

    fn ahead(&self, files: Vec<(String, Vec<u8>)>) {
        let files = files.into_iter().filter_map(|(name, bytes)| {
            // What cannot be is said by `write`, and so is a folder that is gone, which is never made again.
            let path = self.at(&name).ok()?;
            path.parent().and_then(|folder| fs::create_dir_all(folder).ok())?;
            let beside = self.beside(&path)?;
            Some((path, beside, bytes))
        });
        self.ahead.borrow_mut().write(files.collect());
    }

    fn settle(&self) {
        self.ahead.borrow_mut().settle();
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let path = self.at(name)?;
        let (Some(folder), Some(beside)) = (path.parent(), self.beside(&path)) else {
            return Err(SyncError::Fault(format!("{name} is no file's name")));
        };
        let mut ahead = self.ahead.borrow_mut();
        let there = ahead.take(&path, bytes).is_some_and(|whole| {
            let put = in_its_place(&whole, &path).is_ok();
            if !put {
                let _ = fs::remove_file(whole);
            }
            put
        });
        if !there {
            let put = fs::create_dir_all(folder)
                .and_then(|()| clear(&beside))
                .and_then(|()| written(&beside, bytes))
                .and_then(|()| in_its_place(&beside, &path));
            put.map_err(|e| {
                let _ = fs::remove_file(&beside);
                unsaved(&e)
            })?;
        }
        ahead.named(&path);
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<(), SyncError> {
        match fs::remove_file(self.at(name)?) {
            Err(e) if !absent(&e) => Err(unsaved(&e)),
            _ => Ok(()),
        }
    }
}
