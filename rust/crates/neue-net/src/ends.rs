//! A socket that ends when it is told to, whoever waits on it and whatever system it is on: what the lines of the remote
//! ([`crate::line`]), a duel on two devices ([`crate::table`]) and the Lounge's door ([`crate::door_relay`]) are read by.

#![allow(clippy::disallowed_types)] // Theirs.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;

/// What a line is carried by: a socket, or the Lounge's door ([`crate::door_relay`]). One thread reads and any may write.
pub(crate) trait Carries: Send + Sync {
    /// Some bytes, waited for no longer than `within`; none at the end.
    fn read(&self, into: &mut [u8], within: Duration) -> io::Result<usize>;

    /// Some of `from` written, waited for no longer than `within`.
    fn write(&self, from: &[u8], within: Duration) -> io::Result<usize>;

    /// Ended, for whoever reads too.
    fn shut(&self);
}

impl Carries for TcpStream {
    fn read(&self, into: &mut [u8], within: Duration) -> io::Result<usize> {
        waits(self, Some(Instant::now() + within), &|| false)?;
        Read::read(&mut &*self, into)
    }

    fn write(&self, from: &[u8], within: Duration) -> io::Result<usize> {
        self.set_write_timeout(Some(within))?;
        Write::write(&mut &*self, from)
    }

    fn shut(&self) {
        let _ = self.shutdown(Shutdown::Both);
    }
}

/// How often what waits on a socket looks whether it was ended.
const LOOK: Duration = Duration::from_millis(250);

/// Waits until `socket` has something to read, or its end; not once it is `over`. It is asked, and never read with a time to be
/// back by: Windows says of a socket whose read ran out of time that nobody knows what became of what it had, and that it is to
/// be closed. What runs out here has touched nothing, and the socket is waited on again.
///
/// # Errors
///
/// `until` came, which [`crate::line`] knows; or the system's own.
pub(crate) fn waits(socket: &TcpStream, until: Option<Instant>, over: &dyn Fn() -> bool) -> io::Result<bool> {
    loop {
        if over() {
            return Ok(false);
        }
        let left = until.map_or(LOOK, |until| until.saturating_duration_since(Instant::now()));
        let time = Timespec::try_from(left.min(LOOK)).map_err(io::Error::other)?;
        match poll(&mut [PollFd::new(socket, PollFlags::IN)], Some(&time)) {
            Ok(1..) => return Ok(true),
            Ok(0) if left.is_zero() => return Err(io::ErrorKind::TimedOut.into()),
            Ok(0) | Err(Errno::INTR) => {}
            Err(why) => return Err(why.into()),
        }
    }
}

/// A socket whose reading ends once it is ended from here, whatever the other end does. A shut socket wakes whoever reads it on
/// Linux and a Mac; on Windows it wakes nobody, so what waits looks for itself. All that are cloned from one end together.
#[derive(Clone)]
pub(crate) struct Ends {
    socket: Arc<TcpStream>,
    over: Arc<AtomicBool>,
    /// What ends it besides: whoever let it in is no more.
    house: Option<Arc<AtomicBool>>,
}

impl Ends {
    pub(crate) fn of(socket: TcpStream, house: Option<Arc<AtomicBool>>) -> Self {
        Self { socket: Arc::new(socket), over: Arc::default(), house }
    }

    fn is_over(&self) -> bool {
        self.over.load(Ordering::SeqCst) || self.house.as_ref().is_some_and(|house| house.load(Ordering::SeqCst))
    }

    /// Some bytes, waited for until `until` or for as long as it takes.
    fn read_until(&self, into: &mut [u8], until: Option<Instant>) -> io::Result<usize> {
        if waits(&self.socket, until, &|| self.is_over())? { Read::read(&mut &*self.socket, into) } else { Ok(0) }
    }
}

impl Read for Ends {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.read_until(into, None)
    }
}

impl Carries for Ends {
    fn read(&self, into: &mut [u8], within: Duration) -> io::Result<usize> {
        self.read_until(into, Some(Instant::now() + within))
    }

    fn write(&self, from: &[u8], within: Duration) -> io::Result<usize> {
        Carries::write(&*self.socket, from, within)
    }

    fn shut(&self) {
        self.over.store(true, Ordering::SeqCst);
        let _ = self.socket.shutdown(Shutdown::Both);
    }
}
