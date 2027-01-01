//! `neue/ai/PrivateFolders.kt`: the two folders of the data folder that are this device's alone, the keys' and the one the
//! command-line apps run in. Neither is synced, backed up, or under Ai's own folder.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::ai::better::{skill_versions, weak};
use neue_core::ai::crew::crew_awake;
use neue_core::ai::crew::routes::SEEN_PATH;
use neue_core::ai::crew::schedules::CONFIRMED_PATH;
use neue_core::ai::goal::asked;
use neue_core::ai::questions::doing::PATH as DOING_PATH;
use neue_core::ai::report::night::own;
use neue_core::ai::unsent::UNSENT_PATH;

use crate::crews::schedules::DESK_FILE;

use crate::remote::desk::LAST_MINUTES;

/// `SecretFiles.FOLDER`: where the keys are kept.
pub const SECRETS: &str = "secrets";
/// `SecretFiles.OLD_FOLDER`: where they were until 1.0.98.
pub const OLD_SECRETS: &str = "ai";
/// `SecretFiles.TEMP`: the half-written file a store leaves beside its keys while it saves.
pub const TEMP: &str = ".credentials.tmp";
/// `CliRun.FOLDER`: where the command-line apps run.
pub const CLI_RUN: &str = "cli-run";
/// `CliRun.OLD_FOLDER`: where they ran until 1.0.98, inside Ai's folder.
pub const OLD_CLI_RUN: &str = "ai/run";
/// What the app keeps there since, by its path in Ai's folder: which desk this is, what the person said yes to on it, and what
/// they last chose and saw, whether it is kept awake, what is half written to Ai, what their answers to its questions did here, how far
/// its nights were told, which goals were set here, which versions of the skills it wrote itself,
/// and whether *What is weak* is on. Kotlin deletes these with the rest, and a schedule never runs again.
pub const KEPT_IN_RUN: [&str; 13] = [
    DESK_FILE,
    CONFIRMED_PATH,
    LAST_MINUTES,
    SEEN_PATH,
    UNSENT_PATH,
    DOING_PATH,
    crew_awake::PATH,
    own::PATH,
    own::SEEN,
    asked::PATH,
    skill_versions::HERE,
    skill_versions::UNREAD,
    weak::PATH,
];

/// `OwnerOnly.apply(f)`: `path` is its owner's alone to read and write, as far as the file system can say so. Never an
/// error: whether it is now.
#[must_use]
pub fn owner_only(path: &Path) -> bool {
    mode::apply(path)
}

/// `OwnerOnly.writeText(f, text)`: a new file at `path` with `bytes` in it, its owner's alone before the first one goes in,
/// and on the disk when this returns.
///
/// # Errors
///
/// Where it cannot be made or written.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    match fs::remove_file(path) {
        Err(why) if why.kind() != io::ErrorKind::NotFound => return Err(why),
        _ => {}
    }
    // Never one that is there: a link somebody left in its place is refused, not followed.
    let mut file = mode::new_file(path)?;
    file.write_all(bytes)?;
    neue_profile::settled(&file)
}

#[cfg(unix)]
mod mode {
    use super::{File, OpenOptions, Path, fs, io};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    pub fn apply(path: &Path) -> bool {
        let bits = if path.is_dir() { 0o700 } else { 0o600 };
        fs::set_permissions(path, fs::Permissions::from_mode(bits)).is_ok()
    }

    pub fn new_file(path: &Path) -> io::Result<File> {
        OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)
    }
}

/// Windows keeps an access list for each file. Setting one takes calls Rust's library does not have, so the system's own
/// tool is asked, by its whole path. It names whoever owns the file (`S-1-3-4`) and nobody else, and a folder's list is
/// handed down to what is made in it, so the keys' folder alone is enough.
#[cfg(windows)]
mod mode {
    use super::{File, OpenOptions, Path, io};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    /// `CREATE_NO_WINDOW`.
    const NO_WINDOW: u32 = 0x0800_0000;

    pub fn apply(path: &Path) -> bool {
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        let tool = Path::new(&system).join(r"System32\icacls.exe");
        let grant = if path.is_dir() { "*S-1-3-4:(OI)(CI)F" } else { "*S-1-3-4:F" };
        let mut ask = Command::new(tool);
        ask.arg(path).args(["/inheritance:r", "/grant:r", grant, "/q"]);
        ask.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW);
        ask.status().is_ok_and(|s| s.success())
    }

    pub fn new_file(path: &Path) -> io::Result<File> {
        OpenOptions::new().write(true).create_new(true).open(path)
    }
}

