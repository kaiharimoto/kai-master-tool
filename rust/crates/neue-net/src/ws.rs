//! A browser's socket at the Lounge's door ([`lounge_door`](super::lounge_door)): RFC 6455 as a server speaks it, text alone. What it is told
//! waits in a line of its own, which a browser that reads nothing cannot make grow without end; what it says is held to a size
//! and a pace.

#![allow(clippy::disallowed_types)]

use std::io::{self, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::duel::lounge::lounge_wire::{self, MAX_IN};

use crate::{door_relay, ends};

/// `pingPeriodMillis`: how often a quiet browser is asked whether it is there.
const PING: Duration = Duration::from_secs(20);
/// `timeoutMillis`: how long it may say nothing at all, an answer to that included.
const SILENCE: Duration = Duration::from_secs(40);
/// `BURST`: messages a socket may send at once.
const BURST: f64 = 40.0;
/// `RATE`: and a second after that.
const RATE: f64 = 15.0;
/// The most that waits to be sent. Past it the browser is let go of, and comes back by itself with the whole table.
const BEHIND: usize = 24 * 1024 * 1024;
/// How long one write may wait on whoever reads it.
const WRITE_TIME: Duration = Duration::from_secs(30);
/// How long the last words have to go out.
const LAST_WORDS: Duration = Duration::from_millis(1500);

const TEXT: u8 = 1;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const ASKS: u8 = 9;
const ANSWERS: u8 = 10;

/// The handshake's answer to a browser's key.
pub(crate) fn accepts(key: &str) -> String {
    let proof = door_relay::proof(key);
    format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {proof}\r\n\r\n"
    )
}

/// A frame as a server writes it, whole and unmasked.
fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | kind];
    match (u8::try_from(body.len()), u16::try_from(body.len())) {
        (Ok(n), _) if n < 126 => out.push(n),
        (_, Ok(n)) => {
            out.push(126);
            out.extend(n.to_be_bytes());
        }
        _ => {
            out.push(127);
            out.extend(u64::try_from(body.len()).unwrap_or(u64::MAX).to_be_bytes());
        }
    }
    out.extend(body);
    out
}

fn goodbye(code: u16, why: &str) -> Vec<u8> {
    let mut body = code.to_be_bytes().to_vec();
    body.extend(why.as_bytes());
    frame(CLOSE, &body)
}

/// `CloseReason.Codes.VIOLATED_POLICY`.
pub(crate) const AGAINST: u16 = 1008;
/// `CloseReason.Codes.TRY_AGAIN_LATER`.
pub(crate) const LATER: u16 = 1013;

/// A message to a browser that is not to stay, before it is [`refuse`]d.
pub(crate) fn tell(mut to: &TcpStream, message: &str) -> io::Result<()> {
    to.set_write_timeout(Some(LAST_WORDS))?;
    to.write_all(&frame(TEXT, message.as_bytes()))
}

/// Told why by a goodbye of this `code`, and let go of.
pub(crate) fn refuse(mut to: &TcpStream, code: u16, why: &str) -> io::Result<()> {
    let until = Instant::now() + LAST_WORDS;
    to.set_write_timeout(Some(LAST_WORDS))?;
    to.write_all(&goodbye(code, why))?;
    let _ = to.shutdown(Shutdown::Write);
    // What the browser had already sent is read out, or its system would throw the answer away with it.
    // It has one time for all of that: a byte now and then buys no more.
    let mut sent = [0; 16 * 1024];
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        to.set_read_timeout(Some(left))?;
        if !matches!(to.read(&mut sent), Ok(1..)) {
            return Ok(());
        }
    }
}

enum Told {
    Frame(Vec<u8>),
    Close,
}

/// What a browser is told with. It may be given to whoever has something to say; once closed it says nothing more.
#[derive(Clone)]
pub struct Says {
    line: Sender<Told>,
    waiting: Arc<AtomicUsize>,
    stream: Arc<TcpStream>,
    /// Its socket was ended from here.
    ended: Arc<AtomicBool>,
}

impl Says {
    fn put(&self, frame: Vec<u8>) {
        let size = frame.len();
        if self.waiting.fetch_add(size, Ordering::SeqCst) + size > BEHIND {
            // It reads nothing: its socket ends, and with it what waits.
            self.ended.store(true, Ordering::SeqCst);
            let _ = self.stream.shutdown(Shutdown::Both);
            return;
        }
        let _ = self.line.send(Told::Frame(frame));
    }

