//! The person's keys and passwords (`:neue`'s `SecretStore`): one JSON object of names to values in the data folder's
//! `secrets/`, which no sync, backup or diagnostics file ever reads. On the desk a plain file only its owner may read; on
//! Android what [`Seal`] makes of it, with a key the system keeps and never gives away.
//!
//! **A file that is there and cannot be read is a failure, never an empty store**, and nothing is written over it: what was
//! read written back would wipe every key.
//!
//! No value is in an error, a log or this type's `Debug`.

use std::sync::{Arc, Mutex, PoisonError};

use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_profile::DataRoot;

const FOLDER: &str = "secrets";
/// `SecretStore.NAME`, and Android's.
const PLAIN: &str = "secrets/credentials.json";
const SEALED: &str = "secrets/credentials.bin";

/// How a device shuts its keys away: Android's Keystore.
pub trait Seal: Send + Sync {
    /// The bytes to keep for these.
    ///
    /// # Errors
    ///
    /// The system would not: why, with nothing of what was given.
    fn shut(&self, plain: &[u8]) -> Result<Vec<u8>, String>;

    /// What was shut in `kept`.
    ///
    /// # Errors
    ///
    /// It was not shut here, or the system would not.
    fn open(&self, kept: &[u8]) -> Result<Vec<u8>, String>;

    /// Whether `kept` can never be opened again: what it was shut with is gone for good, or it is not what was shut with it. Never for
    /// a system that is only busy or locked.
    fn lost(&self, _kept: &[u8]) -> bool {
        false
    }

    /// Another begun, in place of the one that was lost.
    ///
    /// # Errors
    ///
    /// The system would not.
    fn anew(&self) -> Result<(), String> {
        Ok(())
    }
}

/// `SecretStore`, for every thread that asks.
#[derive(Clone)]
pub struct Secrets(Arc<Inner>);

/// Why the keys could not be read, and whether what was read of them never will be.
struct Unread {
    why: String,
    lost: bool,
}

struct Inner {
    root: DataRoot,
    seal: Option<Box<dyn Seal>>,
    turn: Mutex<()>,
}

impl std::fmt::Debug for Secrets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Secrets(sealed {})", self.0.seal.is_some())
    }
}

impl Secrets {
    /// The keys kept in `root`, shut with `seal` where the device has one.
    #[must_use]
    pub fn new(root: DataRoot, seal: Option<Box<dyn Seal>>) -> Self {
        Secrets(Arc::new(Inner { root, seal, turn: Mutex::new(()) }))
    }

