//! A folder Android's picker granted, as a place (`TreeStore` in `:neue`'s `SyncPlatform.android.kt`): Syncthing's,
//! Nextcloud's, any provider's, reached by the documents' ids and never by a path. What the system does is behind
//! [`Documents`]; what is asked of it, and what is believed, is here.
//!
//! Where it is not Kotlin's, which writes straight into the file it means: a file is written beside itself and renamed, so an
//! app closed in the middle leaves no half of one under a blob's name, which no device would ever write again. A provider
//! that cannot rename is written to as Kotlin writes. One that keeps a file by another name than it was given is refused.
//!
//! Rust's own shape, held by `tests/tree_place.rs`.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use neue_core::sync::sync::{DEVICES, SyncError, SyncStore};
use neue_core::sync::web_dav_store::ROOT;

use crate::folder_place::{INNER, MOST, OUTER, is_set, list_of, plain};

const GONE: &str = "The sync folder can no longer be read. Choose it again in Settings › Data & offline › Device sync.";
const RENAMED: &str = "The sync folder keeps files by other names than the app gives them. Choose another folder.";

/// A document of the folder's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// What its provider knows it by.
    pub id: String,
    /// Its name as it is shown.
    pub name: String,
    /// Whether it is a folder.
    pub folder: bool,
}

/// What the system does with the documents of one granted folder. Each error is why, in a word for the person.
pub trait Documents {
    /// The granted folder's own id.
    ///
    /// # Errors
    ///
    /// The grant names none.
    fn root(&self) -> Result<String, String>;

    /// What is in the folder `id`.
    ///
    /// # Errors
    ///
    /// It cannot be read, or the grant was taken back.
    fn children(&self, id: &str) -> Result<Vec<Document>, String>;

    /// A folder or an empty file made in `parent`: as it was named, which may be otherwise than asked.
    ///
    /// # Errors
    ///
    /// It was not made.
    fn make(&self, parent: &str, name: &str, folder: bool) -> Result<Document, String>;

    /// The file `id`, whole; none where it is larger than `most`.
    ///
    /// # Errors
    ///
    /// It cannot be read.
    fn read(&self, id: &str, most: u64) -> Result<Option<Vec<u8>>, String>;

    /// The file `id` made to hold `bytes` and nothing else.
    ///
    /// # Errors
    ///
    /// They were not all written.
    fn write(&self, id: &str, bytes: &[u8]) -> Result<(), String>;

    /// The file `id` renamed: as it is known and named from now on.
    ///
    /// # Errors
    ///
    /// The provider cannot, or would not.
    fn rename(&self, id: &str, name: &str) -> Result<Document, String>;

    /// The document `id` taken away.
    ///
    /// # Errors
    ///
    /// It is still there.
    fn delete(&self, id: &str) -> Result<(), String>;
}

/// `folderLabel`: a granted folder as the picker showed it, by its own id: what comes after the storage it is in.
#[must_use]
pub fn label(root: &str) -> &str {
    let below = root.split_once(':').map_or(root, |(_, below)| below);
    if neue_core::kotlin::is_blank(below) { root } else { below }
}

/// `TreeStore`.
pub struct TreePlace<D> {
    label: String,
    documents: D,
    /// The file of this device's own list, where it is known.
    list: Option<String>,
    /// Each folder's children by name, read once: a provider may be a server.
    children: RefCell<HashMap<String, BTreeMap<String, Document>>>,
}

fn unread(why: &str) -> SyncError {
    SyncError::Said(format!("A file in the folder could not be read: {why}"))
}

fn unsaved(why: &str) -> SyncError {
    SyncError::Said(format!("A file could not be saved in the sync folder: {why}"))
}

/// A name's folder and its file's.
fn parts(name: &str) -> Result<(&str, &str), SyncError> {
    plain(name)?;
    Ok(name.rsplit_once('/').unwrap_or(("", name)))
}

