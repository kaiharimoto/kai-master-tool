//! The data folder as the operator reads it: every path a real one inside the folder, never one [`operator_files`] refuses,
//! wherever a link leads (`OperatorHost.resolve`). Nothing here writes.
//!
//! Where it is stricter than Kotlin's: what the preview's own wall refuses ([`DataRoot::file_path`]) is refused here too, a
//! file with a second name outside the folder among it.
//!
//! Words are handed out with every key withheld and in no other way, so nothing that looks in them, or cuts them short, can
//! tell one.

use std::fs;
use std::io::{ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::net::net_replay;
use neue_core::duel::record::duel_results;
use neue_core::kotlin;
use neue_core::operator::{decision_log, operator_files};
use neue_profile::DataRoot;

use crate::keys::Keys;
use crate::words::cut;

/// `MAX_TEXT`, and what is read of the end of a file that is larger (`TAIL_READ`).
const MAX_TEXT: u64 = 32 * 1024 * 1024;
const TAIL_READ: u64 = 4 * 1024 * 1024;
/// `TAIL_START`: how much of that is left out where no line ends sooner.
const TAIL_START: usize = 16 * 1024;

/// A file or a folder that may be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Where it really is.
    pub real: PathBuf,
    /// That, from the data folder, with `/` between its parts; empty for the folder itself.
    pub rel: String,
    /// Whether it is a folder.
    pub folder: bool,
    /// Its bytes.
    pub size: u64,
    /// When it was last written, in epoch milliseconds.
    pub changed: i64,
}

impl Found {
    /// Its own name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.rel.rsplit('/').next().unwrap_or_default()
    }
}

/// What stands in a folder, as it is listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kid {
    /// A name whose file or folder is never opened.
    Refused(String, bool),
    /// A link, which a listing never follows.
    Link(String),
    /// A folder that is really somewhere else.
    Elsewhere(String),
    /// What may be read.
    Here(String, Found),
}

/// The data folder, read.
#[derive(Debug, Clone)]
pub struct Files {
    root: DataRoot,
    real: PathBuf,
    keys: Keys,
}

fn changed(meta: &fs::Metadata) -> i64 {
    let since = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    since.and_then(|d| i64::try_from(d.as_millis()).ok()).unwrap_or(0)
}

/// A path from the data folder in `/`s; none where a part of it is no text.
fn slashed(path: &Path) -> Option<String> {
    Some(path.iter().map(|part| part.to_str()).collect::<Option<Vec<_>>>()?.join("/"))
}

/// Whether `rel` is the duel in play, one half written or a copy beside it.
fn of_the_duel(rel: &str) -> bool {
    kotlin::lowercase(rel)
        .strip_prefix("duel/")
        .is_some_and(|name| !name.contains('/') && name.contains("current.json"))
}

impl Files {
    /// The folder of `root`, its words with none of `keys`.
    ///
    /// # Errors
    ///
    /// It cannot be read.
    pub fn new(root: &DataRoot, keys: Keys) -> Result<Self, String> {
        // A name in it, asked of the wall, and the folder that name is in.
        let inside = root.file_path("operator").map_err(|why| why.to_string())?;
        let folder = inside.parent().ok_or("The data folder could not be read")?;
        let real = fs::canonicalize(folder).map_err(|why| format!("The data folder could not be read: {why}"))?;
        Ok(Self { root: root.clone(), real, keys })
    }

    /// Why what stands at `rel` is not read, or none. A table of two devices is read through its player's own view.
    fn refusal(&self, rel: &str) -> Option<String> {
        operator_files::refusal(rel).or_else(|| {
            // A copy beside it may be of another duel than the one in play, so none is read.
            let copy = !kotlin::equals_ignore_case(rel, "duel/current.json");
            let shut = of_the_duel(rel) && (copy || self.of_two_devices());
            shut.then(|| format!("{rel} is two people's until the duel is over. Ask duel_state how the table stands"))
        })
    }

    /// Whether the duel in play is one of two devices that is not over: by its own record, or by the table kept for it, which goes as the
    /// table is left. One that cannot be read is held to be.
    fn of_two_devices(&self) -> bool {
        let there = |name: &str| fs::symlink_metadata(self.real.join("duel").join(name)).is_ok();
        if there("net/current.json") {
            return true;
        }
        let Ok(text) = fs::read(self.real.join("duel").join("current.json")) else { return there("current.json") };
        let game = DuelCodec::decode(&kotlin::decode_to_string(&text)).and_then(|record| DuelGame::of(&record).ok());
        game.is_none_or(|g| net_replay::networked(&g) && duel_results::ending(&g.state).is_none())
    }

    /// `resolve(typed)`: what `typed` names, or why it is not read.
    ///
    /// # Errors
    ///
    /// It is no path of the folder's, one that is refused, or nothing is there.
    pub fn resolve(&self, typed: &str) -> Result<Found, String> {
        let rel = operator_files::normalise(typed)?;
        if let Some(why) = self.refusal(&rel) {
            return Err(why);
        }
        let mut asked = self.real.clone();
        asked.extend(rel.split('/').filter(|part| !part.is_empty()));
        if !asked.starts_with(&self.real) {
            return Err("Outside the data folder".to_string());
        }
        if fs::symlink_metadata(&asked).is_err() {
            return Err(format!("No such file or folder: {rel}"));
        }
        let place = neue_profile::standing(&asked).map_err(|_| format!("{rel} leads nowhere"))?;
        let outside = || format!("{rel} leads outside the data folder");
        let own = place.strip_prefix(&self.real).ok().and_then(slashed).ok_or_else(outside)?;
        if let Some(why) = self.refusal(&own) {
            return Err(why);
        }
        if !own.is_empty() {
            self.root.file_path(&own).map_err(|_| format!("{rel} is not the app's to show"))?;
        }
        let meta = fs::metadata(&place).map_err(|_| format!("{rel} could not be read"))?;
        Ok(Found { rel: own, folder: meta.is_dir(), size: meta.len(), changed: changed(&meta), real: place })
    }

