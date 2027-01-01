//! The Rust preview's database: the Kotlin app's SQLite schema, version 4, kept behind the data wall.
//!
//! The Kotlin app keeps its cards, decks and settings in one SQLite file whose schema `SQLDelight` derives from
//! `app/core/src/commonMain/sqldelight` (`Card.sq`, `Deck.sq`, `Preference.sq`) and whose version is one more than its
//! migration files (`migrations/1.sqm` to `3.sqm`): 4. A database is opened as `SQLDelight`'s drivers open it: a new
//! one (`user_version` 0) is made whole and stamped 4; an older one is migrated a version at a time; a newer one is
//! refused, never written down to this version.
//!
//! The preview's file is reached only through [`neue_profile::DataRoot`], and is never named as the Kotlin app's
//! (`kai_master_tool.db`), which the wall would take for the Kotlin app's data.

use std::path::Path;

use neue_profile::{DataRoot, Refusal};
use rusqlite::backup::Backup;
use rusqlite::{Connection, OpenFlags};

pub mod adopt;
pub mod backup;
pub mod cards;
pub mod check;
pub mod decks;
pub mod diagnostics;
pub mod files;
pub mod folder_place;
pub mod guide_art;
pub mod pool;
pub mod prefs;
pub mod schema;
pub mod secrets;
pub mod share;
pub mod shelf;
pub mod start;
pub mod tree_place;
pub mod trial;
pub mod watch;

/// The database's name inside the preview's data folder.
pub const FILE: &str = "neue-rs-store.db";

/// The database's name in `root`: its own, but in a folder taken over from the Kotlin app, whose database keeps its name so
/// that the Kotlin app opens it again on the way back.
pub(crate) fn file(root: &DataRoot) -> &'static str {
    if root.taken() { check::DATABASE } else { FILE }
}

/// Why the database did not open.
#[derive(Debug)]
pub enum OpenError {
    /// The wall refused the file.
    Wall(Refusal),
    /// SQLite would not open, read or change it.
    Sqlite(rusqlite::Error),
    /// The database was written by a newer app: a version above [`schema::VERSION`].
    Newer {
        /// Its version.
        version: i64,
    },
    /// A journal lies beside a file written elsewhere: a write was cut off, or the app that wrote it is still open.
    /// Only that app may settle it.
    Unsettled {
        /// The journal's name.
        journal: String,
    },
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Wall(refusal) => write!(f, "{refusal}"),
            Self::Sqlite(error) if no_room(error) => {
                write!(f, "there is too little free space {ROOM_ON}. Make room, then open Neue again")
            }
            Self::Sqlite(error) => write!(f, "the database cannot be used: {error}"),
            Self::Unsettled { journal } => write!(
                f,
                "{journal} lies beside the database: the app that wrote it is open, or was stopped in a write; open \
                 that app once and close it, then try again"
            ),
            Self::Newer { version } => write!(
                f,
                "the database is version {version}, written by a newer app than this one, which reads up to {}",
                schema::VERSION
            ),
        }
    }
}

impl std::error::Error for OpenError {}

/// Where room is to be made, as a person knows the place: a phone has no disk to name.
pub const ROOM_ON: &str = if cfg!(target_os = "android") { "on this device" } else { "on the disk your data is on" };

/// Whether SQLite failed for want of room: for what it writes, or for its log's index, which is as long as it has to be or not made.
pub(crate) fn no_room(error: &rusqlite::Error) -> bool {
    error.sqlite_error_code() == Some(rusqlite::ErrorCode::DiskFull)
        || error.sqlite_error().is_some_and(|error| error.extended_code == rusqlite::ffi::SQLITE_IOERR_SHMSIZE)
}

impl From<rusqlite::Error> for OpenError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// The database [`open`] gives, for a caller to keep between its reads and writes.
pub type Database = Connection;

/// How many rows were written through this connection since it was opened: it moves whenever something is.
#[must_use]
pub fn changes(library: &Database) -> u64 {
    library.total_changes()
}

/// What is told as written is on the disk, through whichever connection it was written.
fn done_is_done(library: &Database) -> rusqlite::Result<()> {
    // On a Mac a file waited for may still be in the drive's own memory, which a power cut empties. Elsewhere this changes nothing.
    library.pragma_update(None, "fullfsync", true)?;
    // Done is done: the folder is waited for too once the journal is gone from it. A disk that keeps names in no order, as an Android
    // phone's, else has it back after a power cut and plays it, and decks that sync has written down as here are gone from the library.
    library.pragma_update(None, "synchronous", "EXTRA")
}