/// `SecretFiles.file(data, name)`: the keys' file under `data`, moved there from its place before 1.0.99 the first time it
/// is asked for.
pub fn secrets_file(data: &Path, name: &str) -> PathBuf {
    let folder = data.join(SECRETS);
    let made = fs::create_dir_all(&folder).is_ok();
    if made {
        let _ = owner_only(&folder);
    }
    let (now, old) = (folder.join(name), data.join(OLD_SECRETS).join(name));
    migrate(&old, &now);
    // A move that could not be made leaves the keys where they were, still read, rather than lost.
    if !now.is_file() && old.is_file() { old } else { now }
}

/// `SecretFiles.migrate(old, now)`: `old` moved to `now` when there is none there yet, byte for byte. One left beside a file
/// already moved is deleted, and so is a half-written one, so that no key stays in Ai's folder.
pub fn migrate(old: &Path, now: &Path) {
    let moved = old.is_file() && fs::symlink_metadata(now).is_err();
    if moved && fs::rename(old, now).is_err() {
        // Another file system: a copy, checked, then the original goes.
        let temp = now.with_file_name(TEMP);
        let copied = fs::read(old)
            .and_then(|bytes| write_private(&temp, &bytes).and_then(|()| Ok(fs::read(&temp)? == bytes)))
            .unwrap_or(false);
        if !copied || fs::rename(&temp, now).is_err() {
            let _ = fs::remove_file(&temp);
        }
    }
    if now.is_file() {
        // On Windows the system's tool is asked, so only of one just moved: what is made here has the folder's list already.
        if cfg!(unix) || old.is_file() || moved {
            let _ = owner_only(now);
        }
        if old.is_file() {
            let _ = fs::remove_file(old);
        }
    }
    let _ = fs::remove_file(old.with_file_name(TEMP));
}

/// `CliRun.prepare(data)`: the command-line apps' folder made its owner's alone and emptied of what a crash left, and what they
/// left in the old one in Ai's folder deleted. Run once a launch, before any turn starts. It is made in `own`, this computer's own side of the
/// data folder `data`: the same one, but where that is on a share.
///
/// # Errors
///
/// Where it cannot be made. What is left in it and cannot be deleted is passed by, as Kotlin does.
pub fn prepare_cli_run(data: &Path, own: &Path) -> io::Result<PathBuf> {
    old_run_gone(&data.join(OLD_CLI_RUN));
    let folder = own.join(CLI_RUN);
    fs::create_dir_all(&folder)?;
    let _ = owner_only(&folder);
    for left in fs::read_dir(&folder)?.flatten() {
        gone(&left.path());
    }
    Ok(folder)
}

/// The folder the command-line apps ran in emptied of theirs, and deleted when nothing of the app's is in it.
fn old_run_gone(old: &Path) {
    if !fs::symlink_metadata(old).is_ok_and(|m| m.is_dir()) {
        return gone(old);
    }
    let kept = |name: &str| KEPT_IN_RUN.iter().any(|path| path.strip_prefix("run/") == Some(name));
    for left in fs::read_dir(old).into_iter().flatten().flatten() {
        if !left.file_name().to_str().is_some_and(kept) {
            gone(&left.path());
        }
    }
    let _ = fs::remove_dir(old);
}

/// A file or a folder deleted, a link itself and never what it leads to.
fn gone(path: &Path) {
    let folder = fs::symlink_metadata(path).is_ok_and(|m| m.is_dir());
    let _ = if folder { fs::remove_dir_all(path) } else { fs::remove_file(path) };
}

/// A file of one turn's own in the command-line apps' folder: deleted when it is let go of.
#[derive(Debug)]
pub struct TurnFile {
    path: PathBuf,
}

impl TurnFile {
    /// `CliRun.turnFile(dir, stem, extension, text)`.
    ///
    /// # Errors
    ///
    /// Where it cannot be written.
    pub fn new(folder: &Path, stem: &str, extension: &str, text: &str) -> io::Result<Self> {
        // Held before it is written, so that one half written goes too.
        let file = Self { path: folder.join(format!("{stem}-{}.{extension}", its_own())) };
        write_private(&file.path, text.as_bytes())?;
        Ok(file)
    }

    /// Where it is.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TurnFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// A name no other file of this folder has: this process, when, and how many came before it. It keeps nothing secret.
fn its_own() -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    format!("{:x}-{at:x}-{:x}", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed))
}
