//! The first start on the Kotlin app's data (`docs/rust/R8.md`, "The first start on somebody's data"): before anything of it
//! is changed, the folder is held, and its database copied, settled, read whole and kept beside the backups. What cannot be
//! copied and read is left as it was, and why is said.
//!
//! **The door is shut.** [`keep`] refuses a folder the Kotlin app uses on this machine ([`Stops::NotYet`]), as everything of the
//! preview's does: only made-up homes and copies are opened. The switch opens it, once `docs/rust/R8.md`'s steps are done.
//!
//! The database is copied with what lies beside it. A write that was cut off, by a crash or by Android ending the app,
//! leaves a journal or a log there, and the file alone does not show it. SQLite settles that on the copy, never on the
//! original.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use neue_profile::lock::{self, Hold};
use rusqlite::Connection;

use crate::check::{DATABASE, Snapshot};
use crate::schema;

/// The folder the copy is kept in, inside the data folder; the version that wrote the data follows.
pub const KEPT: &str = "backups/before-";

/// What SQLite may leave beside a database. The third is made again from the second, so it is not copied.
const BESIDE: [&str; 2] = ["-journal", "-wal"];

/// Why the data was not taken over. In every case it is as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stops {
    /// The folder is the Kotlin app's own, and the switch has not come.
    NotYet,
    /// There is no database: a new install, with nothing to take over.
    Nothing,
    /// Another app has it open.
    Open,
    /// A newer app wrote it: its version, above [`schema::VERSION`].
    Newer(i64),
    /// The database does not read: SQLite's own words.
    Damaged(String),
    /// The disk has no room for the copy: how many bytes it takes.
    NoRoom(u64),
    /// The system refused a file.
    Io(String),
}

impl std::fmt::Display for Stops {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotYet => write!(f, "this version does not open the app's own data yet"),
            Self::Nothing => write!(f, "there is no data here to take over"),
            Self::Open => write!(f, "Neue is already open. Close it, then try again."),
            Self::Newer(_) => {
                write!(f, "Your decks were saved by a newer version of Neue. Install that version to open them.")
            }
            Self::Damaged(_) => write!(
                f,
                "Your decks could not be read, so nothing was changed. A backup in the data folder may hold them."
            ),
            Self::NoRoom(bytes) => write!(
                f,
                "Neue needs {} MB of free space to keep a copy of your decks before it updates them.",
                bytes.div_ceil(1_000_000)
            ),
            Self::Io(why) => write!(f, "Your data could not be opened, so nothing was changed: {why}"),
        }
    }
}

/// The data as it was, kept.
#[derive(Debug)]
pub struct Kept {
    /// Where, inside the data folder.
    pub place: String,
    /// The version of the database that was found.
    pub version: i64,
    /// Everything the database held.
    pub held: Snapshot,
    /// The folder, held while this lives.
    pub hold: Hold,
}

/// Whether the disk, a quota or the file system's own limit had no room.
fn full(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::FileTooLarge)
}

/// `from` copied to `to`, on the disk before this answers.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to)?;
    fs::File::options().write(true).open(to)?.sync_all()
}

/// `path` with `suffix` after its name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Holds the data folder `folder`, trying for `wait`, and keeps a copy of its database, settled and read, under
/// [`KEPT`] and `from`, the version that wrote it. A copy already kept for that version is never written over: where the data
/// has changed since, as when the app before this one was used again, another is kept beside it.
///
/// # Errors
///
/// [`Stops`], with the data as it was.
pub fn keep(folder: &Path, from: &str, wait: Duration) -> Result<Kept, Stops> {
    if neue_profile::is_kotlins_folder(folder).map_err(|why| Stops::Io(why.to_string()))? {
        return Err(Stops::NotYet);
    }
    let said = |error: io::Error| Stops::Io(error.to_string());
    let database = folder.join(DATABASE);
    if !database.try_exists().map_err(said)? {
        return Err(Stops::Nothing);
    }
    let hold = lock::take(&folder.join(lock::KOTLINS), wait).map_err(said)?.ok_or(Stops::Open)?;
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    if from.is_empty() || !from.chars().all(plain) || from.contains("..") {
        return Err(Stops::Io("the version that wrote the data has no plain name".to_string()));
    }
    let part = folder.join(format!("{KEPT}{from}.making"));
    // Left by a start that was cut off: never whole, or it would have its name.
    if part.exists() {
        fs::remove_dir_all(&part).map_err(said)?;
    }
    let made = make(&database, &part).and_then(|()| read(&part.join(DATABASE))).and_then(|(version, everything)| {
        let mut place = format!("{KEPT}{from}");
        let mut next = 2;
        while folder.join(&place).try_exists().map_err(said)? {
            if read(&folder.join(&place).join(DATABASE)).is_ok_and(|kept| kept == (version, everything.clone())) {
                fs::remove_dir_all(&part).map_err(said)?;
                return Ok((place, version, everything));
            }
            place = format!("{KEPT}{from}-{next}");
            next += 1;
        }
        fs::rename(&part, folder.join(&place)).map_err(said)?;
        Ok((place, version, everything))
    });
    match made {
        Ok((place, version, everything)) => Ok(Kept { place, version, held: everything, hold }),
        Err(why) => {
            let _ = fs::remove_dir_all(&part);
            Err(why)
        }
    }
}

/// The database `from` and what lies beside it copied into the new folder `into`.
fn make(from: &Path, into: &Path) -> Result<(), Stops> {
    let sources: Vec<(PathBuf, PathBuf)> = std::iter::once("")
        .chain(BESIDE)
        .map(|suffix| (beside(from, suffix), beside(&into.join(DATABASE), suffix)))
        .filter(|(source, _)| source.exists())
        .collect();
    let needs = sources.iter().filter_map(|(source, _)| fs::metadata(source).ok()).map(|meta| meta.len()).sum();
    let said = |error: io::Error| if full(&error) { Stops::NoRoom(needs) } else { Stops::Io(error.to_string()) };
    fs::create_dir_all(into).map_err(said)?;
    sources.iter().try_for_each(|(source, to)| copy(source, to)).map_err(said)
}

/// The copy at `path`: a write that was cut off settled, every page looked at, and everything in it read.
fn read(path: &Path) -> Result<(i64, Snapshot), Stops> {
    let damaged = |error: rusqlite::Error| Stops::Damaged(error.to_string());
    let connection = Connection::open(path).map_err(damaged)?;
    let version = schema::version(&connection).map_err(damaged)?;
    if version > schema::VERSION {
        return Err(Stops::Newer(version));
    }
    // The app stamps every database it makes: an emptied file, or one a power cut filled with nothing, opens as a new one with
    // no decks in it, and would be taken for somebody who has none.
    if version < 1 {
        return Err(Stops::Damaged("it was never made, or was emptied".to_string()));
    }
    let looked: String = connection.query_row("PRAGMA integrity_check", [], |row| row.get(0)).map_err(damaged)?;
    if looked != "ok" {
        return Err(Stops::Damaged(looked));
    }
    // Read as this build reads it, on a copy in memory: the kept one stays at the version it was written at.
    let mut copy = Connection::open_in_memory().map_err(damaged)?;
    rusqlite::backup::Backup::new(&connection, &mut copy)
        .and_then(|all| all.run_to_completion(256, Duration::ZERO, None))
        .map_err(damaged)?;
    schema::bring_up(&mut copy).map_err(|why| Stops::Damaged(why.to_string()))?;
    Ok((version, Snapshot::of(&copy).map_err(damaged)?))
}
