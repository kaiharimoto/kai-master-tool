//! A browser's socket at the Lounge's door ([`lounge_door`](super::lounge_door)): RFC 6455 as a server speaks it, text alone. What it is told
//! waits in a line of its own, which a browser that reads nothing cannot make grow without end; what it says is held to a size
//! and a pace.

#![allow(clippy::disallowed_types)]

use std::io::{self, BufReader, Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::duel::lounge::lounge_wire::{self, MAX_IN};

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

/// SHA-1 (RFC 3174), which the handshake's proof of understanding is made with and nothing secret is.
#[allow(clippy::many_single_char_names)] // The standard's own names.
fn sha1(bytes: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476, 0xc3d2_e1f0];
    let mut data = bytes.to_vec();
    data.push(0x80);
    while data.len() % 64 != 56 {
        data.push(0);
    }
    data.extend((u64::try_from(bytes.len()).unwrap_or(0) * 8).to_be_bytes());
    for block in data.chunks_exact(64) {
        let mut w = [0_u32; 80];
        for (word, four) in w.iter_mut().zip(block.chunks_exact(4)) {
            *word = four.iter().fold(0, |n, b| n << 8 | u32::from(*b));
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..20 => (b & c | !b & d, 0x5a82_7999),
                20..40 => (b ^ c ^ d, 0x6ed9_eba1),
                40..60 => (b & c | b & d | c & d, 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6_u32),
            };
            let next = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*word);
            (e, d, c, b, a) = (d, c, b.rotate_left(30), a, next);
        }
        for (sum, part) in h.iter_mut().zip([a, b, c, d, e]) {
            *sum = sum.wrapping_add(part);
        }
    }
    let mut out = [0; 20];
    for (four, word) in out.chunks_exact_mut(4).zip(h) {
        four.copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub(crate) fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for three in bytes.chunks(3) {
        let n = three.iter().fold(0_usize, |n, b| n << 8 | usize::from(*b)) << (8 * (3 - three.len()));
        for i in 0..4 {
            let letter = char::from(LETTERS[n >> (18 - 6 * i) & 63]);
            out.push(if i <= three.len() { letter } else { '=' });
        }
    }
    out
}

/// The handshake's answer to a browser's key.
pub(crate) fn accepts(key: &str) -> String {
    let proof = base64(&sha1(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()));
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

/// Told why, and let go of (1008, against the policy).
pub(crate) fn refuse(mut to: &TcpStream, why: &str) -> io::Result<()> {
    let until = Instant::now() + LAST_WORDS;
    to.set_write_timeout(Some(LAST_WORDS))?;
    to.write_all(&goodbye(1008, why))?;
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
}

impl Says {
    fn put(&self, frame: Vec<u8>) {
        let size = frame.len();
        if self.waiting.fetch_add(size, Ordering::SeqCst) + size > BEHIND {
            // It reads nothing: its socket ends, and with it what waits.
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
pub(crate) fn says(mut to: TcpStream, stays: Box<dyn Fn() -> bool + Send>) -> io::Result<Says> {
    to.set_write_timeout(Some(WRITE_TIME))?;
    let (line, told) = channel();
    let waiting = Arc::new(AtomicUsize::new(0));
    let (left, stream) = (Arc::clone(&waiting), Arc::new(to.try_clone()?));
    let writes = move || {
        loop {
            let next = match told.recv_timeout(PING) {
                Ok(Told::Frame(frame)) => frame,
                Err(RecvTimeoutError::Timeout) => frame(ASKS, b""),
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
    Ok(Says { line, waiting, stream })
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

/// A browser heard until it ends: each message handed on, those past its pace and those that are none let go of.
pub(crate) fn hears(
    mut from: BufReader<TcpStream>,
    answers: &Says,
    stays: impl Fn() -> bool,
    mut heard: impl FnMut(String),
) {
    if from.get_ref().set_read_timeout(Some(SILENCE)).is_err() {
        return;
    }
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
    use std::time::{Duration, Instant};

    use super::{BURST, Pace, accepts, base64, frame, sha1};

    #[test]
    fn a_browsers_key_is_answered_as_the_standard_has_it() {
        assert_eq!(base64(&sha1(b"abc")), "qZk+NkcGgWq6PiVxeFDCbJzQ2J0=");
        assert_eq!([base64(b""), base64(b"f"), base64(b"fo"), base64(b"foo")], ["", "Zg==", "Zm8=", "Zm9v"]);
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
