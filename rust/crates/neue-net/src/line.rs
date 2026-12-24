//! One line of JSON a message, over a pinned handshake ([`crate::identity`]): what the desk and its phone speak. One thread
//! hears and any may say: what is said waits for no one who listens, and one line is never written into another.

#![allow(clippy::disallowed_types)] // With `remote_server.rs` and `phone_link.rs`, the remote's sockets.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_core::kotlin;
use rustls::{Connection, ConnectionCommon, SideData};

/// How long the other end may take to let something be written.
const WRITE: Duration = Duration::from_secs(10);

/// A connection, once its handshake is over.
pub(crate) struct Line {
    socket: TcpStream,
    tls: Mutex<Connection>,
}

/// What is heard, kept by the one who listens.
#[derive(Default)]
pub(crate) struct Heard {
    /// Words read and not yet a whole line.
    had: Vec<u8>,
    /// How far they were looked through, and how many of Java's letters that is.
    looked: usize,
    letters: usize,
    /// What was held since the handshake was asked for.
    begun: bool,
    ended: Option<Ended>,
}

/// Why nothing more will come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    /// The other end said that it was done.
    Said,
    /// It only went away, or said what TLS does not read.
    Broke,
    /// A line went past its most: what came with it is not looked at.
    Long,
}

/// What came of listening.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// A line, without its end.
    Line(String),
    /// Nothing whole in the time given.
    Quiet,
    /// Nothing more will come: the other end said that it was done.
    End,
    /// Nothing more will come: it broke off, or said a line longer than it may.
    Broken,
}

/// Whether a socket's error is only its time run out, by whichever name its system gives it.
fn late(why: &io::Error) -> bool {
    matches!(why.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock)
}

/// The whole of a handshake before `until`, whatever the other end does.
fn shake<S: SideData>(tls: &mut ConnectionCommon<S>, mut socket: &TcpStream, until: Instant) -> io::Result<()> {
    let time = || {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() { Err(io::Error::from(io::ErrorKind::TimedOut)) } else { Ok(left) }
    };
    loop {
        while tls.wants_write() {
            socket.set_write_timeout(Some(time()?))?;
            tls.write_tls(&mut socket)?;
        }
        if !tls.is_handshaking() {
            return Ok(());
        }
        socket.set_read_timeout(Some(time()?))?;
        match tls.read_tls(&mut socket) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(_) => {}
            Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
            Err(why) if late(&why) => return Err(io::ErrorKind::TimedOut.into()),
            Err(why) => return Err(why),
        }
        if let Err(why) = tls.process_new_packets() {
            // Whoever is refused is told so, as far as TLS says it.
            let _ = tls.write_tls(&mut socket);
            return Err(io::Error::new(io::ErrorKind::InvalidData, why));
        }
    }
}

impl Line {
    /// `socket` with its handshake done before `until`.
    ///
    /// # Errors
    ///
    /// It was not: it ran out of time, was refused, or broke off.
    pub(crate) fn begin(socket: TcpStream, mut tls: Connection, until: Instant) -> io::Result<Self> {
        let _ = socket.set_nodelay(true);
        // A feed is longer than what rustls holds back by itself.
        tls.set_buffer_limit(None);
        match &mut tls {
            Connection::Client(tls) => shake(tls, &socket, until)?,
            Connection::Server(tls) => shake(tls, &socket, until)?,
        }
        socket.set_write_timeout(Some(WRITE))?;
        Ok(Self { socket, tls: Mutex::new(tls) })
    }

    fn tls(&self) -> MutexGuard<'_, Connection> {
        self.tls.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The certificate the other end showed in the handshake: the one thing a pin or a proof is ever about.
    pub(crate) fn certificate(&self) -> Option<Vec<u8>> {
        self.tls().peer_certificates().and_then(|all| all.first()).map(|c| c.to_vec())
    }

    /// Says one line, whole.
    ///
    /// # Errors
    ///
    /// Nobody took it.
    pub(crate) fn say(&self, line: &str) -> io::Result<()> {
        let mut tls = self.tls();
        tls.writer().write_all(line.as_bytes())?;
        tls.writer().write_all(b"\n")?;
        self.flush(&mut tls)
    }

    fn flush(&self, tls: &mut Connection) -> io::Result<()> {
        while tls.wants_write() {
            tls.write_tls(&mut &self.socket)?;
        }
        Ok(())
    }

