//! What a start does with a folder taken over from the Kotlin app before anything of it is read (`docs/rust/R8.md`, "The first
//! start on somebody's data"): the first time, and each time the Kotlin app has been used in between, everything is kept as it
//! is ([`adopt`]); and where the person asked for it in Settings, what was kept is put back. A folder of the preview's own has
//! none of this, and no build given to anybody can open another ([`DataRoot::open_taken_at`]).
//!
//! It is a start's work because nothing else has the files open then. Whoever calls it holds the folder already.

use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use neue_core::kotlin;
use neue_profile::{DataRoot, Refusal};
use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::adopt::{self, Back, Copied, Home, KEPT, Stops, moment};
use crate::check::DATABASE;
use crate::watch::Watch;
use crate::{OpenError, schema};

/// How often a way back that is cut off in the middle is gone on with before the app opens all the same.
const TRIES: usize = 3;

/// Which version last opened the folder: the Kotlin app writes it, and so does this one (`BackupCenter`).
const LAST: &str = "backups/last-version.txt";

/// The versions of this app that have opened the folder, a line each. Where [`LAST`] names another, the Kotlin app was here since.
const TAKEN_BY: &str = "backups/taken-by.txt";

/// The kept copy the next start puts back; under it [`BEGUN`], and a line for each start that was stopped in the middle.
const ASKED: &str = "backups/put-back.txt";

/// What [`ASKED`] says from before the first thing is changed: whatever stops a start after that, everything is not as it was (B1476).
const BEGUN: &str = "begun";

/// The version whose database was away at a start ([`Began::Gone`]). While this is here, a database that is not of our own making is
/// that one come back, whatever [`LAST`] says by then.
const GONE: &str = "backups/gone.txt";

/// SQLite's `application_id` of a database this app made in the Kotlin app's place, where there was none: "NEUE". The Kotlin app
/// sets none and passes over it.
pub(crate) const OURS: i32 = 0x4E45_5545;

/// What a start found to do.
#[derive(Debug)]
pub enum Began {
    /// Nothing.
    AsEver,
    /// The Kotlin app's data was kept.
    Kept(Copied),
    /// The folder was used, and its database is not in it.
    Gone,
    /// What was kept is in its place again.
    PutBack(Back),
    /// It was asked for and could not be. Everything is as it was, but for [`Stops::Midway`]: then it was tried [`TRIES`] times.
    NotPutBack(Stops),
}

#[allow(clippy::needless_pass_by_value)] // Handed to `map_err`, which gives it away.
fn refused(why: Refusal) -> Stops {
    Stops::Io(why.to_string())
}

/// What a small file of ours says, trimmed; nothing where it is not there.
fn said(root: &DataRoot, name: &str) -> String {
    let text = root.read(name).ok().and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default();
    kotlin::trim(&text).to_string()
}

/// The same where what is done next goes by it: asked for again for a moment where another program holds it, and never taken for one that
/// says nothing. The app before this one would else be another's, and a way back that was asked for let go of (B1423).
fn surely_said(root: &DataRoot, name: &str) -> Result<String, Stops> {
    let mut tries = 0;
    loop {
        match root.read(name) {
            Err(_) if root.is_none(name) => return Ok(String::new()),
            Err(_) if tries < 5 => std::thread::sleep(Duration::from_millis(40)),
            read => {
                let text = String::from_utf8(read.map_err(refused)?).unwrap_or_default();
                return Ok(kotlin::trim(&text).to_string());
            }
        }
        tries += 1;
    }
}

/// Whether the database at `path` is one this app made ([`OURS`]), read from its header and nothing of it touched.
fn made_here(path: &std::path::Path) -> bool {
    use std::io::Read;
    let mut head = [0; 72];
    std::fs::File::open(path).and_then(|mut file| file.read_exact(&mut head)).is_ok()
        && head[68..] == OURS.to_be_bytes()
}

/// Whether a folder taken over is there at all: asked before it is held, which would be the first thing written. One that went with
/// its drive is not somebody new, and an empty Neue in its place would look like every deck lost.
///
/// # Errors
///
/// [`Stops::Away`], with nothing made.
pub fn is_there(root: &DataRoot) -> Result<(), Stops> {
    if !root.taken() || root.list_top().is_ok() {
        return Ok(());
    }
    Err(Stops::Away(root.describe()))
}

