//! The opening of a data folder on a share (B1601, `docs/rust/handoff/r68a/opening-on-a-share.md`), once its lock is this computer's: a backup on
//! this computer's own disk, who else has the folder open, and this computer's own word of it. Until the last of these nothing is written
//! on the share but the lock's own file.

use std::fs;
use std::path::Path;
use std::time::Duration;

use neue_core::files::open_there::{self, Here, OpenThere, RENEWED_EVERY_MS, WATCHED};
use neue_core::sync::sha256;
use neue_profile::{DataRoot, line};
use rusqlite::Connection;

use crate::adopt::Stops;
use crate::backup::{self, Made};
use crate::schema;
use crate::watch::Watch;

/// Where the backups lie on this computer.
pub const COPIES: &str = "copies";
/// Which backup is the newest, its print, and the print of what it was made from.
const LAST: &str = "copies/last.txt";
/// The backups that never go, a line each: the last from before two computers had the folder open at once.
const NEVER: &str = "copies/never.txt";
/// The made-up word for this computer.
const COMPUTER: &str = "computer.txt";
/// What SQLite may leave beside a library.
const BESIDE: [&str; 2] = ["-journal", "-wal"];
/// Where a library that does not read is kept as it is.
pub const DAMAGED: &str = "damaged";
/// Where a library is settled before it is read.
const SETTLING: &str = "settling";

/// What was kept here of the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The backup's name among [`COPIES`].
    pub file: String,
    /// Whether it was made now, and not found as it should be.
    pub anew: bool,
}

fn refused(why: impl std::fmt::Display) -> Stops {
    Stops::Io(why.to_string())
}

/// A backup of `root` on this computer, in `here`, called by the `stamp` of the moment. Nothing of `root` is changed: its library is copied with
/// what lies beside it, and a write that was cut off is settled on the copy. The one that is there is taken where it is found whole and was
/// made from the very same. None where there is nothing to keep yet.
///
/// # Errors
///
/// It could not be made: the folder is not to be opened then. [`Stops::Asked`] where `watch` was told to stop.
pub fn keep(
    root: &DataRoot,
    here: &DataRoot,
    made: &Made<'_>,
    stamp: &str,
    watch: &Watch,
) -> Result<Option<Kept>, Stops> {
    let root = root.only_read();
    let result = kept(&root, here, made, stamp, watch);
    // What was settled is a copy of a copy.
    let left = here.files(SETTLING).unwrap_or_default();
    for file in left {
        let _ = here.remove_file(&file);
    }
    result
}

fn kept(root: &DataRoot, here: &DataRoot, made: &Made<'_>, stamp: &str, watch: &Watch) -> Result<Option<Kept>, Stops> {
    for folder in [COPIES, SETTLING] {
        here.create_dir(folder).map_err(refused)?;
    }
    for left in here.files(SETTLING).map_err(refused)? {
        here.remove_file(&left).map_err(refused)?;
    }
    let (library, mut state) = copied(root, here, watch)?;
    let files = backup::carried(root).map_err(refused)?;
    if library.is_none() && files.is_empty() {
        return Ok(None);
    }
    for (name, about) in &files {
        // One whose time cannot be told is another each time.
        let at = about.modified().map_or_else(|_| stamp.to_string(), |at| format!("{at:?}"));
        state.push_str(&format!("{name} {} {at}\n", about.len()));
    }
    let state = sha256::hex(state.as_bytes());
    watch.goes_on()?;
    if let Some(file) = same(here, &state) {
        return Ok(Some(Kept { file, anew: false }));
    }
    let none = || brought_up(Connection::open_in_memory().map_err(refused)?);
    let connection = match library.as_deref().map_or_else(none, reads) {
        // One that does not read is kept as it is, and all that is not it as ever: what the app does next sets it aside and begins anew.
        Err(Stops::Damaged(_)) => {
            as_it_is(root, here)?;
            none()?
        }
        connection => connection?,
    };
    watch.goes_on()?;
    let bytes = backup::write(&connection, root, made).map_err(refused)?;
    watch.goes_on()?;
    let file = free(here, stamp).map_err(refused)?;
    let at = format!("{COPIES}/{file}");
    here.write(&at, &bytes).map_err(refused)?;
    // Found again as it was written, by what reads it when it is needed.
    let there = here.read(&at).map_err(refused)?;
    backup::read(&there).map_err(|why| Stops::Io(format!("the backup does not read: {why:?}")))?;
    here.write(LAST, format!("{file}\n{}\n{state}", sha256::hex(&there)).as_bytes()).map_err(refused)?;
    let names = copies(here).map_err(refused)?;
    // The one just made stays, whatever its name says: this computer's clock may have been set back.
    let never = [nevers(here), vec![file.clone()]].concat();
    for gone in open_there::let_go(&names, &never) {
        let _ = here.remove_file(&format!("{COPIES}/{gone}"));
    }
    Ok(Some(Kept { file, anew: true }))
}