/// On a share nothing is kept in `library` once the line to it was cut (B1601): `SQLite` asks before each commit, and a no undoes it. That is
/// too late for what it has written into the file already, as it does once its memory is full, so there it keeps all of a write in memory.
fn by_the_line(root: &DataRoot, library: &mut Database) -> rusqlite::Result<()> {
    if !root.on_a_share() {
        return Ok(());
    }
    library.pragma_update(None, "cache_spill", false)?;
    let root = root.clone();
    library.commit_hook(Some(move || root.line_stands().is_err()))
}

/// Opens the preview's database in `root`, made or brought up to [`schema::VERSION`].
///
/// # Errors
///
/// The wall refuses the file, SQLite fails, or the database is newer than this app.
pub fn open(root: &DataRoot) -> Result<Connection, OpenError> {
    let path = root.file_path(file(root)).map_err(OpenError::Wall)?;
    let mut connection = Connection::open(path)?;
    done_is_done(&connection)?;
    by_the_line(root, &mut connection)?;
    if root.taken() && schema::version(&connection)? == 0 {
        // Made here, and so never the Kotlin app's that was away ([`start::Began::Gone`]).
        connection.pragma_update(None, "application_id", start::OURS)?;
    }
    schema::bring_up(&mut connection)?;
    Ok(connection)
}

/// Whether `library` can write no more because its file is gone: its drive went away, or another file was put in its place. Not
/// while it is refused for something else (a full disk, another program at it, which is not waited for).
#[must_use]
pub fn gone(library: &Database) -> bool {
    use rusqlite::ErrorCode::{CannotOpen, SystemIoFailure};
    /// `SQLITE_READONLY_DBMOVED`.
    const MOVED: i32 = 1032;
    let Err(rusqlite::Error::SqliteFailure(why, _)) = shelf::at_once(library, can_write) else { return false };
    why.extended_code == MOVED || matches!(why.code, SystemIoFailure | CannotOpen)
}

/// Whether a whole database stands in `root`, by its head and its length: nothing is opened, so nothing is made where a drive will be
/// again, and a write that was cut off as it went is in nobody's way.
#[must_use]
pub fn stands(root: &DataRoot) -> bool {
    let Some((head, length)) = head(root) else { return false };
    let number = |at: usize| u32::from_be_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
    // A page of 65,536 bytes is written as 1.
    let page = match u64::from(u16::from_be_bytes([head[16], head[17]])) {
        1 => 65_536,
        bytes => bytes,
    };
    head.starts_with(b"SQLite format 3\0")
        && i64::from(number(60)) == schema::VERSION
        && length >= page * u64::from(number(28))
}

/// The database that [`stands`] in `root`, opened anew, once the one that was open is [`gone`].
#[must_use]
pub fn again(root: &DataRoot) -> Option<Database> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let mut now = Connection::open_with_flags(root.file_path(file(root)).ok()?, flags).ok()?;
    done_is_done(&now).ok()?;
    by_the_line(root, &mut now).ok()?;
    (schema::version(&now).ok()? == schema::VERSION && can_write(&now).is_ok()).then_some(now)
}

/// The head of the database's file in `root`, and the file's length.
fn head(root: &DataRoot) -> Option<([u8; 100], u64)> {
    use std::io::Read;
    let mut file = std::fs::File::open(root.file_path(file(root)).ok()?).ok()?;
    let length = file.metadata().ok()?.len();
    let mut head = [0; 100];
    file.read_exact(&mut head).ok()?;
    Some((head, length))
}

/// What a library's file was as it was last seen: how often it had been written, which `SQLite` counts in its header, and how
/// long it was. Another computer that wrote to it leaves another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Print {
    written: [u8; 4],
    length: u64,
}

/// The [`Print`] of the database in `root` as it stands; none where there is none.
#[must_use]
pub fn print(root: &DataRoot) -> Option<Print> {
    let (head, length) = head(root)?;
    Some(Print { written: [head[24], head[25], head[26], head[27]], length })
}

/// The library as this window last saw it: how often it had written to it, how often others had, and its file then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// How often this connection had.
    pub own: u64,
    /// How often others had.
    pub others: Option<i64>,
    /// The file.
    pub print: Print,
}

/// The library as it stands now; none where its file cannot be read.
#[must_use]
pub fn seen(root: &DataRoot, library: &Database) -> Option<Seen> {
    let (own, others) = (changes(library), others(library));
    others?;
    Some(Seen { own, others, print: print(root)? })
}