    /// `lineOf(r, most)`: the next line, of at most `most` of Java's letters, waited for until `until`. One that breaks off
    /// before its end is no line: Kotlin's takes it for one.
    pub(crate) fn next(&self, heard: &mut Heard, most: usize, until: Instant) -> Next {
        if !std::mem::replace(&mut heard.begun, true) && self.take(&[], heard).is_err() {
            heard.ended = Some(Ended::Broke);
        }
        loop {
            if let Some(line) = heard.line(most) {
                return Next::Line(line);
            }
            match heard.ended {
                Some(Ended::Said) => return Next::End,
                Some(_) => return Next::Broken,
                None => {}
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Next::Quiet;
            }
            // Read without holding it, so that others may say something meanwhile.
            let mut chunk = [0; 16 * 1024];
            let read = self.socket.set_read_timeout(Some(left)).and_then(|()| (&self.socket).read(&mut chunk));
            let came = match read {
                Ok(n) => n,
                Err(why) if late(&why) || why.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => 0,
            };
            if came == 0 || self.take(&chunk[..came], heard).is_err() {
                heard.ended = Some(Ended::Broke);
            }
        }
    }

    /// What came over the socket, read by TLS into words.
    fn take(&self, mut came: &[u8], heard: &mut Heard) -> io::Result<()> {
        let mut tls = self.tls();
        loop {
            // Asked of it before anything more has come, too: what came with the end of the handshake is held there.
            let state = match tls.process_new_packets() {
                Ok(state) => state,
                Err(why) => {
                    let _ = self.flush(&mut tls);
                    return Err(io::Error::other(why));
                }
            };
            let at = heard.had.len();
            heard.had.resize(at + state.plaintext_bytes_to_read(), 0);
            tls.reader().read_exact(&mut heard.had[at..])?;
            if state.peer_has_closed() {
                heard.ended = Some(Ended::Said);
                break;
            }
            if came.is_empty() {
                break;
            }
            tls.read_tls(&mut came)?;
        }
        self.flush(&mut tls)
    }

    /// Ends it, for whoever listens too.
    pub(crate) fn shut(&self) {
        let _ = self.socket.shutdown(Shutdown::Both);
    }

    /// Its end said as TLS says it, and then ended.
    pub(crate) fn close(&self) {
        let mut tls = self.tls();
        tls.send_close_notify();
        let _ = self.flush(&mut tls);
        drop(tls);
        self.shut();
    }
}

impl Heard {
    /// A whole line, when there is one. One past `most` ends everything: it is never waited for to its end.
    fn line(&mut self, most: usize) -> Option<String> {
        while self.ended != Some(Ended::Long) && self.looked < self.had.len() {
            let b = self.had[self.looked];
            self.looked += 1;
            if b == b'\n' {
                let line = kotlin::decode_to_string(&self.had[..self.looked - 1]);
                self.had.drain(..self.looked);
                (self.looked, self.letters) = (0, 0);
                return Some(line);
            }
            // A letter is counted at its first byte, one of four bytes as the two Java makes of it.
            self.letters += match b {
                0x80..=0xbf => 0,
                0xf0..=0xff => 2,
                _ => 1,
            };
            if self.letters > most {
                self.ended = Some(Ended::Long);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(words: &[u8], most: usize) -> (Vec<String>, bool) {
        let mut heard = Heard { had: words.to_vec(), ..Heard::default() };
        let mut all = Vec::new();
        while let Some(line) = heard.line(most) {
            all.push(line);
        }
        (all, heard.ended.is_some())
    }

    /// `aLineWithNoEndClosesTheConnection`'s part on the reader itself.
    #[test]
    fn a_line_is_read_whole_and_never_past_its_most() {
        assert_eq!(lines(b"ok\nmore", 8), (vec!["ok".to_string()], false));
        assert_eq!(lines(b"\n\na\n", 1), (vec![String::new(), String::new(), "a".into()], false));
        assert_eq!(lines(b"12345678\n", 8), (vec!["12345678".into()], false));
        assert_eq!(lines(b"123456789\n", 8), (vec![], true));
        assert_eq!(lines(b"123456789", 8), (vec![], true), "though it has no end");
        // Counted as Java counts: one for a letter of three bytes, two for one of four.
        assert_eq!(lines("界界\n".as_bytes(), 2), (vec!["界界".into()], false));
        assert_eq!(lines("😀\n".as_bytes(), 2), (vec!["😀".into()], false));
        assert_eq!(lines("😀\n".as_bytes(), 1), (vec![], true));
        // The most is each line's own.
        assert_eq!(lines(b"1234\n1234\n", 4).0.len(), 2);
    }
}
