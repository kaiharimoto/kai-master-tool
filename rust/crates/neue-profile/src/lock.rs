//! One app on one data folder (`InstanceLock.kt`): a file in the folder locked for as long as the app runs. The system lets
//! it go when the process ends, however it ends, so a crash never leaves the folder shut.
//!
//! **In Java's way.** The Kotlin app locks with `FileChannel.tryLock`, which on Linux and the Mac is a record lock
//! (`fcntl`). The standard library's `File::try_lock` is `flock` there, and the two do not see each other: with Java holding
//! a file, `flock` took it all the same (tried on Linux, 23 December 2026; `docs/rust/R8.md`). So this takes the record lock,
//! and the app that replaces Kotlin's, and Kotlin's, keep out of each other's way. On Windows both are `LockFileEx`.
//!
//! A record lock is the process's, not the open file's: closing any other handle this process has on the same file lets it
//! go, and a second take by the same process is given. Nothing else here opens the file.

use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// The preview's own lock. The app that takes Kotlin's place takes Kotlin's, `neue.lock`.
pub const FILE: &str = "neue-rs-preview.lock";

/// The Kotlin app's (`InstanceLock.FILE`).
pub const KOTLINS: &str = "neue.lock";

/// How long a start waits for the app before it to let the folder go (`InstanceLock.WAIT_MS`): an update's new build starts
/// while the one it replaced may still be closing.
pub const WAIT: Duration = Duration::from_secs(20);

const STEP: Duration = Duration::from_millis(200);

/// The folder held, until this is dropped or the process ends.
#[derive(Debug)]
pub struct Hold {
    file: Arc<File>,
}

impl Hold {
    /// The file the lock is on: what is written by it goes by the connection the lock goes by.
    pub(crate) fn file(&self) -> &Arc<File> {
        &self.file
    }
}

/// Takes the lock at `path`, trying for `wait`; none while another process holds it to the end.
///
/// # Errors
///
/// The file cannot be opened, or the system will not lock it.
pub fn take(path: &Path, wait: Duration) -> io::Result<Option<Hold>> {
    let file = File::options().write(true).create(true).truncate(false).open(path)?;
    let until = Instant::now() + wait;
    loop {
        if locked(&file)? {
            return Ok(Some(Hold { file: Arc::new(file) }));
        }
        if Instant::now() >= until {
            return Ok(None);
        }
        thread::sleep(STEP);
    }
}

/// Whether the lock was taken; not, when another process has it.
#[cfg(all(unix, not(target_os = "emscripten")))]
fn locked(file: &File) -> io::Result<bool> {
    use rustix::fs::{FlockOperation, fcntl_lock};
    use rustix::io::Errno;
    match fcntl_lock(file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(true),
        // POSIX lets a system say either.
        Err(Errno::ACCESS | Errno::AGAIN) => Ok(false),
        Err(why) => Err(why.into()),
    }
}

/// Whether the lock was taken; not, when another process has it. The Lounge's page, a browser's, holds no folder.
#[cfg(any(not(unix), target_os = "emscripten"))]
fn locked(file: &File) -> io::Result<bool> {
    match file.try_lock() {
        Ok(()) => Ok(true),
        Err(std::fs::TryLockError::WouldBlock) => Ok(false),
        Err(std::fs::TryLockError::Error(why)) => Err(why),
    }
}
