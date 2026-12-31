//! The phone remote's state at both ends (`neue/remote`): the phone's ([`phone_remote`]), and the desk's mail for a phone
//! that has no line to it ([`mail_desk`]). Their line is `neue-net`'s, and what each may do the core's.

pub mod ai_files;
pub mod desk;
pub mod mail_desk;
pub mod on_desk;
pub mod phone_remote;
pub mod remote_door;
pub mod standing;

/// The files under Ai's folder the remote keeps, by their path there (`AiFiles`).
pub trait Files: Send + Sync {
    /// `read(path)`: none when there is none.
    fn read(&self, path: &str) -> Option<String>;

    /// `write(path, text)`: whole, or deleted when there is nothing to write.
    ///
    /// # Errors
    ///
    /// It is as it was: why.
    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String>;

    /// Several written as [`Self::write`] writes one, their waits for the disk side by side where it can.
    ///
    /// # Errors
    ///
    /// One was not written: why. Others may have been.
    fn write_all(&self, files: &[(String, String)]) -> Result<(), String> {
        files.iter().try_for_each(|(path, text)| self.write(path, Some(text)))
    }

    /// `appendText(line)`: `line` put at the end of a file, made when it is not there.
    ///
    /// # Errors
    ///
    /// It was not: why.
    fn append(&self, path: &str, line: &str) -> Result<(), String> {
        self.write(path, Some(&(self.read(path).unwrap_or_default() + line)))
    }

    /// `SwarmFiles.append(f, line)`: a line of a journal, whole and ending in its newline, on the disk before this returns; a last
    /// line cut off by a crash is ended first, so that it alone is lost.
    ///
    /// # Errors
    ///
    /// It was not: why.
    fn append_line(&self, path: &str, line: &str) -> Result<(), String> {
        let cut = self.read(path).is_some_and(|text| !text.is_empty() && !text.ends_with('\n'));
        self.append(path, &if cut { format!("\n{line}") } else { line.to_string() })
    }

    /// Whether a folder is there.
    fn is_folder(&self, folder: &str) -> bool {
        !self.list(folder).is_empty()
    }

    /// How long a file is, asked before it is read.
    fn size(&self, path: &str) -> Option<u64>;

    /// Whether there is surely no such file: one that is there and cannot be looked at now is not none (B1422).
    fn is_none(&self, path: &str) -> bool {
        self.size(path).is_none()
    }

    /// When a file was last written; none where that is not known.
    fn changed(&self, _path: &str) -> Option<i64> {
        None
    }

    /// The names in a folder.
    fn list(&self, folder: &str) -> Vec<String>;

    /// `deleteRecursively()`: a folder and all in it gone, as far as it can be.
    fn remove_folder(&self, folder: &str) {
        for name in self.list(folder) {
            let _ = self.write(&format!("{folder}/{name}"), None);
        }
    }

    /// A folder gone, only if nothing at all is in it.
    fn remove_empty(&self, _folder: &str) {}
}

/// A file the next writing stands on. One that is there and will not be read (another program holds it, or the disk fails) is
/// not taken for none: what it holds would be written over.
///
/// # Errors
///
/// It is there, and was not read.
pub fn kept(files: &dyn Files, path: &str) -> Result<Option<String>, String> {
    match files.read(path) {
        None if !files.is_none(path) => Err("What this app kept could not be read. Try again.".to_string()),
        read => Ok(read),
    }
}

/// `UnreadableFile(path, again = false)`, in words: for a file that was read, and says nothing this version knows.
pub(crate) fn unknown(path: &str) -> String {
    format!(
        "{path} is there but this version of Neue cannot read what it says, so nothing was written and it is as it was. A newer version may have written it: update Neue. If it is damaged, put it back from a backup."
    )
}

/// `PhoneRemote.SYNCED_MOST`: the most a synced file may hold before it is read: a sealed feed at its largest, with room.
pub const SYNCED_MOST: u64 = 4 * neue_core::ai::remote::remote_feed::BYTES_MOST as u64;

/// A synced file, when it is no longer than any of ours.
fn synced(files: &dyn Files, path: &str) -> Result<Option<String>, ()> {
    if files.size(path).is_some_and(|n| n > SYNCED_MOST) { Err(()) } else { Ok(files.read(path)) }
}