    /// A message to it.
    pub fn say(&self, message: &str) {
        self.put(frame(TEXT, message.as_bytes()));
    }

    /// The end, after what was already said.
    pub fn close(&self) {
        let _ = self.line.send(Told::Close);
    }
}

/// The line to a browser begun: written by a thread of its own, for as long as it may be here.
pub(crate) fn says(to: TcpStream, stays: Box<dyn Fn() -> bool + Send>) -> io::Result<Says> {
    asking(to, stays, PING)
}

/// [`says`], the browser asked whether it is there `every` so often, whatever else it is told meanwhile: one that only listens
/// says nothing but its answers to that.
fn asking(mut to: TcpStream, stays: Box<dyn Fn() -> bool + Send>, every: Duration) -> io::Result<Says> {
    to.set_write_timeout(Some(WRITE_TIME))?;
    let (line, told) = channel();
    let waiting = Arc::new(AtomicUsize::new(0));
    let (left, stream) = (Arc::clone(&waiting), Arc::new(to.try_clone()?));
    let writes = move || {
        let mut asked = Instant::now();
        loop {
            let until = every.saturating_sub(asked.elapsed());
            let came = if until.is_zero() { Err(RecvTimeoutError::Timeout) } else { told.recv_timeout(until) };
            let next = match came {
                Ok(Told::Frame(frame)) => frame,
                Err(RecvTimeoutError::Timeout) => {
                    asked = Instant::now();
                    frame(ASKS, b"")
                }
                Ok(Told::Close) | Err(RecvTimeoutError::Disconnected) => break,
            };
            // The passcode was changed meanwhile: the browser is let go of, and asks for the new one.
            if !stays() || to.write_all(&next).is_err() {
                break;
            }
            left.fetch_sub(next.len().min(left.load(Ordering::SeqCst)), Ordering::SeqCst);
        }
        let _ = to.write_all(&goodbye(1000, ""));
        let _ = to.shutdown(Shutdown::Write);
        // The browser's own goodbye ends what hears it; one that sends none is not waited for longer than this.
        thread::sleep(LAST_WORDS);
        let _ = to.shutdown(Shutdown::Both);
    };
    thread::Builder::new().name("told to a guest".into()).spawn(writes)?;
    Ok(Says { line, waiting, stream, ended: Arc::default() })
}

/// One frame of a browser's: whether it is a message's last, its kind and its body, unmasked.
fn read(from: &mut impl Read) -> io::Result<(bool, u8, Vec<u8>)> {
    let wrong = |what: &str| io::Error::new(io::ErrorKind::InvalidData, what.to_string());
    let mut two = [0; 2];
    from.read_exact(&mut two)?;
    let (last, kind) = (two[0] & 0x80 != 0, two[0] & 0x0f);
    // No extension was agreed, and a browser always masks.
    if two[0] & 0x70 != 0 || two[1] & 0x80 == 0 {
        return Err(wrong("no frame of a browser's"));
    }
    let length = match two[1] & 0x7f {
        126 => {
            let mut n = [0; 2];
            from.read_exact(&mut n)?;
            u64::from(u16::from_be_bytes(n))
        }
        127 => {
            let mut n = [0; 8];
            from.read_exact(&mut n)?;
            u64::from_be_bytes(n)
        }
        n => u64::from(n),
    };
    let length = usize::try_from(length).ok().filter(|n| *n <= if kind >= CLOSE { 125 } else { MAX_IN });
    let length = length.ok_or_else(|| wrong("too long"))?;
    if kind >= CLOSE && !last {
        return Err(wrong("half a control"));
    }
    let mut mask = [0; 4];
    from.read_exact(&mut mask)?;
    let mut body = vec![0; length];
    from.read_exact(&mut body)?;
    for (b, m) in body.iter_mut().zip(mask.iter().cycle()) {
        *b ^= m;
    }
    Ok((last, kind, body))
}

/// How many messages a browser may send now.
struct Pace {
    budget: f64,
    since: Instant,
}

impl Pace {
    /// One more, at `now`: whether it is within what may be sent.
    fn takes(&mut self, now: Instant) -> bool {
        self.budget = (self.budget + now.saturating_duration_since(self.since).as_secs_f64() * RATE).min(BURST);
        self.since = now;
        let within = self.budget >= 1.0;
        if within {
            self.budget -= 1.0;
        }
        within
    }
}

/// A browser's words, waited for as long as it may be silent, and no longer than until `over`.
struct Listens<F> {
    from: BufReader<TcpStream>,
    over: F,
}

