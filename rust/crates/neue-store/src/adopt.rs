//! The first start on the Kotlin app's data (`docs/rust/R8.md`, "The first start on somebody's data"): before anything of it
//! is changed, the folder is held, and its database copied, settled, read whole and kept beside the backups, with every file
//! a person made. What cannot be copied and read is left as it was, and why is said. [`put_back`] is the way back: what was
//! kept in its place again, and what stood there set aside, never deleted.
//!
//! **By a folder's name alone the door is shut.** [`keep`] and [`put_back`] refuse a folder the Kotlin app uses on this machine
//! ([`Stops::NotYet`]): only made-up homes and copies are opened so. The app that takes its place comes by [`crate::start`], whose
//! folder `neue_profile::DataRoot::open` gave it (`docs/rust/R8.md`, "The door").
//!
//! The database is copied with what lies beside it. A write that was cut off, by a crash or by Android ending the app,
//! leaves a journal or a log there, and the file alone does not show it. SQLite settles that on the copy, never on the
//! original.

use std::fs;
use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::ai::swarm::campaign_log;
use neue_core::ai::swarm::swarm_paths;
use neue_core::sync::sha256;
use neue_profile::lock::{self, Hold};
use neue_profile::{DataRoot, names_settled, once_let_go, removed_once_let_go, system_words};
use rusqlite::{Connection, ErrorCode};

use crate::check::{DATABASE, Snapshot};
use crate::schema;
use crate::watch::Watch;

/// The folder the copy is kept in, inside the data folder; the version that wrote the data follows.
pub const KEPT: &str = "backups/before-";

/// What SQLite may leave beside a database. The third is made again from the second, so it is not copied.
const BESIDE: [&str; 2] = ["-journal", "-wal"];

/// The files, inside the kept folder.
const FILES: &str = "files";

/// What each file of the kept copy came to, a line each, inside it: written last, and held against them before any is put back.
pub(crate) const SUMS: &str = "sums.txt";

/// The kept copies whose files were not all waited for ([`WAITS`]), a line each: the next start looks at them ([`mend`]). After a tab, how
/// many of a copy's files the starts since are done with.
pub(crate) const UNSETTLED: &str = "backups/unsettled.txt";

/// Where [`mend`] makes a file again, outside the copy, which may hold nothing its [`SUMS`] do not name.
const MENDING: &str = "backups/mending.tmp";

/// What [`put_back`] took the place of, inside the data folder.
const REPLACED: &str = "backups/replaced";

/// What this device and its place last agreed (`SyncMemory.kt`, `neue_pages::sync`), with what a sync that was cut off
/// put up and took, the place last. It holds for the one library it was agreed with: beside an older one, every deck that lacks would be taken for deleted here, and deleted on every other device. So
/// it goes back whole with its library or is taken out, and until the last of it is there the place is met afresh, which
/// deletes nothing.
const AGREED: [&str; 7] = [
    "sync/lists.txt",
    "sync/taken.jsonl",
    "sync/state.json",
    "sync/aside.txt",
    "sync/folders.json",
    "sync/library.txt",
    "sync/place.txt",
];

/// Folders the kept copy leaves out: what is made again when it is missing, what is only of this moment (an update's
/// script reads `alive.json`, a second start `neue.open`, and one put back would speak for an app that is not running), and what is too large to have twice, which the app that takes over never writes over. The keys are left out so that they lie in one place only, a run's token of long ago
/// with them. What says whom this device lets in stays as it stands: the phones it trusts and the last letter from each (`ai/remote`),
/// what it said yes to (`ai/run`), the Lounge's members. An older one put back would let in again whom the person let go of since. The
/// Lounge's rooms are left out too: a duel that was on then is over, and both hands are in it.
/// A `*` is any one name.
const LEFT: &[&str] = &[
    "ai/cache",
    "ai/remote",
    "ai/run",
    "backups",
    "browser",
    "card-art",
    "card-art-hd",
    "cli-run",
    "fxcache",
    "logs",
    "lounge/.members.json.tmp",
    "lounge/members.json",
    "lounge/members.json.tmp",
    "lounge/rooms",
    "neue.open",
    "open",
    "operator/alive.json",
    "operator/quit",
    "operator/update.log",
    "present/*/takes",
    "recovered/cut-off",
    "secrets",
    "seminar-audio",
    "updates",
    "voice",
];

/// What the app keeps that nothing makes again. The Kotlin app follows a link one of these is, to another drive as it may be; this one
/// opens only what lies in the data folder itself, so what is behind it would look like nothing at all.
pub(crate) const NOT_MADE_AGAIN: [&str; 16] = [
    "ai",
    "backups",
    "companion",
    "custom-art",
    "deckversions",
    "duel",
    "effects",
    "guide-art",
    "lounge",
    "operator",
    "present",
    "secrets",
    "seminar-audio",
    "shootout",
    "site",
    "world",
];

/// How deep in one of [`NOT_MADE_AGAIN`] a link is looked for: `ai/decks` and what is in it. A deeper one is counted as the copy is made.
const LINK_LEVELS: usize = 3;

/// Why the data was not taken over. In every case it is as it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stops {
    /// The folder is the Kotlin app's own, and the switch has not come.
    NotYet,
    /// The data folder is not there: which.
    Away(String),
    /// Something of the person's is a link to another place, which this app does not follow: where, inside the data folder.
    Linked(String),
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
    /// The system refused a file: which, and its own words.
    Io(String),
    /// The person closed the window that shows it: nothing half made is left, and the next start begins again.
    Asked,
    /// The way back was cut off in the middle, and what was done of it could not be undone.
    Midway(String),
}

impl Stops {
    /// The same, met by a way back that an earlier start had begun: nothing was changed now, but it is still only partly done.
    pub(crate) fn halfway(self) -> Self {
        match self {
            Self::NoRoom(bytes) => {
                Self::Midway(format!("Neue needs {} MB of free space {}", bytes.div_ceil(1_000_000), crate::ROOM_ON))
            }
            Self::Io(why) => Self::Midway(why),
            Self::Nothing => Self::Midway("the copy it is put back from is gone".to_string()),
            Self::Damaged(_) => Self::Midway("the copy it is put back from does not read".to_string()),
            Self::Newer(_) => Self::Midway("the copy it is put back from was made by a newer Neue".to_string()),
            // The person's own stop, and what is said of the folder before a way back begins.
            why => why,
        }
    }
}

