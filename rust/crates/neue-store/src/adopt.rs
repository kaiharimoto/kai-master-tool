//! The first start on the Kotlin app's data (`docs/rust/R8.md`, "The first start on somebody's data"): before anything of it
//! is changed, the folder is held, and its database copied, settled, read whole and kept beside the backups, with every file
//! a person made. What cannot be copied and read is left as it was, and why is said. [`put_back`] is the way back: what was
//! kept in its place again, and what stood there set aside, never deleted.
//!
//! **The door is shut.** Both refuse a folder the Kotlin app uses on this machine ([`Stops::NotYet`]), as everything of the
//! preview's does: only made-up homes and copies are opened. The switch opens it, once `docs/rust/R8.md`'s steps are done.
//!
//! The database is copied with what lies beside it. A write that was cut off, by a crash or by Android ending the app,
//! leaves a journal or a log there, and the file alone does not show it. SQLite settles that on the copy, never on the
//! original.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use neue_core::sync::sha256;
use neue_profile::lock::{self, Hold};
use rusqlite::Connection;

use crate::check::{DATABASE, Snapshot};
use crate::schema;

/// The folder the copy is kept in, inside the data folder; the version that wrote the data follows.
pub const KEPT: &str = "backups/before-";

/// What SQLite may leave beside a database. The third is made again from the second, so it is not copied.
const BESIDE: [&str; 2] = ["-journal", "-wal"];

/// The files, inside the kept folder.
const FILES: &str = "files";

/// What each file of the kept copy came to, a line each, inside it: written last, and held against them before any is put back.
pub(crate) const SUMS: &str = "sums.txt";

/// What [`put_back`] took the place of, inside the data folder.
const REPLACED: &str = "backups/replaced";

/// Folders the kept copy leaves out: what is made again when it is missing, what is only of this moment (an update's
/// script reads `alive.json`, and one put back would speak for an app that is not running), and what is too large to have twice, which the app that takes over never writes over. The keys are left out so that they lie in one place only.
/// A `*` is any one name.
const LEFT: &[&str] = &[
    "ai/cache",
    "backups",
    "browser",
    "card-art",
    "card-art-hd",
    "cli-run",
    "fxcache",
    "logs",
    "operator/alive.json",
    "operator/quit",
    "operator/update.log",
    "present/*/takes",
    "secrets",
    "seminar-audio",
    "updates",
    "voice",
];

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

/// The data as it was, kept, and the folder held.
#[derive(Debug)]
pub struct Kept {
    /// The copy.
    pub copy: Copied,
    /// The folder, held while this lives.
    pub hold: Hold,
}

/// The kept copy.
#[derive(Debug)]
pub struct Copied {
    /// Where, inside the data folder.
    pub place: String,
    /// The version of the database that was found.
    pub version: i64,
    /// Everything the database held.
    pub held: Snapshot,
    /// How many files were kept beside it.
    pub files: usize,
}

/// Whether the disk, a quota or the file system's own limit had no room.
fn full(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::FileTooLarge)
}

/// `from` copied to `to`, its folder made. A database is on the disk before this answers; thousands of small files each waited
/// for would take minutes, and one that a power cut takes is told by [`SUMS`]. The copy keeps the time it was last changed, by which sync
/// tells the newer of two.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::copy(from, to)?;
    let written = fs::File::options().write(true).open(to)?;
    if let Ok(changed) = fs::metadata(from)?.modified() {
        written.set_modified(changed)?;
    }
    if from.to_string_lossy().contains(DATABASE) { written.sync_all() } else { Ok(()) }
}

/// Whether two files hold the same.
fn same(one: &Path, other: &Path) -> io::Result<bool> {
    Ok(fs::metadata(one)?.len() == fs::metadata(other)?.len() && fs::read(one)? == fs::read(other)?)
}

/// Whether `path`, inside the data folder, is one of [`LEFT`].
fn left_out(path: &Path) -> bool {
    LEFT.iter().any(|left| {
        let mut parts = path.components();
        left.split('/').all(|one| parts.next().is_some_and(|part| one == "*" || part.as_os_str() == one))
    }) || path.parent() == Some(Path::new("ai")) && path.file_name().is_some_and(is_login)
}

/// Ai's keys as they lay before 1.0.99.
fn is_login(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with("credentials.")
}

