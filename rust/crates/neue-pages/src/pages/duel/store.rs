//! Where the duel page keeps what it keeps (`DuelStore.kt`, `FileDuelStore.kt`): files under `duel/` in the app's folder, each
//! written whole beside itself and put in its place. A file that is there and cannot be read is left as it is and never
//! written over, and that is said ([`Kept::Unread`]); Kotlin reads it as nothing, and its next save writes over it.

use neue_profile::DataRoot;

/// The duel in play (`Duels.CURRENT`).
pub const CURRENT: &str = "current.json";

/// The files' own folder.
const FOLDER: &str = "duel";

/// What a file held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept<T> {
    /// It is not there.
    None,
    /// It was read.
    Read(T),
    /// It is there, and is not one this version can read.
    Unread,
}

/// The page's files; nothing is kept for a scene, which has no folder.
#[derive(Debug, Clone, Default)]
pub struct Store {
    root: Option<DataRoot>,
}

impl Store {
    /// The files in the app's folder.
    pub fn new(root: Option<DataRoot>) -> Self {
        Store { root }
    }

    /// `read(name)`, made what it holds by `parse`.
    pub fn read<T>(&self, name: &str, parse: impl FnOnce(&str) -> Option<T>) -> Kept<T> {
        let Some(root) = &self.root else { return Kept::None };
        let file = format!("{FOLDER}/{name}");
        let there = root.file_path(&file).is_ok_and(|path| path.exists());
        if !there {
            return Kept::None;
        }
        let read = root.read(&file).ok().and_then(|bytes| String::from_utf8(bytes).ok());
        read.and_then(|text| parse(&text)).map_or(Kept::Unread, Kept::Read)
    }

    /// `write(name, text)`: why it could not be, when it could not.
    pub fn write(&self, name: &str, text: &str) -> Result<(), String> {
        let Some(root) = &self.root else { return Ok(()) };
        root.create_dir(FOLDER).map_err(|refusal| refusal.to_string())?;
        root.write(&format!("{FOLDER}/{name}"), text.as_bytes()).map_err(|refusal| refusal.to_string())
    }
}