impl std::fmt::Display for Stops {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotYet => write!(f, "this version does not open the app's own data yet"),
            Self::Away(folder) => write!(
                f,
                "Your data folder is not there: {folder}. If it is on a drive or in a synced folder that is away, bring it back \
                 and open Neue again. Nothing was made in its place."
            ),
            Self::Linked(place) => write!(
                f,
                "In your data folder, {place} is a link to another place, and Neue opens only what is in the folder itself. Put \
                 what it leads to where the link is, then open Neue again. Nothing was changed."
            ),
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
                "Neue needs {} MB of free space to keep a copy of your decks before it updates them. Nothing was changed. Make room \
                 {}, then open Neue again.",
                bytes.div_ceil(1_000_000),
                crate::ROOM_ON
            ),
            Self::Io(why) => write!(f, "Your data could not be opened, so nothing was changed: {why}"),
            Self::Asked => {
                write!(f, "It was stopped before it was done. Nothing is lost: open Neue again and it begins anew.")
            }
            Self::Midway(why) => {
                write!(f, "Your data is only partly put back: {why}. Open Neue again and it goes on. Nothing is lost.")
            }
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
    /// How many links lie in the folder. What one leads to is not in the copy.
    pub links: usize,
    /// How many files that the Kotlin app was cut off in the saving of were copied to [`RECOVERED`] ([`recover`]).
    pub recovered: usize,
    /// How many of those could not be copied.
    pub unrecovered: usize,
}

/// Where they are put, for the person to look at: never read by the app. In a folder of their own there, since what lies in it is in the
/// kept copy by its first name, and a start that is cut off would else find the data changed and keep it a second time.
pub const RECOVERED: &str = "recovered/cut-off";

/// A moment something was written, removed or named: a test ends the process at each in turn (`ends`).
#[cfg(not(test))]
pub(crate) const fn moment() {}
#[cfg(test)]
pub(crate) use ends::moment;

/// Where the data lies: its folder, and its library, which Android keeps in another ([`DataRoot::file_path`] knows). In a kept copy
/// the two lie together whatever the system.
///
/// [`DataRoot::file_path`]: neue_profile::DataRoot::file_path
#[derive(Debug, Clone, Copy)]
pub(crate) struct Home<'a> {
    pub folder: &'a Path,
    pub library: &'a Path,
}

impl Home<'_> {
    /// The name `path` has in a copy.
    fn name<'p>(&self, path: &'p Path) -> &'p Path {
        let beside = path.parent() == self.library.parent();
        match path.file_name().filter(|name| beside && name.to_string_lossy().starts_with(DATABASE)) {
            Some(name) => Path::new(name),
            None => path.strip_prefix(self.folder).unwrap_or(path),
        }
    }
}

/// The system's refusal of `path`, which is named from the data folder `within`: a whole path holds the person's name.
fn refused(within: &Path, path: &Path, error: &io::Error) -> Stops {
    let name = path.strip_prefix(within).unwrap_or(path);
    Stops::Io(format!("{}: {}", name.display(), system_words(&error.to_string())))
}

/// Whether the disk, a quota or the file system's own limit had no room.
fn full(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded | io::ErrorKind::FileTooLarge)
}

/// `from` copied to `to`, its folder made. It is not waited for: thousands of files are, many at once, by [`settled`], before anything
/// counts on them. The copy keeps the time it was last changed, by which sync tells the newer of two, and may be written whether or
/// not the first may.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
        moment();
    }
    #[cfg(test)]
    ends::cut(from, to);
    once_let_go(|| fs::copy(from, to))?;
    moment();
    once_let_go(|| writable(to))?;
    let written = once_let_go(|| fs::File::options().write(true).open(to))?;
    if let Ok(changed) = fs::metadata(from)?.modified() {
        written.set_modified(changed)?;
        moment();
    }
    Ok(())
}

/// `path` made one that its owner may write.
fn writable(path: &Path) -> io::Result<()> {
    let mut may = fs::metadata(path)?.permissions();
    if !may.readonly() {
        return Ok(());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        may.set_mode(may.mode() | 0o200);
    }
    #[cfg(not(unix))]
    #[allow(clippy::permissions_set_readonly_false)] // The lint is about Unix, where it lets everybody write.
    may.set_readonly(false);
    fs::set_permissions(path, may)
}

/// `new` in the place of `to`. Windows puts nothing over a file that may only be read.
fn put_over(new: &Path, to: &Path) -> io::Result<()> {
    #[cfg(not(unix))]
    if to.is_file() {
        once_let_go(|| writable(to))?;
    }
    #[cfg(test)]
    ends::may_be_named()?;
    once_let_go(|| fs::rename(new, to))?;
    names_settled(to)?;
    moment();
    Ok(())
}

/// How many files are waited for at once: a disk takes many together in little more time than one.
const AT_ONCE: usize = 16;

/// How long the first start waits for the person's files in the copy. A slow disk with many could take longer than
/// the 120 seconds after which the operator's update puts the old app back, at every try. By then the system has written most of what
/// it was given by itself; the library and the sums are waited for whatever it takes, and where a file was not, the next start looks at
/// the copy ([`UNSETTLED`]).
const WAITS: Duration = Duration::from_secs(45);

/// `files` on the disk, with every folder on the way to each from `within`, that one too, where a system lets a folder be waited for.
/// Without the folders a power cut leaves a file with no name, and without the files a name with nothing in it.
fn settled(within: &Path, files: &[&Path]) -> io::Result<()> {
    files_settled(files, || false)?;
    names_on_the_way(within, files)
}

/// [`settled`], which waits for no more files once it is `until`, nor for anything more once `watch` is told to stop: what it was asked
/// of is then thrown away. Whether every one was waited for.
fn settled_by(within: &Path, files: &[&Path], until: Instant, watch: &Watch) -> io::Result<bool> {
    written_together(within, until, watch);
    let left = AtomicBool::new(false);
    files_settled(files, || {
        let late = watch.stopping() || Instant::now() >= until;
        left.fetch_or(late, Ordering::Relaxed);
        late
    })?;
    if !watch.stopping() {
        names_on_the_way(within, files)?;
    }
    Ok(!left.into_inner())
}

/// The system told to write everything it holds for the disk `within` lies on, which it does in a tenth of the writes that asking file by
/// file takes. It promises nothing by itself, so each file is waited for after it all the same. Other programs' writes are among
/// them, so it has half the time there is `until` then, and the files the rest. Linux alone has it (`syncfs`): Windows and the Mac
/// have no such call for a program, and an older Android ends an app that makes one it does not know.
#[cfg(target_os = "linux")]
fn written_together(within: &Path, until: Instant, watch: &Watch) {
    let begun = Instant::now();
    let until = begun + until.saturating_duration_since(begun) / 2;
    let Ok(folder) = fs::File::open(within) else { return };
    asked_by(until, watch, move || {
        let _ = rustix::fs::syncfs(&folder);
    });
}