/// The library at `path`, settled and as this app has it.
fn reads(path: &Path) -> Result<Connection, Stops> {
    brought_up(Connection::open(path).map_err(|why| Stops::Damaged(why.to_string()))?)
}

fn brought_up(mut connection: Connection) -> Result<Connection, Stops> {
    let damaged = |why: rusqlite::Error| Stops::Damaged(why.to_string());
    let version = schema::version(&connection).map_err(damaged)?;
    if version > schema::VERSION {
        return Err(Stops::Newer(version));
    }
    schema::bring_up(&mut connection).map_err(|why| Stops::Damaged(why.to_string()))?;
    Ok(connection)
}

/// The library of `root` and what lies beside it, byte for byte, in a folder of their own here, called by the library's print: the same one is kept
/// once.
fn as_it_is(root: &DataRoot, here: &DataRoot) -> Result<(), Stops> {
    let library = crate::file(root);
    let bytes = |name: &str| fs::read(root.file_path(name).map_err(refused)?).map_err(refused);
    let whole = bytes(library)?;
    let folder = format!("{DAMAGED}/{}", &sha256::hex(&whole)[..16]);
    here.create_dir(&folder).map_err(refused)?;
    here.write(&format!("{folder}/{library}"), &whole).map_err(refused)?;
    for name in BESIDE.map(|suffix| format!("{library}{suffix}")) {
        if !root.is_none(&name) {
            here.write(&format!("{folder}/{name}"), &bytes(&name)?).map_err(refused)?;
        }
    }
    Ok(())
}

/// The library and what lies beside it copied here: where the copy is, and the prints of all of it.
fn copied(root: &DataRoot, here: &DataRoot, watch: &Watch) -> Result<(Option<std::path::PathBuf>, String), Stops> {
    let (mut library, mut state) = (None, String::new());
    for suffix in [""].into_iter().chain(BESIDE) {
        watch.goes_on()?;
        let name = format!("{}{suffix}", crate::file(root));
        if root.is_none(&name) {
            continue;
        }
        let from = root.file_path(&name).map_err(refused)?;
        let to = here.file_path(&format!("{SETTLING}/{name}")).map_err(refused)?;
        fs::copy(&from, &to).map_err(refused)?;
        state.push_str(&format!("{name} {}\n", sha256::hex(&fs::read(&to).map_err(refused)?)));
        if suffix.is_empty() {
            library = Some(to);
        }
    }
    Ok((library, state))
}

/// The newest backup, where it was made from what stands so and is found whole now.
fn same(here: &DataRoot, state: &str) -> Option<String> {
    let last = String::from_utf8(here.read(LAST).ok()?).ok()?;
    let mut last = last.lines();
    let (file, print, of) = (last.next()?, last.next()?, last.next()?);
    if of != state {
        return None;
    }
    let there = here.read(&format!("{COPIES}/{file}")).ok()?;
    (sha256::hex(&there) == print && backup::read(&there).is_ok()).then(|| file.to_string())
}

/// A name by `stamp` that no backup here has yet.
fn free(here: &DataRoot, stamp: &str) -> Result<String, neue_profile::Refusal> {
    let all = copies(here)?;
    let named = (1..).map(|n| {
        let more = if n == 1 { String::new() } else { format!("-{n}") };
        format!("{stamp}{more}.{}", neue_core::backup::EXTENSION)
    });
    Ok(named.into_iter().find(|name| !all.contains(name)).unwrap_or_default())
}

/// The backups of the folder that are on this computer, the newest first.
///
/// # Errors
///
/// They cannot be listed.
pub fn copies(here: &DataRoot) -> Result<Vec<String>, neue_profile::Refusal> {
    let ending = format!(".{}", neue_core::backup::EXTENSION);
    let mut all: Vec<String> = here
        .files(COPIES)?
        .into_iter()
        .filter_map(|name| name.strip_prefix("copies/").filter(|name| name.ends_with(&ending)).map(str::to_string))
        .collect();
    all.sort_unstable_by(|a, b| b.cmp(a));
    Ok(all)
}

fn nevers(here: &DataRoot) -> Vec<String> {
    let text = here.read(NEVER).ok().and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default();
    text.lines().map(str::to_string).collect()
}

/// The newest backup here that is from before `stamp` never goes.
fn never_let_go(here: &DataRoot, stamp: &str) {
    let Some(before) = copies(here).unwrap_or_default().into_iter().find(|name| name.as_str() < stamp) else { return };
    let mut all = nevers(here);
    if !all.contains(&before) {
        all.push(before);
        let _ = here.write(NEVER, all.join("\n").as_bytes());
    }
}

