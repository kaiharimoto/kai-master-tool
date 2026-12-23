//! `SecretStore` and `SecretFileStore` (`neue/ai/AiPlatform*.kt`): Ai's keys, by name, in a file of their own that only its
//! owner may read. A key is never in the database, an export, a backup, a sync, a log or an error: nothing here says one,
//! and what cannot be read is told by its kind alone, never by what stands in it.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use neue_core::json::{self, Element, Object};
use neue_core::kotlin;

use crate::private_folders::{self, TEMP};

/// `SecretStore.NAME`: the desk's keys file.
pub const DESK: &str = "credentials.json";
/// The keys file on Android, sealed by a key of the device's own.
pub const SEALED: &str = "credentials.bin";

/// Why the keys were not read or not written. It never holds a key, nor any of the file's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeysError {
    /// The file could not be read from the disk.
    Unreadable(io::ErrorKind),
    /// What stands in it is not a store of keys.
    Broken,
    /// It is sealed by a key this device does not have.
    Sealed,
    /// It could not be written.
    Unwritten(io::ErrorKind),
}

impl fmt::Display for KeysError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const NOT: &str = "The keys file could not be read, so it was not written";
        match self {
            Self::Unreadable(why) => write!(f, "{NOT}: {why}"),
            Self::Broken => write!(f, "{NOT}: it does not hold what the app wrote"),
            Self::Sealed => write!(f, "{NOT}: it was sealed on another device"),
            Self::Unwritten(why) => write!(f, "The keys file could not be written: {why}"),
        }
    }
}

impl std::error::Error for KeysError {}

/// How the file's bytes are kept from whoever copies the file: as they are on the desk, sealed by the Keystore on Android.
pub trait Seal: Send + Sync {
    /// The bytes to keep.
    fn seal(&self, plain: &[u8]) -> Option<Vec<u8>>;
    /// The bytes kept, opened; none when they are not this device's.
    fn open(&self, kept: &[u8]) -> Option<Vec<u8>>;
}

/// The desk's: the file is plain, and its owner's alone.
#[derive(Debug, Clone, Copy, Default)]
pub struct Plain;

impl Seal for Plain {
    fn seal(&self, plain: &[u8]) -> Option<Vec<u8>> {
        Some(plain.to_vec())
    }

    fn open(&self, kept: &[u8]) -> Option<Vec<u8>> {
        Some(kept.to_vec())
    }
}

/// `SecretFileStore`: one JSON object of names to keys, every write whole.
pub struct SecretStore {
    file: PathBuf,
    seal: Box<dyn Seal>,
    /// One at a time: what is written is what was read, with one key changed.
    turn: Mutex<()>,
}

impl fmt::Debug for SecretStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SecretStore").finish_non_exhaustive()
    }
}

impl SecretStore {
    /// The desk's store under the data folder, its file moved from its old place if it is still there.
    #[must_use]
    pub fn desk(data: &Path) -> Self {
        Self::at(private_folders::secrets_file(data, DESK), Box::new(Plain))
    }

    /// Android's, sealed by `seal`.
    #[must_use]
    pub fn sealed(data: &Path, seal: Box<dyn Seal>) -> Self {
        Self::at(private_folders::secrets_file(data, SEALED), seal)
    }

    /// A store in `file`.
    #[must_use]
    pub fn at(file: PathBuf, seal: Box<dyn Seal>) -> Self {
        Self { file, seal, turn: Mutex::new(()) }
    }

    fn taken(&self) -> MutexGuard<'_, ()> {
        self.turn.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn all(&self) -> Result<Vec<(String, String)>, KeysError> {
        let kept = match fs::read(&self.file) {
            Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(why) => return Err(KeysError::Unreadable(why.kind())),
            Ok(kept) if kept.is_empty() => return Ok(Vec::new()),
            Ok(kept) => kept,
        };
        let text = kotlin::decode_to_string(&self.seal.open(&kept).ok_or(KeysError::Sealed)?);
        if kotlin::is_blank(&text) {
            return Ok(Vec::new());
        }
        let Ok(Element::Object(o)) = json::parse_strict(&text) else { return Err(KeysError::Broken) };
        // Only words are keys: a null or a list is left out, as Kotlin leaves it.
        let word = |(name, value): (&str, &Element)| {
            let said = value.content().filter(|_| *value != Element::Null)?;
            Some((name.to_string(), said.to_string()))
        };
        Ok(o.entries().filter_map(word).collect())
    }

    fn write(&self, all: Vec<(String, String)>) -> Result<(), KeysError> {
        let mut o = Object::default();
        for (name, value) in all {
            o.put(name, Element::string(value));
        }
        let bytes = self.seal.seal(json::to_text(&Element::Object(o)).as_bytes()).ok_or(KeysError::Sealed)?;
        let temp = self.file.with_file_name(TEMP);
        let written = private_folders::write_private(&temp, &bytes).and_then(|()| fs::rename(&temp, &self.file));
        written.map_err(|why| {
            // The keys as they were are still there: only what was half written goes.
            let _ = fs::remove_file(&temp);
            KeysError::Unwritten(why.kind())
        })
    }

    /// `read()`: every key by its name. A file that is missing or blank is an empty store.
    ///
    /// # Errors
    ///
    /// Where the file is there and cannot be read whole.
    pub fn read(&self) -> Result<BTreeMap<String, String>, KeysError> {
        let _turn = self.taken();
        self.all().map(|all| all.into_iter().collect())
    }

    /// `get(key)`: the key kept under `name`. A store that cannot be read has none.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<String> {
        self.read().ok()?.remove(name)
    }

    /// `put(key, value)`: kept, only over a store read whole.
    ///
    /// # Errors
    ///
    /// Where the store could not be read, and then nothing is written; or could not be written.
    pub fn put(&self, name: &str, value: &str) -> Result<(), KeysError> {
        let _turn = self.taken();
        let mut all = self.all()?;
        match all.iter_mut().find(|(n, _)| n == name) {
            Some((_, held)) => *held = value.to_string(),
            None => all.push((name.to_string(), value.to_string())),
        }
        self.write(all)
    }

    /// `remove(key)`: let go, only over a store read whole.
    ///
    /// # Errors
    ///
    /// As [`SecretStore::put`].
    pub fn remove(&self, name: &str) -> Result<(), KeysError> {
        let _turn = self.taken();
        let mut all = self.all()?;
        all.retain(|(n, _)| n != name);
        self.write(all)
    }

    /// `values()`: every key kept, for whoever must hold each back from what it shows.
    #[must_use]
    pub fn values(&self) -> Vec<String> {
        self.read().unwrap_or_default().into_values().collect()
    }
}
