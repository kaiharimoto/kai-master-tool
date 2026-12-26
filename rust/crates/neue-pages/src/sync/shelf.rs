//! What another device sent that this one cannot hold as it came: a deck, a web or a Prep written by a newer app in a shape
//! this one does not read, a kind of file this one does not know, or a document whose newer settings are lost as it is read.
//! Each is kept whole beside the library, and stands for the item in the next sync, so what this device has in its place, or
//! has nothing in its place of, is never sent back over it, nor taken for its deletion. What this device made of a document is
//! kept beside it: that tells what is changed here from what this version never knew, so an edit goes out with the newer app's
//! own settings in it still, and they are read once this app is brought up to date.
//!
//! Rust's own. Kotlin sends an unchanged document back without what it could not read, and takes a kind it does not know,
//! or a web it cannot read, for one deleted here (`docs/rust/BUGS.md`, B147 and beside it).

use neue_core::kotlinx::Map;
use neue_core::kotlinx_class;
use neue_core::sync::sha256;
use neue_core::sync::sync::{self, LocalItem, SyncError};
use neue_profile::DataRoot;

const FILE: &str = "sync/shelf.json";
const FOLDER: &str = "sync/shelf";

kotlinx_class! {
    /// One item on the shelf.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Shelved {
        /// What came: its hash, which is its name on the shelf.
        "hash" => pub hash: String,
        /// The hash of what this device holds in its place; empty for nothing.
        "held" => pub held: String = String::new(),
        /// When it came.
        "at" => pub at: i64 = 0,
        /// Nothing here was made of it: it does not read here, or its kind is not known.
        "unread" => pub unread: bool = false,
        /// The version of the app that could not.
        "by" => pub by: String = String::new(),
    }
}

/// The shelf.
pub(crate) struct Shelf {
    root: DataRoot,
    items: Vec<(String, Shelved)>,
    dirty: bool,
}

impl Shelf {
    /// The shelf as it was last kept.
    ///
    /// # Errors
    ///
    /// Its list is there and does not read. What is on it would be sent for deleted, so nothing is synced.
    pub fn read(root: &DataRoot) -> Result<Self, SyncError> {
        let items = match root.size(FILE) {
            Err(_) if !there(root) => Vec::new(),
            _ => {
                let text = root.read(FILE).ok().and_then(|bytes| String::from_utf8(bytes).ok());
                let kept = text.and_then(|text| sync::decode::<Map<String, Shelved>>(&text).ok());
                kept.ok_or_else(|| {
                    SyncError::said("What sync set aside on this device cannot be read (sync/shelf.json).")
                })?
                .0
            }
        };
        Ok(Self { root: root.clone(), items, dirty: false })
    }

    /// What is on it, by path.
    pub fn items(&self) -> &[(String, Shelved)] {
        &self.items
    }

    /// `bytes` put on it for `path`, and the document this device `made` of them, kept before this returns.
    pub fn put(&mut self, path: &str, bytes: &[u8], made: Option<&str>, item: Shelved) -> Result<(), SyncError> {
        let fault =
            |why: neue_profile::Refusal| SyncError::Said(format!("A file could not be kept on this device: {why}"));
        self.root.create_dir(FOLDER).map_err(fault)?;
        for (name, bytes) in [(&item.hash, Some(bytes)), (&item.held, made.map(str::as_bytes))] {
            let at = format!("{FOLDER}/{name}");
            if let Some(bytes) = bytes.filter(|_| self.root.size(&at).is_err()) {
                self.root.write(&at, bytes).map_err(fault)?;
            }
        }
        self.items.retain(|(p, _)| p != path);
        self.items.push((path.to_string(), item));
        self.dirty = true;
        self.save()
    }

    /// `path`'s taken off.
    pub fn take_off(&mut self, path: &str) {
        let before = self.items.len();
        self.items.retain(|(p, _)| p != path);
        self.dirty |= self.items.len() != before;
    }

    /// `path`'s bytes as they came.
    pub fn bytes(&self, item: &Shelved) -> Result<Vec<u8>, SyncError> {
        let bytes = super::seen::read(&self.root, &format!("{FOLDER}/{}", item.hash))?;
        if sha256::hex(&bytes) == item.hash {
            Ok(bytes)
        } else {
            Err(SyncError::Fault(format!("{} on the shelf is not what came", item.hash)))
        }
    }

    /// What this device made of `item` as it came; none for one put here before that was kept.
    pub fn made(&self, item: &Shelved) -> Option<Vec<u8>> {
        let bytes = self.root.read(&format!("{FOLDER}/{}", item.held)).ok()?;
        (sha256::hex(&bytes) == item.held).then_some(bytes)
    }

    /// `path`'s looked at by this `version` of the app.
    pub fn looked_at(&mut self, path: &str, version: &str) {
        for (_, item) in self.items.iter_mut().filter(|(p, item)| p == path && item.by != version) {
            item.by = version.to_string();
            self.dirty = true;
        }
    }

    /// It as the item a sync sees.
    pub fn item(&self, item: &Shelved) -> LocalItem {
        let (root, of) = (self.root.clone(), item.clone());
        let bytes = move || Self { root: root.clone(), items: Vec::new(), dirty: false }.bytes(&of);
        LocalItem { hash: item.hash.clone(), at: item.at, bytes: std::rc::Rc::new(bytes) }
    }

    /// Kept, when it moved; and what is on it no more is let go once the list no longer names it.
    pub fn save(&mut self) -> Result<(), SyncError> {
        if !self.dirty {
            return Ok(());
        }
        let text = sync::encode(&Map(self.items.clone()))?;
        let kept = self.root.write(FILE, text.as_bytes());
        kept.map_err(|why| SyncError::Said(format!("A file could not be kept on this device: {why}")))?;
        self.dirty = false;
        for name in self.root.list(FOLDER).unwrap_or_default() {
            if self.items.iter().all(|(_, item)| item.hash != name && item.held != name) {
                let _ = self.root.remove_file(&format!("{FOLDER}/{name}"));
            }
        }
        Ok(())
    }
}

/// Whether the shelf's list is there, read or not.
fn there(root: &DataRoot) -> bool {
    root.list("sync").is_ok_and(|names| names.iter().any(|name| name == "shelf.json"))
}