impl<D: Documents> TreePlace<D> {
    /// The place in the granted folder `documents` are, said as `label`.
    pub fn new(label: String, documents: D) -> Self {
        Self { label, documents, list: None, children: RefCell::default() }
    }

    /// The same, looked at by `device`, which stays in the set its own list is in.
    #[must_use]
    pub fn of(self, device: &str) -> Self {
        Self { list: list_of(device), ..self }
    }

    /// Whether this device's own list is in the set that is the folder `at`.
    fn listed(&self, at: &str) -> Result<bool, SyncError> {
        let Some(list) = &self.list else { return Ok(false) };
        let Some(devices) = self.child(at, DEVICES)?.filter(|there| there.folder) else { return Ok(false) };
        Ok(self.child(&devices.id, list)?.is_some())
    }

    /// The document called `name` in the folder `parent`.
    fn child(&self, parent: &str, name: &str) -> Result<Option<Document>, SyncError> {
        self.within(parent, |all| all.get(name).cloned())
    }

    fn within<T>(&self, parent: &str, ask: impl FnOnce(&mut BTreeMap<String, Document>) -> T) -> Result<T, SyncError> {
        let mut children = self.children.borrow_mut();
        if !children.contains_key(parent) {
            let all = self.documents.children(parent).map_err(|_| SyncError::said(GONE))?;
            children.insert(parent.to_string(), all.into_iter().map(|one| (one.name.clone(), one)).collect());
        }
        Ok(ask(children.entry(parent.to_string()).or_default()))
    }

    /// A document made in `parent` under the very name asked.
    fn made(&self, parent: &str, name: &str, folder: bool) -> Result<Document, SyncError> {
        let made = self.documents.make(parent, name, folder).map_err(|why| unsaved(&why))?;
        self.kept(parent, name, made)
    }

    /// `document`, now `parent`'s, is refused and taken away where it is not called `name`.
    fn kept(&self, parent: &str, name: &str, document: Document) -> Result<Document, SyncError> {
        if document.name != name {
            // One that stays is a file no device reads.
            let _ = self.documents.delete(&document.id);
            return Err(SyncError::said(RENAMED));
        }
        self.within(parent, |all| all.insert(name.to_string(), document.clone()))?;
        Ok(document)
    }

    /// The granted folder's id, whether it is a set of the app's by what is in it, and whether it is the one this device uses: the app's own
    /// folder, chosen in place of the one it lies in, is used as it is (LATER 66).
    fn chosen(&self) -> Result<(String, bool, bool), SyncError> {
        let at = self.documents.root().map_err(|_| SyncError::said(GONE))?;
        let named = self.label.rsplit('/').next() == Some(ROOT);
        let set = self.within(&at, |all| is_set(named, &|name| all.get(name).is_some_and(|one| one.folder)))?;
        let ours = set
            && match self.child(&at, ROOT)?.filter(|inner| inner.folder) {
                None => true,
                Some(inner) => self.listed(&at)? && !self.listed(&inner.id)?,
            };
        Ok((at, set, ours))
    }

    /// Whether a set lies in the folder `at` under the app's name.
    fn holds_one(&self, at: &str) -> Result<bool, SyncError> {
        let Some(inner) = self.child(at, ROOT)?.filter(|there| there.folder) else { return Ok(false) };
        Ok(self.child(&inner.id, DEVICES)?.is_some_and(|there| there.folder))
    }

