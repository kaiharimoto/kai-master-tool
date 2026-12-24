//! One line of JSON a message, over a pinned handshake ([`crate::identity`]): what the desk and its phone speak. One thread
//! hears and any may say: what is said waits for no one who listens, and one line is never written into another.

#![allow(clippy::disallowed_types)] // With `remote_server.rs` and `phone_link.rs`, the remote's sockets.

use std::io::{self, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_core::kotlin;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use rustls::{Connection, ConnectionCommon, SideData};

/// How long the other end may take to let something be written.
const WRITE: Duration = Duration::from_secs(10);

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
/// `until` came, which [`late`] knows; or the system's own.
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

/// A carrier read or written until a moment, as rustls reads and writes.
pub(crate) struct Until<'a>(pub(crate) &'a dyn Carries, pub(crate) Instant);

impl Until<'_> {
    fn left(&self) -> io::Result<Duration> {
        let left = self.1.saturating_duration_since(Instant::now());
        if left.is_zero() { Err(io::ErrorKind::TimedOut.into()) } else { Ok(left) }
    }
}

impl Read for Until<'_> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.read(into, self.left()?)
    }
}

impl Write for Until<'_> {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.0.write(from, self.left()?)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A connection, once its handshake is over.
pub(crate) struct Line {
    under: Box<dyn Carries>,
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
pub(crate) fn late(why: &io::Error) -> bool {
    matches!(why.kind(), io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock)
}

/// The whole of a handshake before `until`, whatever the other end does.
pub(crate) fn shake<S: SideData>(tls: &mut ConnectionCommon<S>, under: &dyn Carries, until: Instant) -> io::Result<()> {
    let mut under = Until(under, until);
    loop {
        while tls.wants_write() {
            tls.write_tls(&mut under)?;
        }
        if !tls.is_handshaking() {
            return Ok(());
        }
        match tls.read_tls(&mut under) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(_) => {}
            Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
            Err(why) if late(&why) => return Err(io::ErrorKind::TimedOut.into()),
            Err(why) => return Err(why),
        }
        if let Err(why) = tls.process_new_packets() {
            // Whoever is refused is told so, as far as TLS says it.
            let _ = tls.write_tls(&mut under);
            return Err(io::Error::new(io::ErrorKind::InvalidData, why));
        }
    }
}

impl Line {
    /// `under` with a handshake done over it before `until`.
    ///
    /// # Errors
    ///
    /// It was not: it ran out of time, was refused, or broke off.
    pub(crate) fn begin(under: Box<dyn Carries>, mut tls: Connection, until: Instant) -> io::Result<Self> {
        // A feed is longer than what rustls holds back by itself.
        tls.set_buffer_limit(None);
        match &mut tls {
            Connection::Client(tls) => shake(tls, &*under, until)?,
            Connection::Server(tls) => shake(tls, &*under, until)?,
        }
        Ok(Self { under, tls: Mutex::new(tls) })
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
        let mut under = Until(&*self.under, Instant::now() + WRITE);
        while tls.wants_write() {
            tls.write_tls(&mut under)?;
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
            let came = match self.under.read(&mut chunk, left) {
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
        self.under.shut();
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
    use std::sync::Arc;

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

    /// A socket whose reads are troubled when it is told so: broken for good, or only interrupted, once.
    struct Troubled(TcpStream, Arc<Mutex<Option<io::ErrorKind>>>);

    impl Carries for Troubled {
        fn read(&self, into: &mut [u8], within: Duration) -> io::Result<usize> {
            let mut trouble = self.1.lock().expect("mine");
            match *trouble {
                Some(io::ErrorKind::Interrupted) => {
                    *trouble = None;
                    Err(io::ErrorKind::Interrupted.into())
                }
                Some(kind) => Err(kind.into()),
                None => Carries::read(&self.0, into, within),
            }
        }

        fn write(&self, from: &[u8], within: Duration) -> io::Result<usize> {
            Carries::write(&self.0, from, within)
        }

        fn shut(&self) {
            Carries::shut(&self.0);
        }
    }

    /// A phone's line and its desk's, the phone's troubled as it is told.
    fn both() -> (Line, Line, Arc<Mutex<Option<io::ErrorKind>>>) {
        let who = |name| Arc::new(crate::identity::Identity::make(name, 0).expect("made"));
        let (desk, phone) = (who("A desk"), who("A phone"));
        let print = crate::identity::fingerprint(crate::identity::Signs::certificate(&*desk));
        let server = crate::identity::desk_end(desk, Box::new(|_| true), Box::new(|| false)).expect("a desk");
        let client = Arc::new(crate::identity::phone_end(phone, &print).expect("a phone"));
        let door = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
        let at = door.local_addr().expect("its address");
        let until = Instant::now() + Duration::from_secs(10);
        let answers = std::thread::spawn(move || {
            let (socket, _) = door.accept().expect("a phone");
            let tls = rustls::ServerConnection::new(Arc::new(server)).expect("an end");
            Line::begin(Box::new(socket), Connection::Server(tls), until).expect("shaken")
        });
        let trouble = Arc::new(Mutex::new(Some(io::ErrorKind::Interrupted)));
        let socket = Troubled(TcpStream::connect(at).expect("there"), Arc::clone(&trouble));
        let nobody = rustls::pki_types::ServerName::from(at.ip());
        let tls = rustls::ClientConnection::new(client, nobody).expect("an end");
        let phone = Line::begin(Box::new(socket), Connection::Client(tls), until).expect("shaken, though interrupted");
        (phone, answers.join().expect("shaken"), trouble)
    }

    #[test]
    fn a_line_that_breaks_ends_at_once_and_one_interrupted_goes_on() {
        let (phone, desk, trouble) = both();
        let mut heard = Heard::default();
        let soon = || Instant::now() + Duration::from_secs(5);
        desk.say("one").expect("said");
        *trouble.lock().expect("mine") = Some(io::ErrorKind::Interrupted);
        assert_eq!(phone.next(&mut heard, 8, soon()), Next::Line("one".into()));
        *trouble.lock().expect("mine") = Some(io::ErrorKind::ConnectionReset);
        let began = Instant::now();
        assert_eq!(phone.next(&mut heard, 8, soon()), Next::Broken);
        assert!(began.elapsed() < Duration::from_secs(1));
        assert_eq!(phone.next(&mut heard, 8, soon()), Next::Broken, "and stays so");
    }

    #[test]
    fn a_line_closed_with_a_word_ends_and_one_cut_off_is_broken() {
        let soon = || Instant::now() + Duration::from_secs(5);
        let (phone, desk, trouble) = both();
        *trouble.lock().expect("mine") = None;
        desk.say("last").expect("said");
        desk.close();
        let mut heard = Heard::default();
        assert_eq!(phone.next(&mut heard, 8, soon()), Next::Line("last".into()));
        assert_eq!(phone.next(&mut heard, 8, soon()), Next::End);
        let (phone, desk, _) = both();
        desk.under.shut();
        assert_eq!(phone.next(&mut Heard::default(), 8, soon()), Next::Broken);
    }
}