    /// What stands in a folder, by its names in lower case.
    #[must_use]
    pub fn kids(&self, folder: &Found) -> Vec<Kid> {
        let Ok(entries) = fs::read_dir(&folder.real) else { return Vec::new() };
        let mut names: Vec<(String, fs::DirEntry)> =
            entries.flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), e)).collect();
        names.sort_by_cached_key(|(name, _)| kotlin::lowercase(name));
        let kid = |(name, entry): (String, fs::DirEntry)| {
            let rel = if folder.rel.is_empty() { name.clone() } else { format!("{}/{name}", folder.rel) };
            // The link itself, never what it leads to.
            let meta = entry.metadata().ok()?;
            Some(if self.refusal(&rel).is_some() {
                Kid::Refused(name, meta.is_dir())
            } else if meta.file_type().is_symlink() {
                Kid::Link(name)
            } else {
                // A Windows junction is no link by its type: where it really is was looked at before it is opened.
                match self.resolve(&rel) {
                    Ok(found) => Kid::Here(name, found),
                    Err(_) => Kid::Elsewhere(name),
                }
            })
        };
        names.into_iter().filter_map(kid).collect()
    }

    /// What may be read in the folder at `rel`; nothing where there is none.
    #[must_use]
    pub fn inside(&self, rel: &str) -> Vec<Found> {
        let Ok(folder) = self.resolve(rel) else { return Vec::new() };
        let here = |kid| if let Kid::Here(_, found) = kid { Some(found) } else { None };
        self.kids(&folder).into_iter().filter_map(here).collect()
    }

    /// A file's bytes as they are, for what is no text.
    ///
    /// # Errors
    ///
    /// They could not be read.
    pub fn bytes(&self, found: &Found) -> Result<Vec<u8>, String> {
        fs::read(&found.real).map_err(|why| format!("{} could not be read: {why}", found.rel))
    }

    /// A file's words; none where nothing may be read at `rel`.
    #[must_use]
    pub fn text(&self, rel: &str) -> Option<String> {
        let found = self.resolve(rel).ok().filter(|f| !f.folder)?;
        Some(self.words(&self.bytes(&found).ok()?))
    }

    /// A file that decides whether something may be done: its words, or none where there is no such file.
    ///
    /// # Errors
    ///
    /// Something is there and its words cannot be read, or `read` makes nothing of them: what it holds is not known, so `doing` is
    /// the person's (`DecisionLaw.unread`).
    pub fn deciding<T>(
        &self,
        rel: &str,
        doing: &str,
        read: impl FnOnce(&str) -> Option<T>,
    ) -> Result<Option<T>, String> {
        let unread = || decision_log::unread(rel, doing).said();
        let Some(text) = self.text(rel) else {
            // None only where the system says that there is none: one it will not tell of may be there.
            let there = fs::symlink_metadata(self.real.join(rel));
            return if there.is_err_and(|why| why.kind() == ErrorKind::NotFound) { Ok(None) } else { Err(unread()) };
        };
        read(&text).map(Some).ok_or_else(unread)
    }

    /// What `bytes` say, every key withheld.
    fn words(&self, bytes: &[u8]) -> String {
        self.keys.withhold(&kotlin::decode_to_string(bytes))
    }

    /// Whether a file is no text: a nought among its first bytes.
    ///
    /// # Errors
    ///
    /// It could not be read.
    pub fn binary(&self, found: &Found) -> Result<bool, String> {
        let mut head = Vec::new();
        let read = fs::File::open(&found.real).and_then(|f| f.take(8_192).read_to_end(&mut head));
        read.map_err(|why| format!("{} could not be read: {why}", found.rel))?;
        Ok(head.contains(&0))
    }

    /// A text file whole, or its end alone where it is large and its end is what was asked for.
    ///
    /// # Errors
    ///
    /// It is too large, or could not be read.
    pub fn long_text(&self, found: &Found, end: bool) -> Result<String, String> {
        if end && found.size > TAIL_READ {
            let mut last = Vec::new();
            let read = fs::File::open(&found.real).and_then(|mut f| {
                f.seek(SeekFrom::Start(found.size - TAIL_READ))?;
                f.take(TAIL_READ).read_to_end(&mut last)
            });
            read.map_err(|why| format!("{} could not be read: {why}", found.rel))?;
            let end = self.words(&last);
            // What it begins with may be the rest of a key, which nothing would know: left out to the first line's end, or
            // far enough where that is not near.
            return Ok(match end.split_once('\n') {
                Some((first, whole)) if kotlin::length(first) < TAIL_START => whole.to_string(),
                _ => cut(&end, TAIL_START, usize::MAX),
            });
        }
        if found.size > MAX_TEXT {
            return Err(format!("{} is {}: read its end with tail", found.rel, size(found.size)));
        }
        Ok(self.words(&self.bytes(found)?))
    }
}

/// `size(n)`.
#[must_use]
pub fn size(n: u64) -> String {
    match n {
        0..1_024 => format!("{n} B"),
        1_024..1_048_576 => format!("{} KB", n / 1_024),
        _ => format!("{} MB", neue_pages::library::fixed(n as f64 / 1_048_576.0, 1)),
    }
}