/// The made-up word for this computer, made by `word` where it has none.
///
/// # Errors
///
/// None could be made, or kept.
pub fn computer(here: &DataRoot, word: impl FnOnce() -> Result<String, String>) -> Result<String, String> {
    let kept = here.read(COMPUTER).ok().and_then(|bytes| String::from_utf8(bytes).ok());
    if let Some(id) = kept.filter(|id| open_there::is_id(id)) {
        return Ok(id);
    }
    let id = word()?;
    here.write(COMPUTER, id.as_bytes()).map_err(|why| why.to_string())?;
    Ok(id)
}

/// What the folder says of each computer, this one's too, the one that renewed its last first. A file that does not read is no computer's.
#[must_use]
pub fn who(root: &DataRoot) -> Vec<OpenThere> {
    let files = root.only_read().files(line::OPEN).unwrap_or_default();
    let read = |file: &String| OpenThere::read(&String::from_utf8(root.read(file).ok()?).ok()?);
    let mut all: Vec<OpenThere> = files.iter().filter_map(read).collect();
    all.sort_by_key(|one| std::cmp::Reverse(one.renewed));
    all
}

/// What another computer's file did while it was watched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Watched {
    /// It was renewed: Neue is open there.
    Moves,
    /// Nothing: that Neue ended, or sleeps.
    Still,
    /// It was closed there meanwhile, or is gone.
    Closed,
}

/// What the file of `theirs` does for as long as three renewals of an open Neue take, looked at after each `every`. Anything but nothing is told
/// at once.
///
/// # Errors
///
/// [`Stops::Asked`], where `watch` was told to stop.
pub fn stands_still(root: &DataRoot, theirs: &OpenThere, every: Duration, watch: &Watch) -> Result<Watched, Stops> {
    let file = format!("{}/{}", line::OPEN, theirs.file());
    let before = root.read(&file).ok();
    for _ in 0..WATCHED {
        let until = std::time::Instant::now() + every;
        while std::time::Instant::now() < until {
            watch.goes_on()?;
            std::thread::sleep(LOOKS.min(every));
        }
        let now = root.read(&file).ok();
        if now == before {
            continue;
        }
        if now.is_none() && root.is_none(&file) {
            return Ok(Watched::Closed);
        }
        // One that cannot be read for a moment is being renewed.
        let now = now.and_then(|now| OpenThere::read(&String::from_utf8(now).ok()?));
        return Ok(if now.is_some_and(|now| now.closed) { Watched::Closed } else { Watched::Moves });
    }
    Ok(Watched::Still)
}

/// Between two looks at whether the person closed the window that waits.
const LOOKS: Duration = Duration::from_millis(100);

/// Between two renewals.
#[must_use]
pub fn every() -> Duration {
    Duration::from_millis(u64::try_from(RENEWED_EVERY_MS).unwrap_or(20_000))
}

/// `mine` written in the folder: Neue is open here. The files of computers that closed long ago go, and those of `asleep`, which the person
/// says are closed or asleep, are closed: nobody is asked of the same opening twice.
///
/// # Errors
///
/// The line is cut, or the folder takes no file.
pub fn opens(root: &DataRoot, mine: &OpenThere, asleep: &[OpenThere]) -> Result<(), neue_profile::Refusal> {
    root.is_own_there(&mine.file());
    root.create_dir(line::OPEN)?;
    renews(root, mine)?;
    for gone in who(root).iter().filter(|one| one.id != mine.id && one.is_forgotten(mine.renewed)) {
        let _ = root.remove_file(&format!("{}/{}", line::OPEN, gone.file()));
    }
    for one in asleep {
        renews(root, &OpenThere { closed: true, ..one.clone() })?;
    }
    root.others_stand_so()
}

/// `mine` written as it is now.
///
/// # Errors
///
/// As [`opens`]'s.
pub fn renews(root: &DataRoot, mine: &OpenThere) -> Result<(), neue_profile::Refusal> {
    root.write(&format!("{}/{}", line::OPEN, mine.file()), mine.text().as_bytes())
}

/// What is said of each other computer that had the folder open at the same time as this one had it last, for longer than two clocks differ; the
/// backup from before that is never let go of.
#[must_use]
pub fn were_both_open(here: &DataRoot, last: &OpenThere, others: &[OpenThere], now: Here) -> Option<String> {
    let crossed = |theirs: &&OpenThere| open_there::both_open(last, theirs).is_some();
    let theirs = others.iter().filter(|one| one.id != last.id).find(crossed)?;
    let span = open_there::both_open(last, theirs)?;
    never_let_go(here, &open_there::stamp(span.0, now.ahead));
    Some(open_there::were_both_open(theirs, span, now))
}
