//! The one door by which a file is waited for until the disk has it. On a Mac the standard library asks for more than other systems give
//! (`F_FULLFSYNC`: the drive's own memory emptied as well), and a drive reached over the network says it has no such thing. That is no
//! failed write: the plain wait is asked for then, as Java does (B1599). Every other error stays one.

use std::fs::File;
use std::io;

/// `file` on the disk when this returns.
///
/// # Errors
///
/// The system's: the bytes may not be there.
pub fn settled(file: &File) -> io::Result<()> {
    match full(file) {
        #[cfg(all(unix, not(target_os = "emscripten")))]
        Err(why) if not_offered(&why) => Ok(rustix::fs::fsync(file)?),
        done => done,
    }
}

/// Whether `why` says that there is no such wait here, and not that it failed.
#[cfg(all(unix, not(target_os = "emscripten")))]
fn not_offered(why: &io::Error) -> bool {
    use rustix::io::Errno;
    Errno::from_io_error(why)
        .is_some_and(|why| [Errno::NOTSUP, Errno::OPNOTSUPP, Errno::INVAL, Errno::NOTTY].contains(&why))
}

fn full(file: &File) -> io::Result<()> {
    #[cfg(any(test, feature = "testing"))]
    if let Some(why) = REFUSES.get() {
        return Err(io::Error::from_raw_os_error(why));
    }
    file.sync_all()
}

#[cfg(any(test, feature = "testing"))]
thread_local! {
    static REFUSES: std::cell::Cell<Option<i32>> = const { std::cell::Cell::new(None) };
}

/// What `does` gives on a drive that answers the full wait with the system's error `why`, on this thread: for a test.
#[cfg(any(test, feature = "testing"))]
pub fn refusing<T>(why: i32, does: impl FnOnce() -> T) -> T {
    /// Taken back also where `does` panics.
    struct Back;
    impl Drop for Back {
        fn drop(&mut self) {
            REFUSES.set(None);
        }
    }
    let _back = Back;
    REFUSES.set(Some(why));
    does()
}
