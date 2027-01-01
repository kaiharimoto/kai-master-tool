//! One line of JSON a message, over a pinned handshake ([`crate::identity`]): what the desk and its phone speak. One thread
//! hears and any may say: what is said waits for no one who listens, and one line is never written into another.

#![allow(clippy::disallowed_types)] // With `remote_server.rs` and `phone_link.rs`, the remote's sockets.

use std::io::{self, Read, Write};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_core::kotlin;
use rustls::{Connection, ConnectionCommon, SideData};

use crate::ends::Carries;

/// How long the other end may take to let something be written, whatever it is.
pub(crate) const WRITE: Duration = Duration::from_secs(10);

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

    /// Says one line, whole. What comes meanwhile is not read by TLS, which this holds: where both ends say more at once than the
    /// way between them holds, both stand still until [`WRITE`] is up. It is the phone's part that keeps it from that: the
    /// longest letter it may say ([`remote_messages::MOST`](neue_core::ai::remote::remote_messages::MOST), of three bytes a
    /// letter at the most) is far less than any system holds for one who does not read. A longer one needs a line that reads
    /// while it writes.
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
    use std::net::TcpStream;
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
        both_holding(None)
    }

    /// What a way is made to hold at each end, in bytes: half of what Windows gives by itself (64 KB), and a Mac and Linux more.
    const HOLDS: usize = 32 * 1024;

    /// The same, over a way that holds no more than `holds`.
    fn both_holding(holds: Option<usize>) -> (Line, Line, Arc<Mutex<Option<io::ErrorKind>>>) {
        let who = |name| Arc::new(crate::identity::Identity::make(name, 0).expect("made"));
        let (desk, phone) = (who("A desk"), who("A phone"));
        let print = crate::identity::fingerprint(crate::identity::Signs::certificate(&*desk));
        let server = crate::identity::desk_end(desk, Box::new(|_| true), Box::new(|| false)).expect("a desk");
        let client = Arc::new(crate::identity::phone_end(phone, &print).expect("a phone"));
        let door = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
        // Before anybody is there: a way that is open already does not shrink. Whoever comes to the door has the door's own.
        let hold = |socket: socket2::SockRef<'_>| {
            if let Some(most) = holds {
                socket.set_recv_buffer_size(most).and_then(|()| socket.set_send_buffer_size(most)).expect("held small");
            }
        };
        hold(socket2::SockRef::from(&door));
        let at = door.local_addr().expect("its address");
        let until = Instant::now() + Duration::from_secs(10);
        let answers = std::thread::spawn(move || {
            let (socket, _) = door.accept().expect("a phone");
            let tls = rustls::ServerConnection::new(Arc::new(server)).expect("an end");
            Line::begin(Box::new(socket), Connection::Server(tls), until).expect("shaken")
        });
        let trouble = Arc::new(Mutex::new(Some(io::ErrorKind::Interrupted)));
        let socket = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).expect("a socket");
        hold(socket2::SockRef::from(&socket));
        socket.connect(&at.into()).expect("there");
        let socket = Troubled(socket.into(), Arc::clone(&trouble));
        let nobody = rustls::pki_types::ServerName::from(at.ip());
        let tls = rustls::ClientConnection::new(client, nobody).expect("an end");
        let phone = Line::begin(Box::new(socket), Connection::Client(tls), until).expect("shaken, though interrupted");
        (phone, answers.join().expect("shaken"), trouble)
    }

    #[test]
    fn a_line_that_breaks_ends_at_once_and_one_interrupted_goes_on() {
        crate::quick::quick(Duration::from_secs(1), broken);
    }

    /// How long it was until a line that broke was over.
    fn broken() -> Duration {
        let (phone, desk, trouble) = both();
        let mut heard = Heard::default();
        let soon = || Instant::now() + Duration::from_secs(5);
        desk.say("one").expect("said");
        *trouble.lock().expect("mine") = Some(io::ErrorKind::Interrupted);
        assert_eq!(phone.next(&mut heard, 8, soon()), Next::Line("one".into()));
        *trouble.lock().expect("mine") = Some(io::ErrorKind::ConnectionReset);
        let began = Instant::now();
        assert_eq!(phone.next(&mut heard, 8, soon()), Next::Broken);
        let took = began.elapsed();
        assert_eq!(phone.next(&mut heard, 8, soon()), Next::Broken, "and stays so");
        took
    }

    /// The longest letter of a phone's, while the desk says its longest feed and hears nothing until that is said: it is taken
    /// though nobody reads, so neither waits for the other.
    #[test]
    fn a_phones_longest_letter_goes_through_beside_the_longest_feed() {
        use neue_core::ai::remote::{remote_feed, remote_messages};
        let letter = "界".repeat(remote_messages::MOST);
        let feed = "界".repeat(remote_feed::BYTES_MOST);
        let (phone, desk, trouble) = both_holding(Some(HOLDS));
        *trouble.lock().expect("mine") = None;
        let soon = || Instant::now() + Duration::from_secs(20);
        let (said, begins) = (feed.clone(), Arc::new(std::sync::Barrier::new(2)));
        let begun = Arc::clone(&begins);
        let its = std::thread::spawn(move || {
            begun.wait();
            desk.say(&said).expect("the feed is taken");
            desk.next(&mut Heard::default(), remote_messages::MOST, soon())
        });
        begins.wait();
        // Until the desk stands with its feed: it is far more than is held, and nobody here has read a word of it.
        std::thread::sleep(Duration::from_millis(200));
        assert!(!its.is_finished());
        phone.say(&letter).expect("the letter is taken, though the desk reads nothing yet");
        // Neither is written out where it fails: they are long.
        let whole = |came: Next, all: &str| matches!(came, Next::Line(line) if line == all);
        assert!(whole(phone.next(&mut Heard::default(), remote_feed::BYTES_MOST, soon()), &feed));
        assert!(whole(its.join().expect("no complaint"), &letter));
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