    /// [`SyncStore::beside`], where the folders can be read.
    fn two(&self) -> Result<Option<&'static str>, SyncError> {
        let (at, set, ours) = self.chosen()?;
        let used = if ours { Some(at) } else { self.child(&at, ROOT)?.map(|there| there.id) };
        if let Some(used) = used
            && self.holds_one(&used)?
        {
            return Ok(Some(OUTER));
        }
        Ok((set && !ours).then_some(INNER))
    }

    /// The folder at `path` under the app's own, made where `make` and it is missing.
    fn folder(&self, path: &str, make: bool) -> Result<Option<String>, SyncError> {
        let (mut at, _, ours) = self.chosen()?;
        for name in (!ours).then_some(ROOT).into_iter().chain(path.split('/').filter(|part| !part.is_empty())) {
            at = match self.child(&at, name)? {
                Some(there) if there.folder => there.id,
                Some(_) => return Err(SyncError::Said(format!("{name} in the sync folder is a file. Remove it."))),
                None if make => self.made(&at, name, true)?.id,
                None => return Ok(None),
            };
        }
        Ok(Some(at))
    }

    fn take_away(&self, parent: &str, document: &Document) -> Result<(), SyncError> {
        self.documents.delete(&document.id).map_err(|why| unsaved(&why))?;
        self.within(parent, |all| all.remove(&document.name))?;
        Ok(())
    }

    /// The file `name` in `parent` holds `bytes`, written straight into it as Kotlin does; one that fails half way is not
    /// left under its name where there was none before.
    fn straight(&self, parent: &str, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let there = self.child(parent, name)?;
        let at = match &there {
            Some(there) => there.clone(),
            None => self.made(parent, name, false)?,
        };
        self.documents.write(&at.id, bytes).map_err(|why| {
            if there.is_none() {
                let _ = self.take_away(parent, &at);
            }
            unsaved(&why)
        })
    }
}

impl<D: Documents> SyncStore for TreePlace<D> {
    fn label(&self) -> String {
        self.label.clone()
    }

    fn beside(&self) -> Option<&'static str> {
        self.two().ok().flatten()
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        plain(folder)?;
        let Some(at) = self.folder(folder, false)? else { return Ok(Vec::new()) };
        let half = |name: &str| Path::new(name).extension().is_some_and(|end| end == "tmp");
        let ours = |one: &&Document| !one.folder && !one.name.starts_with('.') && !half(&one.name);
        self.within(&at, |all| all.values().filter(ours).map(|one| one.name.clone()).collect())
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        let (folder, file) = parts(name)?;
        let Some(parent) = self.folder(folder, false)? else { return Ok(None) };
        let Some(there) = self.child(&parent, file)?.filter(|one| !one.folder) else { return Ok(None) };
        let read = self.documents.read(&there.id, MOST).map_err(|why| unread(&why))?;
        let large =
            || SyncError::said("A file in the sync folder is too large to be the app's. Check the sync folder.");
        read.ok_or_else(large).map(Some)
    }

    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let (folder, file) = parts(name)?;
        let Some(parent) = self.folder(folder, true)? else { return Err(SyncError::said(GONE)) };
        let was = self.child(&parent, file)?;
        if was.as_ref().is_some_and(|was| was.folder) {
            return Err(SyncError::Said(format!("{file} in the sync folder is a folder. Remove it.")));
        }
        let aside = format!(".{file}.tmp");
        let beside = match self.child(&parent, &aside)? {
            // One left by a sync that was cut off.
            Some(left) if !left.folder => left,
            Some(_) => return Err(SyncError::Said(format!("{aside} in the sync folder is a folder. Remove it."))),
            None => self.made(&parent, &aside, false)?,
        };
        if let Err(why) = self.documents.write(&beside.id, bytes) {
            let _ = self.take_away(&parent, &beside);
            return Err(unsaved(&why));
        }
        // A name is one document's: what had it goes first. A device's list gone for a moment deletes nothing anywhere.
        if let Some(was) = &was {
            self.take_away(&parent, was)?;
        }
        let Ok(renamed) = self.documents.rename(&beside.id, file) else {
            let written = self.straight(&parent, file, bytes);
            let _ = self.take_away(&parent, &beside);
            return written;
        };
        self.within(&parent, |all| all.remove(&aside))?;
        self.kept(&parent, file, renamed).map(drop)
    }

    fn delete(&self, name: &str) -> Result<(), SyncError> {
        let (folder, file) = parts(name)?;
        let Some(parent) = self.folder(folder, false)? else { return Ok(()) };
        match self.child(&parent, file)? {
            Some(there) if !there.folder => self.take_away(&parent, &there),
            _ => Ok(()),
        }
    }
}