/// Whether the library in `root` can be opened, asked of a file that is read and never written, before anything of a start is. None
/// there is somebody new. One that is damaged is not refused: it is set aside ([`crate::set_aside`]), and a backup put in its place;
/// nor is one with a write cut off beside it, which opening it settles; nor one on a full disk; nor any where a way back was asked for, which may be the
/// mending of it.
///
/// # Errors
///
/// Another program has it, a newer app wrote it, or it does not read. An app with nothing in it would look like every deck lost.
pub fn opens(root: &DataRoot) -> Result<(), OpenError> {
    let path = root.file_path(crate::file(root)).map_err(OpenError::Wall)?;
    if is_asked(root) || matches!(path.try_exists(), Ok(false)) {
        return Ok(());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    match Connection::open_with_flags(&path, flags).and_then(|library| schema::version(&library)) {
        Ok(version) if version > schema::VERSION => Err(OpenError::Newer { version }),
        Ok(_) => Ok(()),
        // Read only, SQLite will not settle what was cut off (`SQLITE_READONLY_ROLLBACK` and its like).
        Err(why) => match why.sqlite_error_code() {
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase | ErrorCode::ReadOnly) => Ok(()),
            // Said by what comes next, which knows how much is needed: the copy of a first start, or the opening itself.
            _ if crate::no_room(&why) => Ok(()),
            // The same where not even a new file can be made: it is the log's index that would not open, and the library does.
            Some(ErrorCode::CannotOpen) if path.is_file() && std::fs::File::open(&path).is_ok() => Ok(()),
            _ => Err(why.into()),
        },
    }
}

/// Whether `why` a library did not open is that another program has it now, which may let it go.
#[must_use]
pub fn busy(why: &OpenError) -> bool {
    matches!(why, OpenError::Sqlite(why)
        if matches!(why.sqlite_error_code(), Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)))
}

/// Why the library did not open, as the person is told it.
#[must_use]
pub fn not_opened(why: &OpenError) -> String {
    let why = match why {
        why if busy(why) => "Another program has it open. Close that program, then open Neue again.".to_string(),
        OpenError::Newer { version } => Stops::Newer(*version).to_string(),
        why => format!("It says: {why}."),
    };
    format!("Your library could not be opened, and nothing was changed. {why}")
}

/// The start of `version` on `root`, which is held.
///
/// # Errors
///
/// The data could not be kept, so the app must not open it: it is as it was.
pub fn begin(root: &DataRoot, version: &str) -> Result<Began, Stops> {
    begin_watched(root, version, &Watch::default())
}

/// [`begin`], with `watch` told how far its copy is, and asked at each file whether it is to stop.
///
/// # Errors
///
/// As [`begin`]'s, and [`Stops::Asked`].
pub fn begin_watched(root: &DataRoot, version: &str, watch: &Watch) -> Result<Began, Stops> {
    if !root.taken() {
        return Ok(Began::AsEver);
    }
    is_there(root)?;
    // The library lies in this folder on every desk, and Android gives an app's own no links.
    if let Some(folder) = root.file_path(DATABASE).map_err(refused)?.parent() {
        adopt::no_link_leads_out(folder)?;
    }
    // Before a way back, which would refuse a copy with one file spoilt.
    adopt::mend(root, &places(root)?.0, is_asked(root), watch)?;
    let asking = said(root, ASKED);
    let mut asked = asking.lines();
    if let Some(place) = asked.next()
        && ours(root)
    {
        let (folder, library) = places(root)?;
        let (tried, begun) = asked.fold((0, false), |(n, _), line| (n + usize::from(line != BEGUN), true));
        let begins = || {
            // What follows is put in its place file by file, and by no door of the folder's.
            root.line_stands().map_err(refused)?;
            if begun {
                return Ok(());
            }
            root.write(ASKED, format!("{asking}\n{BEGUN}").as_bytes()).map_err(refused)?;
            moment();
            Ok(())
        };
        let mut done = adopt::put_back_held(Home { folder: &folder, library: &library }, place, watch, begins);
        // As it was is half put back, where an earlier start was cut off in the middle.
        if begun {
            done = done.map_err(Stops::halfway);
        }
        // Stopped by the person, it is still asked for.
        if matches!(done, Err(Stops::Asked)) {
            return Err(Stops::Asked);
        }
        if let Err(why @ Stops::Midway(_)) = &done
            && tried + 1 < TRIES
        {
            let begun = if begun { asking } else { format!("{asking}\n{BEGUN}") };
            root.write(ASKED, format!("{begun}\ntried").as_bytes()).map_err(refused)?;
            moment();
            return Err(why.clone());
        }
        root.remove_file(ASKED).map_err(refused)?;
        moment();
        return Ok(done.map_or_else(Began::NotPutBack, Began::PutBack));
    }
    keep(root, version, watch)
}