/// Every file under `folder` that is kept, by its path inside it, in order. The database, what lies beside it and the lock
/// are not among them, nor a link. A folder that cannot be listed is a failure: what is in it would be missed unsaid.
pub(crate) fn files_in(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(folder.join(&at))? {
            let entry = entry?;
            let path = at.join(entry.file_name());
            let kind = entry.file_type()?;
            if left_out(&path) {
                continue;
            }
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() && !(at.as_os_str().is_empty() && is_the_apps(&path)) {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok(out)
}

/// The database with what SQLite puts beside it, and the locks.
fn is_the_apps(path: &Path) -> bool {
    let name = path.to_string_lossy();
    name.starts_with(DATABASE) || name == lock::KOTLINS || name == lock::FILE
}

/// `path` with `suffix` after its name.
fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Holds the data folder `folder`, trying for `wait`, and keeps a copy of its database, settled and read, and of its files but
/// those left out on purpose (`docs/release/DATA.md`), each read back, under [`KEPT`] and `from`, the version that wrote it. A copy already kept for that version is never written over: where the data
/// has changed since, as when the app before this one was used again, another is kept beside it.
///
/// # Errors
///
/// [`Stops`], with the data as it was.
pub fn keep(folder: &Path, from: &str, wait: Duration) -> Result<Kept, Stops> {
    let hold = held(folder, wait)?;
    keep_held(folder, from).map(|copy| Kept { copy, hold })
}

/// `folder` held, when it is not the Kotlin app's own and has a database.
fn held(folder: &Path, wait: Duration) -> Result<Hold, Stops> {
    // Asked first, so that a folder with nothing in it gains no lock's file.
    if !folder.join(DATABASE).try_exists().map_err(|error| Stops::Io(error.to_string()))? {
        return Err(Stops::Nothing);
    }
    held_or_empty(folder, wait)
}

/// [`keep`] for whoever holds the folder already: a second hold let go of would let go of the first on Linux and the Mac.
pub(crate) fn keep_held(folder: &Path, from: &str) -> Result<Copied, Stops> {
    let said = |error: io::Error| Stops::Io(error.to_string());
    if !plain(from) {
        return Err(Stops::Io("the version that wrote the data has no plain name".to_string()));
    }
    let part = folder.join(format!("{KEPT}{from}.making"));
    // Left by a start that was cut off: never whole, or it would have its name.
    if part.exists() {
        fs::remove_dir_all(&part).map_err(said)?;
    }
    let made = make(folder, &part).and_then(|files| Ok((read(&part.join(DATABASE))?, files)));
    let made = made.and_then(|((version, everything), files)| {
        let mut place = format!("{KEPT}{from}");
        let mut next = 2;
        while folder.join(&place).try_exists().map_err(said)? {
            let there = folder.join(&place);
            if read(&there.join(DATABASE)).is_ok_and(|kept| kept == (version, everything.clone()))
                && same_files(&there.join(FILES), &part.join(FILES)).unwrap_or(false)
            {
                fs::remove_dir_all(&part).map_err(said)?;
                return Ok(Copied { place, version, held: everything, files });
            }
            place = format!("{KEPT}{from}-{next}");
            next += 1;
        }
        sum_up(&part).map_err(said)?;
        fs::rename(&part, folder.join(&place)).map_err(said)?;
        Ok(Copied { place, version, held: everything, files })
    });
    made.inspect_err(|_| {
        let _ = fs::remove_dir_all(&part);
    })
}

/// What the files of the kept copy at `kept` come to now, a line each.
fn sums(kept: &Path) -> io::Result<String> {
    let mut out = format!("{}  {DATABASE}\n", sha256::hex(&fs::read(kept.join(DATABASE))?));
    if kept.join(FILES).exists() {
        for file in files_in(&kept.join(FILES))? {
            let sum = sha256::hex(&fs::read(kept.join(FILES).join(&file))?);
            out.push_str(&format!("{sum}  {FILES}/{}\n", file.to_string_lossy().replace('\\', "/")));
        }
    }
    Ok(out)
}

/// [`SUMS`] written, and on the disk.
fn sum_up(kept: &Path) -> io::Result<()> {
    let file = kept.join(SUMS);
    fs::write(&file, sums(kept)?)?;
    fs::File::options().write(true).open(file)?.sync_all()
}

/// Whether `name` is a version's: letters, digits, points and dashes, and no way out of the folder.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.contains("..") && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// Whether two folders hold the same files with the same in them.
fn same_files(one: &Path, other: &Path) -> io::Result<bool> {
    let list = |folder: &Path| if folder.exists() { files_in(folder) } else { Ok(Vec::new()) };
    let files = list(one)?;
    if files != list(other)? {
        return Ok(false);
    }
    for file in files {
        if !same(&one.join(&file), &other.join(&file))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The database of `folder`, what lies beside it and its files copied into the new folder `into`, and each read back: how many
/// files.
pub(crate) fn make(folder: &Path, into: &Path) -> Result<usize, Stops> {
    let refused = |error: io::Error| Stops::Io(error.to_string());
    let from = folder.join(DATABASE);
    let files = files_in(folder).map_err(refused)?;
    let sources: Vec<(PathBuf, PathBuf)> = std::iter::once("")
        .chain(BESIDE)
        .map(|suffix| (beside(&from, suffix), beside(&into.join(DATABASE), suffix)))
        .filter(|(source, _)| source.exists())
        .chain(files.iter().map(|file| (folder.join(file), into.join(FILES).join(file))))
        .collect();
    all(&sources)?;
    Ok(files.len())
}

/// Each of `sources` copied to its place and read back.
fn all(sources: &[(PathBuf, PathBuf)]) -> Result<(), Stops> {
    let needs = sources.iter().filter_map(|(source, _)| fs::metadata(source).ok()).map(|meta| meta.len()).sum();
    let said = |error: io::Error| if full(&error) { Stops::NoRoom(needs) } else { Stops::Io(error.to_string()) };
    for (source, to) in sources {
        copy(source, to).map_err(said)?;
        if !same(source, to).map_err(said)? {
            return Err(Stops::Io("a copy did not read back as it was written".to_string()));
        }
    }
    Ok(())
}

/// What [`put_back`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Back {
    /// How many files were put back, the database among them. One that was as it had been is left.
    pub put: usize,
    /// Where what they took the place of lies now, inside the data folder; none where nothing stood in the way.
    pub aside: Option<String>,
    /// How many files there are that the kept copy has not: made since, and left.
    pub since: usize,
}

/// The copy [`keep`] made at `place` put back into `folder`, held meanwhile. What it takes the place of is copied aside first,
/// under `backups/replaced`, and what was made since stays: nothing is lost by going back. Cut off half way, it is only done again.
///
/// # Errors
///
/// [`Stops`]. [`Stops::Nothing`] and [`Stops::Damaged`] are of the kept copy, and nothing was changed then.
pub fn put_back(folder: &Path, place: &str, wait: Duration) -> Result<Back, Stops> {
    let _hold = held_or_empty(folder, wait)?;
    put_back_held(folder, place)
}

/// [`held`] for a folder whose database may be gone: that is when somebody wants it back.
fn held_or_empty(folder: &Path, wait: Duration) -> Result<Hold, Stops> {
    if neue_profile::is_kotlins_folder(folder).map_err(|why| Stops::Io(why.to_string()))? {
        return Err(Stops::NotYet);
    }
    let said = |error: io::Error| Stops::Io(error.to_string());
    lock::take(&folder.join(lock::KOTLINS), wait).map_err(said)?.ok_or(Stops::Open)
}

/// [`put_back`] for whoever holds the folder already.
pub(crate) fn put_back_held(folder: &Path, place: &str) -> Result<Back, Stops> {
    let said = |error: io::Error| Stops::Io(error.to_string());
    let kept = folder.join(place);
    if !place.strip_prefix(KEPT).is_some_and(plain) || !kept.join(DATABASE).try_exists().map_err(said)? {
        return Err(Stops::Nothing);
    }
    if fs::read_to_string(kept.join(SUMS)).ok() != Some(sums(&kept).map_err(said)?) {
        return Err(Stops::Damaged("the kept copy is not as it was made".to_string()));
    }
    read(&kept.join(DATABASE))?;

    let files = if kept.join(FILES).exists() { files_in(&kept.join(FILES)).map_err(said)? } else { Vec::new() };
    let mut puts = Vec::new();
    let mut stood = Vec::new();
    let database = folder.join(DATABASE);
    let lies_beside = ["-journal", "-wal", "-shm"].map(|suffix| beside(&database, suffix));
    if !database.exists()
        || lies_beside.iter().any(|path| path.exists())
        || !same(&kept.join(DATABASE), &database).map_err(said)?
    {
        puts.push((kept.join(DATABASE), database.clone()));
        stood.extend(["", "-journal", "-wal"].map(|suffix| PathBuf::from(format!("{DATABASE}{suffix}"))));
    }
    for file in &files {
        let (from, to) = (kept.join(FILES).join(file), folder.join(file));
        if !to.exists() || !same(&from, &to).map_err(said)? {
            puts.push((from, to));
            stood.push(file.clone());
        }
    }
    stood.retain(|file| folder.join(file).exists());

    // Everything that will be written over is safe before anything is.
    let mut aside = None;
    if !stood.is_empty() {
        let mut name = REPLACED.to_string();
        let mut next = 2;
        while folder.join(&name).exists() {
            name = format!("{REPLACED}-{next}");
            next += 1;
        }
        let part = folder.join(format!("{REPLACED}.making"));
        if part.exists() {
            fs::remove_dir_all(&part).map_err(said)?;
        }
        let copies: Vec<_> = stood.iter().map(|file| (folder.join(file), part.join(file))).collect();
        let moved = all(&copies).and_then(|()| fs::rename(&part, folder.join(&name)).map_err(said));
        if let Err(why) = moved {
            let _ = fs::remove_dir_all(&part);
            return Err(why);
        }
        aside = Some(name);
    }
    // All of it is on the disk before the first takes its place, so a full disk is met with nothing changed.
    let new: Vec<_> = puts.iter().map(|(from, to)| (from.clone(), beside(to, ".putting"))).collect();
    all(&new).inspect_err(|_| {
        for (_, new) in &new {
            let _ = fs::remove_file(new);
        }
    })?;
    for (_, to) in &puts {
        if *to == database {
            // A log left beside another database is read into it, so it goes first. It is among what was set aside.
            for path in lies_beside.iter().filter(|path| path.exists()) {
                fs::remove_file(path).map_err(said)?;
            }
        }
        fs::rename(beside(to, ".putting"), to).map_err(said)?;
    }
    let since = files_in(folder).map_err(said)?.iter().filter(|file| files.binary_search(file).is_err()).count();
    Ok(Back { put: puts.len(), aside, since })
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