/// The system asked by `ask`, in a thread of its own: its answer is waited for no longer than `until`, nor once `watch` is told to stop.
#[cfg(any(target_os = "linux", test))]
fn asked_by(until: Instant, watch: &Watch, ask: impl FnOnce() + Send + 'static) {
    let (tell, done) = std::sync::mpsc::channel();
    let run = move || {
        ask();
        let _ = tell.send(());
    };
    if std::thread::Builder::new().name("written together".into()).spawn(run).is_err() {
        return;
    }
    while !watch.stopping() && Instant::now() < until {
        if !matches!(done.recv_timeout(Duration::from_millis(50)), Err(std::sync::mpsc::RecvTimeoutError::Timeout)) {
            return;
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn written_together(_: &Path, _: Instant, _: &Watch) {}

/// Each of `files` waited for, but those it is too `late` for.
fn files_settled(files: &[&Path], late: impl Fn() -> bool + Sync) -> io::Result<()> {
    std::thread::scope(|scope| {
        let some = files.chunks(files.len().div_ceil(AT_ONCE).max(1)).map(|some| {
            scope.spawn(|| {
                some.iter().take_while(|_| !late()).try_for_each(|file| {
                    let open = once_let_go(|| fs::File::options().write(true).open(file));
                    open.and_then(|file| neue_profile::settled(&file))
                })
            })
        });
        let all: Vec<_> = some.collect();
        all.into_iter()
            .try_for_each(|one| one.join().unwrap_or_else(|_| Err(io::Error::other("a file was not waited for"))))
    })
}

/// The folders of `files` waited for, up to `within`.
#[cfg_attr(not(unix), allow(clippy::unnecessary_wraps))] // Windows waits for no folder.
fn names_on_the_way(within: &Path, files: &[&Path]) -> io::Result<()> {
    #[cfg(unix)]
    {
        let mut folders = std::collections::BTreeSet::new();
        for file in files {
            // Android's library lies in a folder beside this one.
            let inside = file.starts_with(within);
            let up = file.ancestors().skip(1);
            folders.extend(up.take_while(|folder| inside && folder.starts_with(within)));
            folders.extend(file.parent());
        }
        for folder in folders {
            neue_profile::folder_settled(folder)?;
        }
    }
    #[cfg(not(unix))]
    let _ = (within, files);
    Ok(())
}

/// Whether two files hold the same, read a piece at a time: several are looked at at once, and the largest may be the size of the memory.
fn same(one: &Path, other: &Path) -> io::Result<bool> {
    const PIECE: usize = 1 << 16;
    if fs::metadata(one)?.len() != fs::metadata(other)?.len() {
        return Ok(false);
    }
    let open = |path: &Path| fs::File::open(path).map(|file| io::BufReader::with_capacity(PIECE, file));
    let (mut one, mut other) = (open(one)?, open(other)?);
    loop {
        let (a, b) = (one.fill_buf()?, other.fill_buf()?);
        let read = a.len().min(b.len());
        if read == 0 {
            return Ok(a.len() == b.len());
        }
        if a[..read] != b[..read] {
            return Ok(false);
        }
        one.consume(read);
        other.consume(read);
    }
}

/// Whether `path`, inside the data folder, is one of [`LEFT`].
fn left_out(path: &Path) -> bool {
    LEFT.iter().any(|left| {
        let mut parts = path.components();
        left.split('/').all(|one| parts.next().is_some_and(|part| one == "*" || part.as_os_str() == one))
    }) || path.parent() == Some(Path::new("ai")) && path.file_name().is_some_and(is_login)
}

/// Ai's keys as they lay before 1.0.99, one half written (`.credentials.tmp`) too.
fn is_login(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    name.starts_with("credentials.") || name.starts_with(".credentials")
}

/// Whether nothing of the person's in `folder` is a link that leads out of it ([`NOT_MADE_AGAIN`]). One that leads nowhere is one too: its
/// drive is away.
pub(crate) fn no_link_leads_out(folder: &Path) -> Result<(), Stops> {
    let own = fs::canonicalize(folder).map_err(|error| refused(folder, folder, &error))?;
    let mut left: Vec<(PathBuf, usize)> = NOT_MADE_AGAIN.iter().map(|name| (PathBuf::from(name), 1)).collect();
    while let Some((path, level)) = left.pop() {
        let here = folder.join(&path);
        let said = |error: io::Error| refused(folder, &here, &error);
        let kind = match fs::symlink_metadata(&here) {
            Ok(there) => there.file_type(),
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(said(error)),
        };
        if kind.is_symlink() {
            if !fs::canonicalize(&here).is_ok_and(|real| real.starts_with(&own)) {
                return Err(Stops::Linked(path.to_string_lossy().replace('\\', "/")));
            }
        } else if kind.is_dir() && level < LINK_LEVELS {
            for entry in fs::read_dir(&here).map_err(said)? {
                left.push((path.join(entry.map_err(said)?.file_name()), level + 1));
            }
        }
    }
    Ok(())
}

/// Every file under `folder` that is kept, by its path inside it, in order. The database, what lies beside it and the lock
/// are not among them, nor a link. A folder that cannot be listed is a failure: what is in it would be missed unsaid.
pub(crate) fn files_in(folder: &Path) -> Result<Vec<PathBuf>, Stops> {
    listed(folder).map(|(files, _)| files)
}

/// The same, and how many links were passed by.
fn listed(folder: &Path) -> Result<(Vec<PathBuf>, usize), Stops> {
    let (mut out, mut links) = (Vec::new(), 0);
    let mut folders = vec![PathBuf::new()];
    while let Some(at) = folders.pop() {
        let here = folder.join(&at);
        let said = |error: io::Error| refused(folder, &here, &error);
        for entry in fs::read_dir(&here).map_err(said)? {
            let entry = entry.map_err(said)?;
            let path = at.join(entry.file_name());
            let kind = entry.file_type().map_err(said)?;
            if left_out(&path) {
                continue;
            }
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_symlink() {
                links += 1;
            } else if kind.is_file() && !(at.as_os_str().is_empty() && is_the_apps(&path)) {
                out.push(path);
            }
        }
    }
    out.sort();
    Ok((out, links))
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

/// The files the Kotlin app had written and was cut off in giving their names (B1082): on Windows it deleted the old one first, so the
/// newest a person wrote can lie in `.x.json.tmp`, or `x.json.tmp`, with no `x.json` beside it. Each with the file it was to be. Where that one
/// is there the other may be a half, and is not among them; nor is one of nothing, nor one whose name says of no file.
fn cut_off(folder: &Path) -> Result<Vec<(PathBuf, PathBuf)>, Stops> {
    let persons = |path: &Path| {
        let top = path.components().next().map(|top| top.as_os_str().to_string_lossy().into_owned());
        top.is_some_and(|top| top == "lab" || NOT_MADE_AGAIN.contains(&top.as_str()))
    };
    let mut found = Vec::new();
    for half in files_in(folder)?.into_iter().filter(|path| persons(path)) {
        let name = half.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        // What a restore or a sync wrote ahead there was in the backup or the place, not the person's (`WholeBatch.LEFT`).
        let Some(own) = name.strip_suffix(".tmp").filter(|_| !name.ends_with(crate::folder_place::LEFT)) else {
            continue;
        };
        let own = Path::new(own.strip_prefix('.').unwrap_or(own));
        if own.extension().is_none() {
            continue;
        }
        let own = half.with_file_name(own);
        // One that cannot be asked after may be there.
        let gone = matches!(folder.join(&own).try_exists(), Ok(false));
        if gone && fs::metadata(folder.join(&half)).is_ok_and(|there| there.len() > 0) {
            found.push((half, own));
        }
    }
    Ok(found)
}

/// Each file [`cut_off`] finds copied to [`RECOVERED`], under its own path there. Nothing is deleted, and nothing put in its place: a
/// file can be gone because the person deleted it. How many are there now, and how many could not be; nothing refused stops a start,
/// since each is in the kept copy too. Done twice it does it once. It is not stopped by a window that closes: a file or two are soon
/// done, and one stopped half-way would leave a folder that is not as it was.
pub(crate) fn recover(home: Home<'_>) -> (usize, usize) {
    let folder = home.folder;
    let (mut there, mut refused) = (0, 0);
    // The kept copy listed the same files a moment ago.
    for (half, own) in cut_off(folder).unwrap_or_default() {
        match recovered(folder, &half, &own) {
            Ok(()) => there += 1,
            Err(why) => {
                eprintln!("a file that was being saved was not copied: {}", system_words(&why.to_string()));
                refused += 1;
            }
        }
    }
    (there, refused)
}

fn recovered(folder: &Path, half: &Path, own: &Path) -> io::Result<()> {
    let half = folder.join(half);
    let at = folder.join(RECOVERED).join(own);
    let (stem, kind) = (own.file_stem().unwrap_or_default(), own.extension().unwrap_or_default());
    let mut to = at.clone();
    let mut next = 2;
    while to.try_exists()? {
        if to.is_file() && same(&half, &to)? {
            return Ok(());
        }
        to = at.with_file_name(format!("{} ({next}).{}", stem.to_string_lossy(), kind.to_string_lossy()));
        next += 1;
    }
    // Whole before it has its name: a start that is cut off here is begun again.
    let making = beside(&at, ".making");
    copy(&half, &making)?;
    settled(folder, &[&making])?;
    put_over(&making, &to)
}

/// Holds the data folder `folder`, trying for `wait`, and keeps a copy of its database, settled and read, and of its files but
/// those left out on purpose (`docs/release/DATA.md`), each read back, under [`KEPT`] and `from`, the version that
/// wrote it. A copy already kept for that version is never written over: where the data has changed since, as when the app before this one was used again, another is kept beside it.
///
/// # Errors
///
/// [`Stops`], with the data as it was.
pub fn keep(folder: &Path, from: &str, wait: Duration) -> Result<Kept, Stops> {
    let hold = held(folder, wait)?;
    keep_held(Home { folder, library: &folder.join(DATABASE) }, from, &Watch::default()).map(|copy| Kept { copy, hold })
}

/// `folder` held, when it is not the Kotlin app's own and has a database.
fn held(folder: &Path, wait: Duration) -> Result<Hold, Stops> {
    // Asked first, so that a folder with nothing in it gains no lock's file.
    if !folder.join(DATABASE).try_exists().map_err(|error| Stops::Io(system_words(&error.to_string()).to_string()))? {
        return Err(Stops::Nothing);
    }
    held_or_empty(folder, wait)
}

/// [`keep`] for whoever holds the folder already: a second hold let go of would let go of the first on Linux and the Mac.
pub(crate) fn keep_held(home: Home<'_>, from: &str, watch: &Watch) -> Result<Copied, Stops> {
    let folder = home.folder;
    let said = |error: io::Error| Stops::Io(system_words(&error.to_string()).to_string());
    if !plain(from) {
        return Err(Stops::Io("the version that wrote the data has no plain name".to_string()));
    }
    let part = folder.join(format!("{KEPT}{from}.making"));
    // Left by a start that was cut off: never whole, or it would have its name.
    if part.exists() {
        fs::remove_dir_all(&part).map_err(said)?;
        moment();
    }
    let made = make(home, &part, watch).and_then(|counts| Ok((read(&part.join(DATABASE))?, counts)));
    moment();
    let made = made.and_then(|((version, everything), (files, links))| {
        let mut place = format!("{KEPT}{from}");
        let mut next = 2;
        while folder.join(&place).try_exists().map_err(said)? {
            let there = folder.join(&place);
            let now = sums(&there, watch);
            watch.goes_on()?;
            // One whose sums are gone would not go back, whatever else is in it.
            if fs::read_to_string(there.join(SUMS)).ok() == now.ok()
                && read(&there.join(DATABASE)).is_ok_and(|kept| kept == (version, everything.clone()))
                && same_files(&there.join(FILES), &part.join(FILES)).unwrap_or(false)
            {
                fs::remove_dir_all(&part).map_err(said)?;
                moment();
                return Ok(Copied { place, version, held: everything, files, links, recovered: 0, unrecovered: 0 });
            }
            place = format!("{KEPT}{from}-{next}");
            next += 1;
        }
        // All of it is on the disk before it has the name of a whole copy, and the name before anybody goes by it: once this app has been
        // here, no start after this one makes another.
        let settled = sum_up(folder, &part, watch)?;
        moment();
        watch.goes_on()?;
        if !settled {
            // Before the copy has its name: a list that names one that never came is passed over.
            relist(folder, &place, Some(0))?;
        }
        once_let_go(|| fs::rename(&part, folder.join(&place))).map_err(said)?;
        names_settled(&part).map_err(said)?;
        moment();
        if !settled {
            settled_later(folder, &place);
        }
        Ok(Copied { place, version, held: everything, files, links, recovered: 0, unrecovered: 0 })
    });
    let made = made.inspect_err(|_| {
        let _ = fs::remove_dir_all(&part);
    });
    made.map_err(|why| if let Stops::NoRoom(needs) = why { Stops::NoRoom(needs.max(takes(home))) } else { why })
}

/// What the files of the kept copy at `kept` come to now, a line each.
fn sums(kept: &Path, watch: &Watch) -> Result<String, Stops> {
    let of = |path: &Path| {
        watch.goes_on()?;
        let bytes = fs::read(path).map_err(|error| refused(kept, path, &error))?;
        Ok::<_, Stops>(sha256::hex(&bytes))
    };
    let mut out = format!("{}  {DATABASE}\n", of(&kept.join(DATABASE))?);
    if kept.join(FILES).exists() {
        for file in files_in(&kept.join(FILES))? {
            let sum = of(&kept.join(FILES).join(&file))?;
            out.push_str(&format!("{sum}  {FILES}/{}\n", file.to_string_lossy().replace('\\', "/")));
        }
    }
    Ok(out)
}

/// [`SUMS`] written of the copy at `kept` in `folder`, and everything in it on the disk: whether every file was waited for.
fn sum_up(folder: &Path, kept: &Path, watch: &Watch) -> Result<bool, Stops> {
    let file = kept.join(SUMS);
    let mut all = Vec::new();
    if kept.join(FILES).exists() {
        all.extend(files_in(&kept.join(FILES))?.iter().map(|path| kept.join(FILES).join(path)));
    }
    let all: Vec<&Path> = all.iter().map(PathBuf::as_path).collect();
    let written = fs::write(&file, sums(kept, watch)?)
        .and_then(|()| settled_by(folder, &all, Instant::now() + watch.waits(WAITS), watch))
        .and_then(|whole| settled(folder, &[&kept.join(DATABASE), &file]).map(|()| whole));
    written.map_err(|error| if full(&error) { Stops::NoRoom(0) } else { refused(kept, &file, &error) })
}

/// The copies [`UNSETTLED`] names, and how many files of each are done with.
fn unsettled(folder: &Path) -> Vec<(String, usize)> {
    let text = fs::read_to_string(folder.join(UNSETTLED)).unwrap_or_default();
    text.lines()
        .map(|line| line.split_once('\t').unwrap_or((line, "")))
        .filter(|(place, _)| place.strip_prefix(KEPT).is_some_and(plain))
        .map(|(place, done)| (place.to_string(), done.parse().unwrap_or(0)))
        .collect()
}

/// Held by whoever writes [`UNSETTLED`], or a file of a copy again, both by way of [`MENDING`]: a thread takes a line out
/// ([`settled_later`]) while the app may be keeping another copy, or a start is tried again in the same process.
static MENDS: Mutex<()> = Mutex::new(());

/// [`UNSETTLED`] with the copy at `place` in it, `done` files of it done with, or without it.
fn relist(folder: &Path, place: &str, done: Option<usize>) -> Result<(), Stops> {
    let _one = MENDS.lock().unwrap_or_else(PoisonError::into_inner);
    let mut places = unsettled(folder);
    places.retain(|(one, _)| one != place);
    places.extend(done.map(|done| (place.to_string(), done)));
    list_unsettled(folder, &places)
}

/// [`UNSETTLED`] naming `places`, on the disk; gone where there are none. It is written beside its place first, as anything is.
fn list_unsettled(folder: &Path, places: &[(String, usize)]) -> Result<(), Stops> {
    let list = folder.join(UNSETTLED);
    let said = |error: io::Error| refused(folder, &list, &error);
    if places.is_empty() {
        return match fs::remove_file(&list) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(said(error)),
            _ => names_settled(&list).map_err(said),
        };
    }
    let new = folder.join(MENDING);
    let lines: Vec<String> = places.iter().map(|(place, done)| format!("{place}\t{done}")).collect();
    fs::write(&new, lines.join("\n")).map_err(said)?;
    moment();
    settled(folder, &[&new]).and_then(|()| put_over(&new, &list)).map_err(said)
}

/// The rest of the copy at `place`, made a moment ago, waited for while the app is open already, so that it need not be looked at again
/// at the next start. A thread that ends with the app, or a disk that refuses, leaves the list as it is, and the next start does it.
fn settled_later(folder: &Path, place: &str) {
    let (folder, place) = (folder.to_path_buf(), place.to_string());
    let run = move || {
        if let Err(why) = rest_settled(&folder, &place) {
            eprintln!("a kept copy was not waited for to its end: {why}");
        }
    };
    // A test's folder is gone before a thread is done with it: it asks for the thread's work itself.
    if cfg!(not(test)) {
        let _ = std::thread::Builder::new().name("the kept copy".into()).spawn(run);
    }
}

/// Every file of the copy at `place` waited for, one after another beside whatever the person does by now, and its line in [`UNSETTLED`]
/// taken out. Only for the process that made the copy: after another start its files would have to be looked at first ([`mend`]).
fn rest_settled(folder: &Path, place: &str) -> Result<(), Stops> {
    let files = folder.join(place).join(FILES);
    for file in files_in(&files)? {
        let path = files.join(file);
        let open = fs::File::options().write(true).open(&path);
        open.and_then(|file| neue_profile::settled(&file)).map_err(|error| refused(folder, &path, &error))?;
    }
    relist(folder, place, None)
}

/// The copies the start before this one named before all of their files were waited for: a power cut since may have left one of those
/// empty, and then nothing of the copy would go back. A file that is not what [`SUMS`] says is copied again, as long as the
/// person's own is still what it was then, and every one is waited for. One changed since cannot be made again, and stays as it is.
///
/// It takes no longer than [`WAITS`] by itself, and leaves the rest to the next start; but where a way back is `asked` for it goes on to
/// the end, as that will. Nothing the disk refuses here stops the app from opening: the copy is no worse than it was, and the next
/// start tries again.
///
/// # Errors
///
/// [`Stops::Asked`] alone.
pub(crate) fn mend(root: &DataRoot, folder: &Path, asked: bool, watch: &Watch) -> Result<(), Stops> {
    let _one = MENDS.lock().unwrap_or_else(PoisonError::into_inner);
    let places = unsettled(folder);
    if places.is_empty() {
        return Ok(());
    }
    watch.looks_again(true);
    // Looked at for two thirds of it, and waited for in the rest.
    let begun = Instant::now();
    let until = (!asked).then(|| (begun + watch.looks(WAITS * 2 / 3), begun + watch.waits(WAITS)));
    let mut left = Vec::new();
    for (place, done) in places {
        match mended(root, folder, &place, done, until, watch) {
            Ok(None) => {}
            Ok(Some(done)) => left.push((place, done)),
            Err(Stops::Asked) => return Err(Stops::Asked),
            Err(why) => {
                eprintln!("a kept copy was not looked at to its end: {why}");
                left.push((place, done));
            }
        }
    }
    if let Err(why) = list_unsettled(folder, &left) {
        eprintln!("the kept copies: {why}");
    }
    watch.looks_again(false);
    Ok(())
}

/// [`mend`] of the copy at `place`, of which `done` files are done with: how many are now, and none once all are. `until` when it
/// looks at files, and until when it waits for them.
fn mended(
    root: &DataRoot,
    folder: &Path,
    place: &str,
    done: usize,
    until: Option<(Instant, Instant)>,
    watch: &Watch,
) -> Result<Option<usize>, Stops> {
    let kept = &folder.join(place);
    let sums = match fs::read_to_string(kept.join(SUMS)) {
        Ok(sums) => sums,
        // One that never came to its name, or that somebody deleted since.
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(refused(folder, &kept.join(SUMS), &error)),
    };
    let is = |path: &Path, sum: &str| fs::read(path).is_ok_and(|bytes| sha256::hex(&bytes) == sum);
    let files: Vec<(&str, &str)> = sums
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter_map(|(sum, name)| Some((sum, name.strip_prefix(FILES)?.strip_prefix('/')?)))
        .collect();
    let rest = files.get(done..).unwrap_or_default();
    watch.counted(rest.len());
    let (mut there, mut looked) = (Vec::new(), done);
    for (sum, name) in rest {
        // One at least, or a disk that is slow enough would never come to the end.
        if looked > done && until.is_some_and(|(looks, _)| Instant::now() >= looks) {
            break;
        }
        watch.goes_on()?;
        looked += 1;
        watch.copied();
        // By the data folder's own wall: no way out of it, no drive, no name Windows gives to a device, no link that leads elsewhere.
        let paths = (root.file_path(name), root.file_path(&format!("{place}/{FILES}/{name}")));
        let (Ok(from), Ok(to)) = paths else { continue };
        if !is(&to, sum) && is(&from, sum) {
            let new = folder.join(MENDING);
            let said = |error: io::Error| refused(folder, &to, &error);
            copy(&from, &new).map_err(said)?;
            if !is(&new, sum) {
                return Err(said(io::Error::other("its copy did not read back as it was written")));
            }
            settled(folder, &[&new]).map_err(said)?;
            to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| put_over(&new, &to)).map_err(said)?;
        }
        if to.is_file() {
            there.push(to);
        }
    }
    let all: Vec<&Path> = there.iter().map(PathBuf::as_path).collect();
    let whole = match until {
        Some((_, waits)) => settled_by(folder, &all, waits, watch),
        None => settled(folder, &all).map(|()| true),
    };
    watch.goes_on()?;
    let whole = whole.map_err(|error| refused(folder, kept, &error))?;
    Ok(match (whole, looked < files.len()) {
        (true, false) => None,
        (true, true) => Some(looked),
        (false, _) => Some(done),
    })
}

/// Whether `name` is a version's: letters, digits, points and dashes, and no way out of the folder.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.contains("..") && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
}

/// Whether two folders hold the same files with the same in them.
fn same_files(one: &Path, other: &Path) -> Result<bool, Stops> {
    let list = |folder: &Path| if folder.exists() { files_in(folder) } else { Ok(Vec::new()) };
    let files = list(one)?;
    if files != list(other)? {
        return Ok(false);
    }
    for file in files {
        if !same(&one.join(&file), &other.join(&file)).map_err(|error| refused(one, &file, &error))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The database of `folder`, what lies beside it and its files copied into the new folder `into`, and each read back: how many
/// files, and how many links were left.
pub(crate) fn make(home: Home<'_>, into: &Path, watch: &Watch) -> Result<(usize, usize), Stops> {
    let (folder, from) = (home.folder, home.library);
    let (files, links) = listed(folder)?;
    let sources: Vec<(PathBuf, PathBuf)> = std::iter::once("")
        .chain(BESIDE)
        .map(|suffix| (beside(from, suffix), beside(&into.join(DATABASE), suffix)))
        .filter(|(source, _)| source.exists())
        .chain(files.iter().map(|file| (folder.join(file), into.join(FILES).join(file))))
        .collect();
    all(folder, &sources, watch)?;
    Ok((files.len(), links))
}

/// How many files are copied at once. A disk that answers many together is asked for them so, and one that answers one after another
/// takes no longer than it did. Windows makes its files one after another whoever asks, and is slower the more ask: one at a time took
/// 59 seconds for 20,000 files where eight took 89, and 13 to 15 for 6,000 on another disk where eight took 25.
const COPIED_AT_ONCE: usize = if cfg!(windows) { 1 } else { 8 };

/// A file from which on it is copied with no other beside it: a disk that turns would go back and forth between two long ones.
const LONG: u64 = 1 << 20;

/// About where on the disk a file lies, as near as the system tells it: a disk that turns reads its files in that order in a part of the
/// time that the order of their names takes. Windows says nothing of it, and keeps the order they came in.
#[cfg(unix)]
fn lies(meta: &fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::ino(meta)
}

#[cfg(not(unix))]
fn lies(_: &fs::Metadata) -> u64 {
    0
}

/// Each of `sources`, of the data folder `within`, copied to its place and read back: the short ones [`COPIED_AT_ONCE`], then the long
/// ones one after another. At the first that cannot be, or once `watch` is told to stop, no other is begun, and all that were are done
/// with before this returns.
fn all(within: &Path, sources: &[(PathBuf, PathBuf)], watch: &Watch) -> Result<(), Stops> {
    let about = |source: &Path| fs::metadata(source).map_or((0, 0), |meta| (lies(&meta), meta.len()));
    let mut sized: Vec<_> = sources.iter().map(|(source, to)| (about(source), source, to)).collect();
    sized.sort_by_key(|((lies, _), ..)| *lies);
    let needs = sized.iter().map(|((_, long), ..)| long).sum();
    watch.counted(sources.len());
    let one = |source: &Path, to: &Path| {
        watch.goes_on()?;
        let said = |error: io::Error| if full(&error) { Stops::NoRoom(needs) } else { refused(within, source, &error) };
        copy(source, to).map_err(said)?;
        if !once_let_go(|| same(source, to)).map_err(said)? {
            return Err(refused(within, source, &io::Error::other("its copy did not read back as it was written")));
        }
        watch.copied();
        Ok(())
    };
    let (long, short): (Vec<_>, Vec<_>) = sized.into_iter().partition(|((_, long), ..)| *long >= LONG);
    let (next, stopped) = (AtomicUsize::new(0), Mutex::new(None));
    let some = || {
        while let Some((_, source, to)) = short.get(next.fetch_add(1, Ordering::Relaxed)) {
            if let Err(why) = one(source, to) {
                next.store(short.len(), Ordering::Relaxed);
                stopped.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert(why);
            }
        }
    };
    let fell = std::thread::scope(|scope| {
        let all: Vec<_> = (0..COPIED_AT_ONCE.min(short.len())).map(|_| scope.spawn(some)).collect();
        all.into_iter().filter_map(|one| one.join().err()).count()
    });
    if let Some(why) = stopped.into_inner().unwrap_or_else(PoisonError::into_inner) {
        return Err(why);
    }
    if fell > 0 {
        return Err(refused(within, within, &io::Error::other("a file was not copied")));
    }
    long.into_iter().try_for_each(|(_, source, to)| one(source, to))
}

/// What [`put_back`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Back {
    /// Which copy it was.
    pub place: String,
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
    put_back_held(Home { folder, library: &folder.join(DATABASE) }, place, &Watch::default(), || Ok(()))
}

/// [`held`] for a folder whose database may be gone: that is when somebody wants it back.
fn held_or_empty(folder: &Path, wait: Duration) -> Result<Hold, Stops> {
    if neue_profile::is_kotlins_folder(folder).map_err(|why| Stops::Io(why.to_string()))? {
        return Err(Stops::NotYet);
    }
    let said = |error: io::Error| Stops::Io(system_words(&error.to_string()).to_string());
    lock::take(&folder.join(lock::KOTLINS), wait).map_err(said)?.ok_or(Stops::Open)
}

/// [`put_back`] for whoever holds the folder already. Every stop but [`Stops::Midway`] leaves everything as it was. `begins` is told just
/// before the first thing is changed, and may refuse it.
pub(crate) fn put_back_held(
    home: Home<'_>,
    place: &str,
    watch: &Watch,
    begins: impl Fn() -> Result<(), Stops>,
) -> Result<Back, Stops> {
    watch.puts_back();
    let folder = home.folder;
    let kept = folder.join(place);
    let there = |path: &Path| path.try_exists().map_err(|error| refused(folder, path, &error));
    if !place.strip_prefix(KEPT).is_some_and(plain) || !there(&kept.join(DATABASE))? {
        return Err(Stops::Nothing);
    }
    if fs::read_to_string(kept.join(SUMS)).ok() != Some(sums(&kept, watch)?) {
        return Err(Stops::Damaged("the kept copy is not as it was made".to_string()));
    }
    let files = if there(&kept.join(FILES))? { files_in(&kept.join(FILES))? } else { Vec::new() };
    let mut puts = Vec::new();
    let agreed = AGREED.map(|name| (kept.join(FILES).join(name), folder.join(name)));
    let mut again = false;
    for (from, to) in &agreed {
        let (was, is) = (there(from)?, there(to)?);
        again |= was != is || (is && !same(from, to).map_err(|error| refused(folder, to, &error))?);
    }
    for file in files.iter().filter(|file| !AGREED.iter().any(|name| **file == Path::new(name))) {
        let (from, to) = (kept.join(FILES).join(file), folder.join(file));
        if !there(&to)? || !same(&from, &to).map_err(|error| refused(folder, &to, &error))? {
            puts.push((from, to));
        }
    }
    // The database after them: until then the decks are the ones that were here.
    let database = home.library.to_path_buf();
    let lies_beside = ["-journal", "-wal", "-shm"].map(|suffix| beside(&database, suffix));
    let as_kept = there(&database)?
        && !lies_beside.iter().any(|path| path.exists())
        && same(&kept.join(DATABASE), &database).map_err(|error| refused(folder, &database, &error))?;
    let mut stood: Vec<PathBuf> = puts.iter().map(|(_, to)| to.clone()).collect();
    if !as_kept {
        puts.push((kept.join(DATABASE), database.clone()));
        stood.extend([database.clone(), lies_beside[0].clone(), lies_beside[1].clone()]);
    }
    // And what was agreed after the database: taken out before anything is put back.
    let mut out = Vec::new();
    if again {
        out.extend(agreed.iter().map(|(_, to)| to.clone()).filter(|to| to.exists()));
        puts.extend(agreed.into_iter().filter(|(from, _)| from.exists()));
        stood.extend(out.iter().cloned());
    }
    stood.retain(|path| path.exists());

    let size = |path: &Path| fs::metadata(path).map_or(0, |meta| meta.len());
    // What will be written, all of it beside what is there now.
    let takes: u64 = puts.iter().map(|(from, _)| size(from)).chain(stood.iter().map(|path| size(path))).sum();
    let takes = takes + size(&kept.join(DATABASE));
    let room = |why| if let Stops::NoRoom(needs) = why { Stops::NoRoom(needs.max(takes)) } else { why };
    read(&kept.join(DATABASE)).map_err(room)?;

    // Everything that will be written over is safe, and all that takes its place is on the disk, before the first does: a full
    // disk or a power cut is met with nothing changed.
    let aside = if stood.is_empty() { None } else { Some(set_aside(home, &stood, watch).map_err(room)?) };
    let new: Vec<_> = puts.iter().map(|(from, to)| (from.clone(), beside(to, ".putting"))).collect();
    let ready = all(folder, &new, watch)
        .and_then(|()| new.iter().zip(&puts).try_for_each(|((_, new), (_, to))| paused(folder, to, new)))
        // The library's folder with them: a journal that was removed, and whose removal is lost, would be played into the library put there.
        .and_then(|()| {
            let waited = settled(folder, &paths(&new)).and_then(|()| names_settled(&database));
            waited.map_err(|error| refused(folder, folder, &error))
        })
        .and_then(|()| begins());
    let clear = || {
        for (_, new) in &new {
            let _ = fs::remove_file(new);
        }
    };
    if let Err(why) = ready {
        clear();
        // What was set aside is only a copy of what still stands in its place, and takes room where there is too little.
        if let (Stops::Asked | Stops::NoRoom(_), Some(aside)) = (&why, &aside) {
            let _ = fs::remove_dir_all(folder.join(aside));
        }
        return Err(room(why));
    }
    for path in out.iter().rev() {
        if let Err(error) = removed_once_let_go(path).and_then(|()| names_settled(path)) {
            let why = refused(folder, path, &error);
            let undone = undo(home, aside.as_deref(), &[], &stood);
            clear();
            return Err(if undone.is_ok() { why } else { Stops::Midway(why.to_string()) });
        }
        moment();
    }
    for (done, (_, to)) in puts.iter().enumerate() {
        let put = || {
            if *to == database {
                // A log left beside another database is read into it, so it goes first. It is among what was set aside.
                for path in lies_beside.iter().filter(|path| path.exists()) {
                    removed_once_let_go(path)?;
                    names_settled(path)?;
                    moment();
                }
            }
            put_over(&beside(to, ".putting"), to)
        };
        if let Err(error) = put() {
            let why = refused(folder, to, &error);
            let undone = undo(home, aside.as_deref(), &puts[..=done], &stood);
            clear();
            return Err(match (undone, why) {
                (Err(_), Stops::Io(why)) => Stops::Midway(why),
                (_, why) => why,
            });
        }
    }
    settled(folder, &paths(&puts)).map_err(|error| Stops::Midway(error.to_string()))?;
    // Everything is in its place: what cannot be counted now is no reason to say that nothing is.
    let since = files_in(folder).map_or(0, |all| all.iter().filter(|file| files.binary_search(file).is_err()).count());
    Ok(Back { place: place.to_string(), put: puts.len(), aside, since })
}

/// Where each of `pairs` goes.
fn paths(pairs: &[(PathBuf, PathBuf)]) -> Vec<&Path> {
    pairs.iter().map(|(_, to)| to.as_path()).collect()
}

/// Where `to` is a Heavy Swarm campaign's log, `new`, which is to take its place, given a line that pauses it (`SwarmFiles.
/// paused`): one that ran when the copy was kept and has ended since would go on by itself, and spend.
fn paused(folder: &Path, to: &Path, new: &Path) -> Result<(), Stops> {
    let name = to.strip_prefix(folder).unwrap_or(to).to_string_lossy().replace('\\', "/");
    if name.strip_prefix("ai/").and_then(swarm_paths::campaign_of_log).is_none() {
        return Ok(());
    }
    let said = |error: io::Error| refused(folder, to, &error);
    let bytes = fs::read(new).map_err(said)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis());
    let why = "put back from before this Neue: press Go on to run it again";
    let text = campaign_log::paused(&String::from_utf8_lossy(&bytes), i64::try_from(now).unwrap_or(0), why)
        .map_err(|why| Stops::Io(why.what))?;
    fs::write(new, text).map_err(said)?;
    moment();
    Ok(())
}

/// The files `stood` of `folder` copied under [`REPLACED`], on the disk: where.
fn set_aside(home: Home<'_>, stood: &[PathBuf], watch: &Watch) -> Result<String, Stops> {
    let folder = home.folder;
    let mut name = REPLACED.to_string();
    let mut next = 2;
    while folder.join(&name).exists() {
        name = format!("{REPLACED}-{next}");
        next += 1;
    }
    let part = folder.join(format!("{REPLACED}.making"));
    let said = |error: io::Error| refused(folder, &part, &error);
    if part.exists() {
        fs::remove_dir_all(&part).map_err(said)?;
        moment();
    }
    let inside = |path: &PathBuf| part.join(home.name(path));
    let copies: Vec<_> = stood.iter().map(|path| (path.clone(), inside(path))).collect();
    let moved =
        all(folder, &copies, watch).and_then(|()| settled(folder, &paths(&copies)).map_err(said)).and_then(|()| {
            once_let_go(|| fs::rename(&part, folder.join(&name))).and_then(|()| names_settled(&part)).map_err(said)
        });
    moment();
    moved.map(|()| name).inspect_err(|_| {
        let _ = fs::remove_dir_all(&part);
    })
}

/// What `puts` put in its place taken out again, and what `stood` there brought back from `aside`; what was agreed always, since it
/// was taken out first.
fn undo(home: Home<'_>, aside: Option<&str>, puts: &[(PathBuf, PathBuf)], stood: &[PathBuf]) -> io::Result<()> {
    let folder = home.folder;
    let is_database = |path: &Path| path.to_string_lossy().contains(DATABASE);
    for (_, to) in puts.iter().filter(|(_, to)| !stood.contains(to)) {
        if to.is_file() {
            removed_once_let_go(to)?;
        }
    }
    let agreed = |path: &Path| AGREED.iter().any(|name| *path == folder.join(name));
    let touched = |path: &&PathBuf| {
        agreed(path) || puts.iter().any(|(_, to)| to == *path || is_database(to) && is_database(path))
    };
    let Some(aside) = aside else { return Ok(()) };
    for path in stood.iter().filter(touched) {
        let from = folder.join(aside).join(home.name(path));
        if path.is_file() && once_let_go(|| same(&from, path))? {
            continue;
        }
        let new = beside(path, ".putting");
        copy(&from, &new)?;
        settled(folder, &[&new])?;
        put_over(&new, path)?;
    }
    Ok(())
}

/// Why a library did not read. Only what is wrong with the file itself is damage, which a person is told to move out of the way: a disk
/// that is full as a cut-off write is settled, or one that does not answer, says nothing of the file.
fn unread(error: &rusqlite::Error) -> Stops {
    let is = |code: i32| error.sqlite_error().is_some_and(|error| error.extended_code == code);
    // Where a page ends too early, the file does.
    let short = is(rusqlite::ffi::SQLITE_IOERR_SHORT_READ);
    match error.sqlite_error_code() {
        _ if crate::no_room(error) => Stops::NoRoom(0),
        Some(
            ErrorCode::SystemIoFailure
            | ErrorCode::CannotOpen
            | ErrorCode::PermissionDenied
            | ErrorCode::ReadOnly
            | ErrorCode::OutOfMemory
            | ErrorCode::DatabaseBusy
            | ErrorCode::DatabaseLocked,
        ) if !short => Stops::Io(error.to_string()),
        _ => Stops::Damaged(error.to_string()),
    }
}

/// How much room the copy of `home` takes, its library twice: settling a write that was cut off writes it again.
fn takes(home: Home<'_>) -> u64 {
    let size = |path: &Path| fs::metadata(path).map_or(0, |meta| meta.len());
    let library: u64 = std::iter::once("").chain(BESIDE).map(|suffix| size(&beside(home.library, suffix))).sum();
    let files: u64 = files_in(home.folder).unwrap_or_default().iter().map(|file| size(&home.folder.join(file))).sum();
    let again: u64 =
        cut_off(home.folder).unwrap_or_default().iter().map(|(half, _)| size(&home.folder.join(half))).sum();
    2 * library + files + again
}

/// The copy at `path`: a write that was cut off settled, every page looked at, and everything in it read.
fn read(path: &Path) -> Result<(i64, Snapshot), Stops> {
    let damaged = |error: rusqlite::Error| unread(&error);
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

#[cfg(test)]
#[path = "ends.rs"]
mod ends;
