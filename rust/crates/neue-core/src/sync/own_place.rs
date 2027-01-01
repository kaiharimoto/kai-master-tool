//! The wall round a synced place, until the switch (`docs/rust/R8.md`): a place the Kotlin app has used is somebody's data on
//! every device they have, and the preview neither writes there nor takes anything from it. A place is the preview's when
//! nothing is in it, or when what is in it was put there by a preview: its devices' lists are all named [`DEVICE`]…, and it
//! has the [`MARK`].
//!
//! Rust's own, with no Kotlin beside it: `tests/own_place.rs`.
#![allow(clippy::case_sensitive_file_extension_comparisons)] // As the engine reads a device's list's name.

use std::cell::Cell;
use std::collections::HashMap;

use super::sync::{BLOBS, DEVICES, SyncError, SyncStore};
use super::web_dav_store::ROOT;

/// The file that says a place is the preview's, beside its `devices` and `blobs`.
pub const MARK: &str = "neue-rust-preview.txt";
/// How a preview's device id begins. Kotlin's begin with `d`.
pub const DEVICE: &str = "rs-";

const WORDS: &str = "This place is for testing the Rust preview of Neue. The app itself does not sync here.\n";

/// A place met: every read and write of a sync goes through it.
pub struct OwnPlace<'a> {
    place: &'a dyn SyncStore,
    /// The devices' lists as the place was met, handed once to the sync that asks first.
    devices: Cell<Option<Vec<String>>>,
}

impl<'a> OwnPlace<'a> {
    /// `place` looked at, and marked as the preview's if nothing was in it.
    ///
    /// # Errors
    ///
    /// It is not the preview's, and nothing was written there; or it could not be read or marked.
    pub fn met(place: &'a dyn SyncStore) -> Result<Self, SyncError> {
        let devices = place.list(DEVICES)?;
        theirs(&devices)?;
        let marked = place.read(MARK)?.is_some();
        if !marked {
            // A folder's own app may bring another preview's list before its mark.
            let ours = devices.iter().any(|name| is_ours(name));
            if !ours && !place.list(BLOBS)?.is_empty() {
                return Err(refused());
            }
            place.write(MARK, WORDS.as_bytes())?;
        }
        Ok(Self { place, devices: Cell::new(Some(devices)) })
    }
}

fn is_ours(name: &str) -> bool {
    name.starts_with(DEVICE) && name.ends_with(".json")
}

/// Refuses a place with the list of a device that is no preview's.
fn theirs(devices: &[String]) -> Result<(), SyncError> {
    if devices.iter().any(|name| name.ends_with(".json") && !is_ours(name)) { Err(refused()) } else { Ok(()) }
}

fn refused() -> SyncError {
    SyncError::Said(format!(
        "Neue already syncs here, and this preview must not touch it. Nothing was changed. Choose a place with no {ROOT} \
         folder in it."
    ))
}

impl SyncStore for OwnPlace<'_> {
    fn label(&self) -> String {
        self.place.label()
    }

    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        match self.devices.take().filter(|_| folder == DEVICES) {
            Some(devices) => Ok(devices),
            None => self.place.list(folder),
        }
    }

    fn stamps(&self, folder: &str) -> Result<Option<HashMap<String, String>>, SyncError> {
        self.place.stamps(folder)
    }

    fn lengths(&self, folder: &str) -> Option<HashMap<String, i64>> {
        self.place.lengths(folder)
    }

    fn near(&self) -> bool {
        self.place.near()
    }

    fn ahead(&self, files: Vec<(String, Vec<u8>)>) {
        self.place.ahead(files);
    }

    fn settle(&self) {
        self.place.settle();
    }

    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.place.read(name)
    }

    /// A content by its hash, or a preview's own list; and before a list is written, the place is looked at once more, since
    /// it tells every other device there what this one has.
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        let within = |folder: &str| name.strip_prefix(folder).and_then(|rest| rest.strip_prefix('/'));
        let content = |hash: &str| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        if within(DEVICES).is_some_and(|name| is_ours(name) && !name.contains(['/', '\\'])) {
            theirs(&self.place.list(DEVICES)?)?;
        } else if !within(BLOBS).is_some_and(content) {
            return Err(SyncError::Fault(format!("{name} is no name a sync writes")));
        }
        self.place.write(name, bytes)
    }

    /// Nothing in a place is ever deleted: a deletion is a version in a device's list.
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        Err(SyncError::Fault(format!("{name} is not a sync's to delete")))
    }
}