/// How often the file `library` is open on was written by others, as a number that moves; none where it cannot be read.
#[must_use]
pub fn others(library: &Database) -> Option<i64> {
    library.pragma_query_value(None, "data_version", |row| row.get(0)).ok()
}

/// The version written as it is, and taken back: SQLite looks at the file itself only as something is written.
fn can_write(library: &Database) -> rusqlite::Result<()> {
    let tried = library
        .execute_batch("BEGIN IMMEDIATE")
        .and_then(|()| library.pragma_update(None, "user_version", schema::VERSION));
    if !library.is_autocommit() {
        let _ = library.execute_batch("ROLLBACK");
    }
    tried
}

/// What SQLite keeps beside a database: writes the file alone does not have.
const JOURNALS: [&str; 3] = ["-journal", "-wal", "-shm"];

/// Whether the preview's own database is damaged, by SQLite's own word and no other: one that is busy, newer than this app or
/// not to be read for the folder's sake is not.
pub fn damaged(root: &DataRoot) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    let Ok(path) = root.file_path(file(root)) else { return false };
    if !path.is_file() {
        return false;
    }
    let checked = Connection::open(path)
        .and_then(|file| file.query_row("PRAGMA quick_check(1)", [], |row| row.get::<_, String>(0)));
    match checked {
        Ok(said) => said != "ok",
        Err(why) => matches!(why.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase)),
    }
}

/// Sets a damaged database and its journals aside under a name with `stamp` in it, one no file has yet
/// (`DamagedDatabase.setAside`): the name it has now. Nothing is deleted or written over, so somebody can still get at what is
/// in it. The journals go first, so that one is never left to be read into the new database; where one will not go, all stay.
///
/// # Errors
///
/// The wall or the system refuses a file its new name.
pub fn set_aside(root: &DataRoot, stamp: &str) -> Result<String, Refusal> {
    let library = file(root);
    // A journal that cannot be looked at is there too, and is not left to be read into the new database.
    let there = |name: &str| !root.is_none(name);
    let named = |n: u32| match n {
        1 => format!("{library}.damaged-{stamp}"),
        _ => format!("{library}.damaged-{stamp}-{n}"),
    };
    // A folder that says nothing of any name has room for none.
    root.file_path(&named(1))?;
    let free = |n: &u32| {
        let name = named(*n);
        !there(&name) && !JOURNALS.iter().any(|journal| there(&format!("{name}{journal}")))
    };
    // Of so many names one is free, but where the folder will not say so of any.
    let Some(n) = (1..100).find(free) else {
        return Err(Refusal::Io { path: named(1), error: "no name beside it is free".to_string() });
    };
    let to = named(n);
    let mut moved: Vec<(String, String)> = Vec::new();
    for end in JOURNALS.into_iter().chain([""]) {
        let (from, to) = (format!("{library}{end}"), format!("{to}{end}"));
        if !there(&from) {
            continue;
        }
        if let Err(why) = root.rename(&from, &to) {
            for (was, now) in moved.iter().rev() {
                let _ = root.rename(now, was);
            }
            return Err(why);
        }
        moved.push((from, to));
    }
    Ok(to)
}

/// Reads a database written elsewhere, the Kotlin app's or a copy of it, without writing a byte of it: the file is
/// opened read-only, copied whole into memory, and the copy brought up to [`schema::VERSION`]. The file keeps its
/// version and its bytes; only the copy is migrated.
///
/// This is the door for a Kotlin-made database (and, in R2's check, a copy of kai's data folder), which the wall
/// refuses as a place to keep the preview's own file.
///
/// # Errors
///
/// A journal lies beside the file, SQLite cannot open or read it, or it is newer than this app.
pub fn read_copy(path: &Path) -> Result<Connection, OpenError> {
    // A rollback journal or a write-ahead log beside the file holds writes the file alone does not show, and a
    // read-only open can neither settle them nor read them safely.
    for suffix in ["-journal", "-wal"] {
        let mut beside = path.as_os_str().to_owned();
        beside.push(suffix);
        if Path::new(&beside).exists() {
            return Err(OpenError::Unsettled { journal: Path::new(&beside).display().to_string() });
        }
    }
    let file = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    let found = schema::version(&file)?;
    if found > schema::VERSION {
        return Err(OpenError::Newer { version: found });
    }
    let mut copy = Connection::open_in_memory()?;
    Backup::new(&file, &mut copy)?.run_to_completion(256, std::time::Duration::ZERO, None)?;
    drop(file);
    schema::bring_up(&mut copy)?;
    Ok(copy)
}