impl<F: Fn() -> bool> Read for Listens<F> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        // What came already is at hand; Windows wakes no read of a socket that another thread shut, so what waits looks for itself.
        let until = Some(Instant::now() + SILENCE);
        if self.from.buffer().is_empty() && !ends::waits(self.from.get_ref(), until, &self.over)? {
            return Ok(0);
        }
        self.from.read(into)
    }
}

/// A browser heard until it ends or the door is `shut`: each message handed on, those past its pace and those that are none let go of.
pub(crate) fn hears(
    from: BufReader<TcpStream>,
    answers: &Says,
    shut: &AtomicBool,
    stays: impl Fn() -> bool,
    mut heard: impl FnMut(String),
) {
    // The handshake's own time to be read in is no more.
    if from.get_ref().set_read_timeout(None).is_err() {
        return;
    }
    let over = || shut.load(Ordering::SeqCst) || answers.ended.load(Ordering::SeqCst);
    let mut from = Listens { from, over };
    let mut pace = Pace { budget: BURST, since: Instant::now() };
    let mut message: Option<(u8, Vec<u8>)> = None;
    while let Ok((last, kind, body)) = read(&mut from) {
        match kind {
            ASKS => answers.put(frame(ANSWERS, &body)),
            ANSWERS => {}
            0 | TEXT | BINARY => {
                let (of, mut whole) = match (kind, message.take()) {
                    (0, Some(begun)) => begun,
                    (0, None) | (_, Some(_)) => return,
                    (kind, None) => (kind, Vec::new()),
                };
                whole.extend(body);
                if whole.len() > MAX_IN {
                    return;
                }
                if !last {
                    message = Some((of, whole));
                    continue;
                }
                if !pace.takes(Instant::now()) {
                    continue;
                }
                if !stays() {
                    return;
                }
                let text = String::from_utf8(whole).ok().filter(|_| of == TEXT);
                // What is no message of the Lounge's goes no further than this thread.
                if let Some(text) = text.filter(|text| lounge_wire::decode(text).is_some()) {
                    heard(text);
                }
            }
            _ => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;
    use std::net::{Ipv4Addr, TcpListener, TcpStream};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::{ASKS, BURST, Pace, accepts, asking, frame};

    /// It was asked only once nothing had been said to it for a while, so whoever watched a busy table was let go of for silence.
    #[test]
    fn a_browser_that_is_told_much_is_still_asked_whether_it_is_there() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a door");
        let mut browser = TcpStream::connect(door.local_addr().expect("an address")).expect("a browser");
        let says =
            asking(door.accept().expect("came").0, Box::new(|| true), Duration::from_millis(60)).expect("a line");
        // Told something all the while, until it was asked three times: how long that takes is the machine's matter.
        browser.set_read_timeout(Some(Duration::from_millis(10))).expect("a limit");
        let (began, mut told) = (Instant::now(), Vec::new());
        // Each word is three bytes, and each time it was asked two.
        while told.windows(2).filter(|two| *two == [0x80 | ASKS, 0]).count() < 3 {
            assert!(began.elapsed() < Duration::from_secs(10), "never asked, and told {} bytes", told.len());
            says.say("x");
            thread::sleep(Duration::from_millis(10));
            let mut some = [0; 512];
            let many = browser.read(&mut some).unwrap_or(0);
            told.extend_from_slice(&some[..many]);
        }
        says.close();
    }

    #[test]
    fn a_browsers_key_is_answered_as_the_standard_has_it() {
        assert!(accepts("dGhlIHNhbXBsZSBub25jZQ==").contains("Sec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n"));
    }

    #[test]
    fn a_quiet_hour_buys_one_burst_and_no_more() {
        let begun = Instant::now();
        let mut pace = Pace { budget: BURST, since: begun };
        let burst = |pace: &mut Pace, at| (0..200).filter(|_| pace.takes(at)).count();
        assert_eq!(burst(&mut pace, begun), 40);
        assert_eq!(burst(&mut pace, begun + Duration::from_secs(1)), 15);
        assert_eq!(burst(&mut pace, begun + Duration::from_hours(1)), 40);
    }

    #[test]
    fn a_frames_length_is_written_the_shortest_way() {
        assert_eq!(frame(1, b"hi"), [0x81, 2, b'h', b'i']);
        assert_eq!(frame(1, &[0; 126])[..4], [0x81, 126, 0, 126]);
        assert_eq!(frame(1, &vec![0; 65_536])[..10], [0x81, 127, 0, 0, 0, 0, 0, 1, 0, 0]);
    }
}
