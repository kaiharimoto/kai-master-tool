//! When this device first saw each item as it is (`NeueSyncLocal.kt`'s `SeenTimes`): what stands for "last changed" where the
//! thing itself keeps no time (the settings, Prep, Ai's guides), and a file's hash kept with its size and its time, so one that
//! did not change is not read again every sync. Kept in `sync/seen.json`, in Kotlin's own shape.

use std::fs::Metadata;
use std::rc::Rc;
use std::time::UNIX_EPOCH;

use neue_core::kotlinx::Map;
use neue_core::kotlinx_class;
use neue_core::sync::sha256;
use neue_core::sync::sync::{self, LocalItem, SyncError};
use neue_profile::DataRoot;

use super::stores::held_text;

/// Where it is kept.
const FILE: &str = "sync/seen.json";

kotlinx_class! {
    /// `SeenTimes.Seen`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Seen {
        /// Its content's hash.
        "hash" => pub hash: String,
        /// When it was first seen so.
        "at" => pub at: i64,
        /// A file's size, or -1.
        "size" => pub size: i64 = -1,
        /// A file's own time, or -1.
        "modified" => pub modified: i64 = -1,
        /// A conversation this app has read as it is and found to be no seat's (`Items::seat`). Not Kotlin's, which reads each
        /// at every sync.
        "open" => pub open: bool = false,
    }
}

/// The time, in milliseconds.
pub(super) type Clock = Rc<dyn Fn() -> i64>;

/// `SeenTimes`.
pub(crate) struct SeenTimes {
    root: DataRoot,
    clock: Clock,
    map: std::collections::HashMap<String, Seen>,
    /// Whether it moved since it was last written.
    dirty: bool,
}

impl SeenTimes {
    /// As it was last kept; empty where there is none or it says nothing, and each thing is seen anew.
    ///
    /// # Errors
    ///
    /// It is held by another program. Taken for none, a setting changed here long ago would pass for one changed just now (B1424).
    pub fn read(root: &DataRoot, clock: Clock) -> Result<Self, SyncError> {
        let text = held_text(root, FILE).map_err(SyncError::Said)?;
        let kept = text.and_then(|text| sync::decode::<Map<String, Seen>>(&text).ok()).unwrap_or_default();
        Ok(Self { root: root.clone(), clock, map: kept.0.into_iter().collect(), dirty: false })
    }

    /// `at(path, hash)`: when `path` was first seen holding `hash`, which is now when it is new.
    pub fn at(&mut self, path: &str, hash: &str) -> i64 {
        if let Some(seen) = self.map.get(path).filter(|seen| seen.hash == hash) {
            return seen.at;
        }
        self.agree(path, hash)
    }

    /// `agree(path, bytes)`: what this device holds after it took another's version, seen as of now.
    pub fn agree(&mut self, path: &str, hash: &str) -> i64 {
        let at = (self.clock)();
        self.map.insert(path.to_string(), Seen { hash: hash.to_string(), at, size: -1, modified: -1, open: false });
        self.dirty = true;
        at
    }

    /// `forget(path)`.
    pub fn forget(&mut self, path: &str) {
        self.dirty |= self.map.remove(path).is_some();
    }

    /// `file(path, f)`: the file kept at `at` as the item `path`, its hash read again only when its size or its time moved.
    /// `meta` is what its folder said of it as it was listed.
    pub fn file(&mut self, path: &str, at: &str, meta: &Metadata) -> Result<LocalItem, SyncError> {
        let (size, modified) = (i64::try_from(meta.len()).unwrap_or(i64::MAX), changed(meta));
        let root = self.root.clone();
        let place = at.to_string();
        let bytes = Rc::new(move || read(&root, &place));
        if let Some(seen) = self.map.get(path).filter(|seen| (seen.size, seen.modified) == (size, modified)) {
            return Ok(LocalItem { hash: seen.hash.clone(), at: modified, bytes });
        }
        let hash = sha256::hex(&bytes()?);
        self.map.insert(path.to_string(), Seen { hash: hash.clone(), at: modified, size, modified, open: false });
        self.dirty = true;
        Ok(LocalItem { hash, at: modified, bytes })
    }

    /// Whether the conversation `path`, listed as `meta`, was found to be no seat's as it is.
    pub fn open(&self, path: &str, meta: &Metadata) -> bool {
        let size = i64::try_from(meta.len()).unwrap_or(i64::MAX);
        self.map.get(path).is_some_and(|seen| seen.open && (seen.size, seen.modified) == (size, changed(meta)))
    }

    /// It was found to be, by these `bytes` of it.
    pub fn opened(&mut self, path: &str, bytes: &[u8], meta: &Metadata) {
        let (size, modified) = (i64::try_from(meta.len()).unwrap_or(i64::MAX), changed(meta));
        let seen = Seen { hash: sha256::hex(bytes), at: modified, size, modified, open: true };
        self.map.insert(path.to_string(), seen);
        self.dirty = true;
    }

    /// `save()`: kept, when it moved. A file that cannot be is made again by the next sync.
    pub fn save(&mut self) {
        if !self.dirty {
            return;
        }
        let map = Map(self.map.iter().map(|(path, seen)| (path.clone(), seen.clone())).collect());
        let Ok(text) = sync::encode(&map) else { return };
        let kept = self.root.create_dir("sync").and_then(|()| self.root.write(FILE, text.as_bytes()));
        self.dirty = kept.is_err();
    }
}

/// A file of this device's own, whole.
pub(super) fn read(root: &DataRoot, at: &str) -> Result<Vec<u8>, SyncError> {
    root.read(at).map_err(|why| SyncError::Fault(why.to_string()))
}

/// When a file was last changed, in milliseconds.
pub(super) fn changed(meta: &Metadata) -> i64 {
    let modified = meta.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok());
    modified.map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(0))
}
