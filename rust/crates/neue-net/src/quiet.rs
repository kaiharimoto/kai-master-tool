//! How long a request may take: as long as something of it goes, either way (B1909). One in which nothing goes for [`SILENCE`] is ended. A limit on the
//! whole ended what was large on a slow line though it went, each try from the beginning.

#![allow(clippy::disallowed_types)] // The one agent's own connection: `tests/law.rs` holds it to that.

use std::io::{Error as Io, ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use socket2::SockRef;
use ureq::config::ConfigBuilder;
use ureq::typestate::AgentScope;
use ureq::unversioned::transport::{Buffers, ConnectionDetails, LazyBuffers, NextTimeout, Transport};
use ureq::{Error, Timeout};

/// How long nothing may go, up or down.
pub const SILENCE: Duration = Duration::from_mins(1);

/// The longest of all, for a server that says a letter a minute for ever.
pub const LONGEST: Duration = Duration::from_hours(3);

/// How much of ours the system takes at a time. It would take megabytes at once, and while those went over a slow line nothing would seem to go. This
/// much goes in half a minute at 40 kbit/s.
const SENDS: usize = 128 * 1024;

/// A request's limits: `silence`, and `longest` for the whole.
pub(crate) fn limits(
    config: ConfigBuilder<AgentScope>,
    silence: Duration,
    longest: Duration,
) -> ConfigBuilder<AgentScope> {
    config.timeout_per_read(Some(silence)).timeout_per_write(Some(silence)).timeout_global(Some(longest))
}

/// A connection to `at`, reached within `wait`, to which the system takes [`SENDS`] at a time.
pub(crate) fn connect(details: &ConnectionDetails<'_>, at: SocketAddr, wait: Duration) -> Result<Line, Error> {
    let stream = TcpStream::connect_timeout(&at, wait).map_err(|why| late(why, Timeout::Connect))?;
    if details.config.no_delay() {
        stream.set_nodelay(true)?;
    }
    // A system that will not have it sends as it did.
    let _ = SockRef::from(&stream).set_send_buffer_size(SENDS);
    let stream = Arc::new(stream);
    let ends: Weak<TcpStream> = Arc::downgrade(&stream);
    (details.register_shutdown)(ends)?;
    let buffers = LazyBuffers::new(details.config.input_buffer_size(), details.config.output_buffer_size());
    Ok(Line { stream, buffers })
}

/// What an error says: that the time was up, which each system has a word of its own for, or anything else.
fn late(why: Io, of: Timeout) -> Error {
    if matches!(why.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) { Error::Timeout(of) } else { Error::Io(why) }
}

/// A connection that the library speaks over, as over its own, which it lets nobody else make.
pub(crate) struct Line {
    /// Held once more, weakly, by whoever may stop it.
    stream: Arc<TcpStream>,
    buffers: LazyBuffers,
}

impl std::fmt::Debug for Line {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Line").finish_non_exhaustive()
    }
}

/// The time there is: an error where there is none left.
fn left(timeout: &NextTimeout) -> Result<Option<Duration>, Error> {
    if timeout.after.is_zero() { Err(Error::Timeout(timeout.reason)) } else { Ok(timeout.not_zero().map(|time| *time)) }
}

impl Transport for Line {
    fn buffers(&mut self) -> &mut dyn Buffers {
        &mut self.buffers
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), Error> {
        let timeout = timeout.for_write();
        // Anew for each piece that the system takes of it.
        self.stream.set_write_timeout(left(&timeout)?)?;
        let output = &self.buffers.output()[..amount];
        (&*self.stream).write_all(output).map_err(|why| late(why, timeout.reason))
    }

    fn await_input(&mut self, timeout: NextTimeout) -> Result<bool, Error> {
        let timeout = timeout.for_read();
        let until = left(&timeout)?.map(|time| Instant::now() + time);
        let came = loop {
            let time = until.map(|until| until.saturating_duration_since(Instant::now()));
            if time.is_some_and(|time| time.is_zero()) {
                return Err(Error::Timeout(timeout.reason));
            }
            self.stream.set_read_timeout(time).or_else(closed)?;
            match (&*self.stream).read(self.buffers.input_append_buf()) {
                // A signal to the app is no answer.
                Err(why) if why.kind() == ErrorKind::Interrupted => {}
                came => break came.map_err(|why| late(why, timeout.reason))?,
            }
        };
        self.buffers.input_appended(came);
        Ok(came > 0)
    }

    fn is_open(&mut self) -> bool {
        // One kept from an earlier request has nothing to say: a letter of it, or its end, and it is not used again.
        let quiet = self.stream.set_nonblocking(true).is_ok()
            && matches!(self.stream.peek(&mut [0]), Err(why) if why.kind() == ErrorKind::WouldBlock);
        self.stream.set_nonblocking(false).is_ok() && quiet
    }
}

/// A Mac takes no time for a connection whose other end has closed it, and what that said before may be read still.
fn closed(why: Io) -> Result<(), Io> {
    if cfg!(target_vendor = "apple") && why.kind() == ErrorKind::InvalidInput { Ok(()) } else { Err(why) }
}