/// [`begin`] in a process that may be opened more than once, as Android's is: once it has succeeded, `done` says so and the data is open
/// already. One that stopped is tried again, since nothing was kept; and two at once wait for each other.
///
/// # Errors
///
/// As [`begin`]'s, at every try until one succeeds.
pub fn begin_once(root: &DataRoot, version: &str, done: &Mutex<bool>, watch: &Watch) -> Result<Began, Stops> {
    let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
    if *done {
        return Ok(Began::AsEver);
    }
    let began = begin_watched(root, version, watch)?;
    *done = true;
    Ok(began)
}

/// The folder, and the library, which on Android lies in another.
fn places(root: &DataRoot) -> Result<(PathBuf, PathBuf), Stops> {
    let backups = root.file_path("backups").map_err(refused)?;
    let folder = backups.parent().ok_or(Stops::Nothing)?.to_path_buf();
    Ok((folder, root.file_path(DATABASE).map_err(refused)?))
}

/// Whether the last to open the folder was this app, in any of its versions.
fn ours(root: &DataRoot) -> bool {
    said(root, TAKEN_BY).lines().any(|one| one == said(root, LAST))
}

/// The library of `root`, which is held, came back while `version` is open: one the Kotlin app left is kept before it is opened, as at
/// a start, and this app is the last to have opened it. A way back that was asked for stays the next start's: this one goes on with
/// what is in its memory.
///
/// # Errors
///
/// As [`begin`]'s.
pub fn came_back(root: &DataRoot, version: &str) -> Result<(), Stops> {
    if !root.taken() {
        return Ok(());
    }
    is_there(root)?;
    if let Began::Kept(_) = keep(root, version, &Watch::default())? {
        root.write(LAST, version.as_bytes()).map_err(refused)?;
        moment();
    }
    Ok(())
}

/// Whether `version` is the last app to have opened the folder. The Kotlin app says so there too, and leaves no other word of itself.
#[must_use]
pub fn last_here(root: &DataRoot, version: &str) -> bool {
    said(root, LAST) == version
}

/// What a start does but for a way back.
fn keep(root: &DataRoot, version: &str, watch: &Watch) -> Result<Began, Stops> {
    let (folder, database) = places(root)?;
    let last = surely_said(root, LAST)?;
    let mut by: Vec<String> = surely_said(root, TAKEN_BY)?.lines().map(str::to_string).collect();
    let ours = by.contains(&last);
    if !ours && is_asked(root) {
        // The Kotlin app was used after it was asked for: what was made there since is not to be written over.
        root.remove_file(ASKED).map_err(refused)?;
        moment();
    }

    let write = |name: &str, text: &str| {
        root.create_dir("backups").and_then(|()| root.write(name, text.as_bytes())).map_err(refused)?;
        moment();
        Ok::<_, Stops>(())
    };
    if !database.try_exists().map_err(|why| Stops::Io(format!("{DATABASE}: {why}")))? {
        // Away for one start (a synced folder not down yet, a file in quarantine): once it is back it is kept as at any first start,
        // though the window makes an empty database in its place and writes this version down as the last.
        if !last.is_empty() || !adopt::files_in(&folder)?.is_empty() {
            if root.is_none(GONE) {
                write(GONE, &last)?;
            }
            if !by.iter().any(|one| one == version) {
                by.push(version.to_string());
                write(TAKEN_BY, &by.join("\n"))?;
            }
            return Ok(Began::Gone);
        }
        // Somebody new, with nothing to keep, now or at the next start.
        write(TAKEN_BY, version)?;
        write(LAST, version)?;
        return Ok(Began::AsEver);
    }
    let gone = !root.is_none(GONE) && !made_here(&database);
    let from = if gone { surely_said(root, GONE)? } else { last };
    let began = if ours && !gone {
        Began::AsEver
    } else {
        let home = Home { folder: &folder, library: &database };
        let mut kept = adopt::keep_held(home, &plain(&from), watch)?;
        // Before the folder is taken over, so that a start cut off in it does it again.
        (kept.recovered, kept.unrecovered) = adopt::recover(home);
        Began::Kept(kept)
    };
    if !by.iter().any(|one| one == version) {
        by.push(version.to_string());
        write(TAKEN_BY, &by.join("\n"))?;
    }
    if gone {
        root.remove_file(GONE).map_err(refused)?;
        moment();
    }
    Ok(began)
}