    fn at(&self) -> &'static str {
        if self.0.seal.is_some() { SEALED } else { PLAIN }
    }

    /// Every key; none where the file is not there or is blank.
    fn read(&self) -> Result<Vec<(String, String)>, String> {
        self.read_whole().map_err(|unread| unread.why)
    }

    /// The same; and of a file that was read and is no store of keys, whether those very bytes can ever be one. A second look at the
    /// file could find another than the one that failed.
    fn read_whole(&self) -> Result<Vec<(String, String)>, Unread> {
        let Inner { root, seal, .. } = &*self.0;
        let unread = || Unread { why: "The keys file could not be read.".to_string(), lost: false };
        // Only one that is not there is empty: a folder the system would not look into may hold every key.
        match std::fs::symlink_metadata(root.file_path(self.at()).map_err(|_| unread())?) {
            Ok(_) => {}
            // Windows says the same of a folder that is something else, and of one that went with its drive.
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                let folder = root.file_path(FOLDER).map_err(|_| unread())?;
                return match std::fs::symlink_metadata(folder) {
                    Ok(there) if there.is_dir() => Ok(Vec::new()),
                    Err(why) if why.kind() == std::io::ErrorKind::NotFound && root.list_top().is_ok() => Ok(Vec::new()),
                    _ => Err(unread()),
                };
            }
            Err(_) => return Err(unread()),
        }
        let kept = root.read(self.at()).map_err(|_| unread())?;
        let plain = match seal {
            Some(seal) => seal.open(&kept).map_err(|why| Unread { why, lost: seal.lost(&kept) })?,
            None => kept,
        };
        // It opened, or needed no opening: what is no store of keys now will be none at the next look.
        let no_store = || Unread { lost: true, ..unread() };
        let text = String::from_utf8(plain).map_err(|_| no_store())?;
        if kotlin::is_blank(&text) {
            return Ok(Vec::new());
        }
        let Ok(Element::Object(all)) = json::parse_strict(&text) else { return Err(no_store()) };
        // What is no word is no key, as Kotlin passes it by.
        let word = |v: &Element| match v {
            Element::Primitive { content, .. } => Some(content.clone()),
            _ => None,
        };
        Ok(all.entries().filter_map(|(k, v)| Some((k.to_string(), word(v)?))).collect())
    }

    /// `change` made of the keys, over a file that was read whole.
    fn change(&self, change: impl FnOnce(&mut Vec<(String, String)>)) -> Result<(), String> {
        let _turn = self.0.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let Inner { root, seal, .. } = &*self.0;
        let mut all = self.read().map_err(|why| format!("{why} Nothing was written over it."))?;
        change(&mut all);
        let mut object = Object::default();
        for (key, value) in &all {
            object.put(key, Element::string(value));
        }
        let plain = json::to_text(&Element::Object(object)).into_bytes();
        let kept = match seal {
            Some(seal) => seal.shut(&plain)?,
            None => plain,
        };
        let wrote = root.create_dir(FOLDER).and_then(|()| root.write_private(self.at(), &kept));
        wrote.map_err(|_| "The keys file could not be written.".to_string())
    }

    /// `get(key)`: its value; none where there is none, or where the file cannot be read.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<String> {
        self.look(key).unwrap_or_default()
    }

    /// `get(key)`, for one that would be made anew where there is none.
    ///
    /// # Errors
    ///
    /// The file could not be read: whether there is one is not known.
    pub fn look(&self, key: &str) -> Result<Option<String>, String> {
        let _turn = self.0.turn.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(self.read()?.into_iter().rev().find(|(k, _)| k == key).map(|(_, value)| value))
    }

    /// `put(key, value)`.
    ///
    /// # Errors
    ///
    /// The keys could not be read, so nothing was written, or could not be written: in words to say.
    pub fn put(&self, key: &str, value: &str) -> Result<(), String> {
        self.change(|all| {
            all.retain(|(k, _)| k != key);
            all.push((key.to_string(), value.to_string()));
        })
    }

    /// The same, only where what is kept now `holds`, looked at and written in one turn. Whether it was put.
    ///
    /// # Errors
    ///
    /// As [`Secrets::put`].
    pub fn put_if(&self, key: &str, value: &str, holds: impl FnOnce(Option<&str>) -> bool) -> Result<bool, String> {
        let mut put = false;
        self.change(|all| {
            put = holds(all.iter().find(|(k, _)| k == key).map(|(_, value)| value.as_str()));
            if put {
                all.retain(|(k, _)| k != key);
                all.push((key.to_string(), value.to_string()));
            }
        })?;
        Ok(put)
    }

    /// `remove(key)`.
    ///
    /// # Errors
    ///
    /// As [`Secrets::put`].
    pub fn remove(&self, key: &str) -> Result<(), String> {
        self.change(|all| all.retain(|(k, _)| k != key))
    }

    /// Whether there are keys here that could not be read, for now or for good.
    #[must_use]
    pub fn unread(&self) -> bool {
        let _turn = self.0.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.read().is_err()
    }

    /// Whether the keys kept can never be read again: what they were shut with is gone, or the file is there, was read whole and
    /// holds no keys. A file the system would not give is not lost.
    #[must_use]
    pub fn lost(&self) -> bool {
        let _turn = self.0.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.is_lost()
    }

    fn is_lost(&self) -> bool {
        self.read_whole().is_err_and(|unread| unread.lost)
    }

    /// The keys begun anew, for the person's own press alone: the file that can never be read is put aside beside it, under a name
    /// nothing has, since a later version may read what this one does not. Nothing is done while it still might be read.
    ///
    /// # Errors
    ///
    /// It can be read, or could not be put aside: in words to say.
    pub fn begin_anew(&self) -> Result<(), String> {
        let _turn = self.0.turn.lock().unwrap_or_else(PoisonError::into_inner);
        if !self.is_lost() {
            return Err("The saved keys may still be read, so they stay as they are.".to_string());
        }
        let Inner { root, seal, .. } = &*self.0;
        let not_aside = |_| "The old keys file could not be put aside, so nothing was begun.".to_string();
        let mut n = 1_u32;
        let aside = loop {
            let name = format!("{}.old-{n}", self.at());
            match std::fs::symlink_metadata(root.file_path(&name).map_err(not_aside)?) {
                Err(why) if why.kind() == std::io::ErrorKind::NotFound => break name,
                Err(_) => return Err("The old keys file could not be put aside, so nothing was begun.".to_string()),
                Ok(_) => n += 1,
            }
        };
        root.rename(self.at(), &aside).map_err(not_aside)?;
        seal.as_ref().map_or(Ok(()), |seal| seal.anew())
    }

    /// `values()`: every value kept, for whoever has to withhold each from what it says.
    #[must_use]
    pub fn values(&self) -> Vec<String> {
        let _turn = self.0.turn.lock().unwrap_or_else(PoisonError::into_inner);
        self.read().unwrap_or_default().into_iter().map(|(_, value)| value).collect()
    }
}