/// How old a half is before a start takes it away: as old as one that a sync's place is rid of.
const A_DAY: Duration = Duration::from_hours(24);

/// What an app that was ended left half written beside its places long ago taken away (B1375): this one's and the Kotlin app's, in the folders
/// the app itself writes. Of the backups only what lies beside them, since a kept copy of the data stays as it was made; and none of a
/// seminar's sound, whose own start asks what each half holds. For whoever holds the folder, once [`begin`] kept what there was. How many went.
pub fn clear_halves(root: &DataRoot) -> usize {
    let folders = adopt::NOT_MADE_AGAIN.iter().chain(&["lab", "sync"]).filter(|folder| **folder != "seminar-audio");
    folders.map(|folder| root.clear_halves(folder, *folder != "backups", A_DAY)).sum()
}

/// A version as part of a folder's name. One from before the app wrote which it was has none.
fn plain(version: &str) -> String {
    let name: String = version.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' }).collect();
    let name = name.replace("..", "-");
    if name.is_empty() { "earlier".to_string() } else { name }
}

/// The copies kept in `root`: their places, the last made last. A copy that was cut off is none.
#[must_use]
pub fn kept(root: &DataRoot) -> Vec<String> {
    if !root.taken() {
        return Vec::new();
    }
    let prefix = KEPT.trim_start_matches("backups/");
    let names = root.list("backups").unwrap_or_default();
    let mut found: Vec<_> = names
        .into_iter()
        .filter(|name| name.starts_with(prefix) && !name.ends_with(".making"))
        .filter_map(|name| {
            let place = format!("backups/{name}");
            let (_, at) = root.stamp(&format!("{place}/{}", adopt::SUMS)).ok()?;
            Some((at, place))
        })
        .collect();
    found.sort();
    found.into_iter().map(|(_, place)| place).collect()
}

/// When this app last started over the Kotlin app's data for the first time, by the copy it kept of it; none where it never did.
#[must_use]
pub fn began(root: &DataRoot) -> Option<i64> {
    kept_at(root, &kept(root).pop()?)
}

/// When the copy at `place` was made, in milliseconds since 1970: as this app first opened what that version had left.
#[must_use]
pub fn kept_at(root: &DataRoot, place: &str) -> Option<i64> {
    let (_, at) = root.stamp(&format!("{place}/{}", adopt::SUMS)).ok()?;
    i64::try_from(at.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis()).ok()
}

/// The version that wrote what is kept at `place`, as a person knows it.
#[must_use]
pub fn version_of(place: &str) -> &str {
    let version = place.strip_prefix(KEPT).unwrap_or(place);
    version.split('-').next().filter(|version| !version.is_empty()).unwrap_or(version)
}

/// The copy kept at `place` is to be put back by the next start.
///
/// # Errors
///
/// It is none of [`kept`], or the asking could not be written.
pub fn ask_back(root: &DataRoot, place: &str) -> Result<(), Stops> {
    if !kept(root).iter().any(|one| one == place) {
        return Err(Stops::Nothing);
    }
    root.write(ASKED, place.as_bytes()).map_err(refused)
}

/// The same, taken back.
///
/// # Errors
///
/// The asking could not be removed.
pub fn ask_no_more(root: &DataRoot) -> Result<(), Stops> {
    if is_asked(root) { root.remove_file(ASKED).map_err(refused) } else { Ok(()) }
}

/// The copy the next start puts back, if any.
#[must_use]
pub fn asked(root: &DataRoot) -> Option<String> {
    said(root, ASKED).lines().next().filter(|_| root.taken()).map(str::to_string)
}

/// Whether the next start puts something back.
#[must_use]
pub fn is_asked(root: &DataRoot) -> bool {
    root.taken() && !said(root, ASKED).is_empty()
}

/// How many of a taken folder's files do not read, by the folder at the top they lie in: each is left as it is.
#[must_use]
pub fn unread(root: &DataRoot) -> Vec<(String, usize)> {
    let Ok((folder, _)) = places(root) else { return Vec::new() };
    let read = crate::files::read_all(&folder, &["secrets", "cli-run", "browser", "backups"]);
    let mut out: Vec<(String, usize)> = Vec::new();
    for (kind, tally) in read.kinds.iter().filter(|(_, tally)| tally.unread > 0) {
        let top = kind.split('/').next().unwrap_or(kind).to_string();
        match out.iter_mut().find(|(name, _)| *name == top) {
            Some((_, files)) => *files += tally.unread,
            None => out.push((top, tally.unread)),
        }
    }
    out
}
