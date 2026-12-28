//! What the app says to the study's browser and hears of it: a WebSocket of its own to this computer's own address, and nothing
//! else. Texts alone are sent; one that comes in pieces is put together, a ping is answered, and an end is an end.
#![allow(clippy::disallowed_types)]

use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use neue_core::ydk::deck_exports::base64;

use crate::ws::accepts;

/// How long the browser has to take the connection and to answer it.
const DIAL: Duration = Duration::from_secs(10);
/// The longest message heard: a kept picture or a replay is a few megabytes of it.
const MAX: usize = 256 * 1024 * 1024;
/// The longest answer to the first words.
const HEAD: usize = 16 * 1024;

const TEXT: u8 = 1;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

/// The half that is written to.
pub(super) struct Says(TcpStream);

/// The half that is read.
pub(super) struct Hears(BufReader<TcpStream>);

fn odd(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

/// A wait of `at_most` that ran out, in words of the app's own: each system has its own for it, and none names the browser.
fn silent(why: io::Error, at_most: Duration) -> io::Error {
    match why.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {
            let words = format!("The browser did not answer in {} seconds.", at_most.as_secs());
            io::Error::new(io::ErrorKind::TimedOut, words)
        }
        _ => why,
    }
}

/// The browser listening at `port` of this computer, asked for `path`.
pub(super) fn connect(port: u16, path: &str) -> io::Result<(Says, Hears)> {
    asked(port, path, DIAL).map_err(|why| silent(why, DIAL))
}

fn asked(port: u16, path: &str, at_most: Duration) -> io::Result<(Says, Hears)> {
    if !path.starts_with('/') || path.chars().any(|c| c.is_control() || c == ' ') {
        return Err(odd("the browser's address is not one"));
    }
    let mut stream = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), at_most)?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(at_most))?;
    // Sixteen bytes that differ from one connection to the next: the protocol asks for no more, and guards nothing by them.
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let key = base64(&now.to_be_bytes());
    let head = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: \
         {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    stream.write_all(head.as_bytes())?;
    let mut hears = BufReader::new(stream.try_clone()?);
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n\r\n") {
        let mut one = [0];
        hears.read_exact(&mut one)?;
        answer.extend(one);
        if answer.len() > HEAD {
            return Err(odd("the browser's answer has no end"));
        }
    }
    // It proves that it read this very asking: whatever else listens there is no browser.
    let proof = accepts(&key);
    let proof = proof.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Accept: ")).unwrap_or_default();
    let head = String::from_utf8_lossy(&answer);
    let said = head.lines().filter_map(|l| l.split_once(':'));
    let mut said = said.filter(|(name, _)| name.eq_ignore_ascii_case("Sec-WebSocket-Accept")).map(|(_, value)| value);
    if !head.starts_with("HTTP/1.1 101") || !said.any(|value| value.trim_ascii() == proof) {
        return Err(odd("the browser did not take the connection"));
    }
    stream.set_read_timeout(None)?;
    // A browser that takes nothing more is a fault, and holds nobody.
    stream.set_write_timeout(Some(DIAL))?;
    Ok((Says(stream), Hears(hears)))
}

impl Says {
    /// A text said.
    pub fn text(&mut self, words: &str) -> io::Result<()> {
        self.frame(TEXT, words.as_bytes())
    }

    fn frame(&mut self, kind: u8, body: &[u8]) -> io::Result<()> {
        let mut out = Vec::with_capacity(body.len() + 14);
        out.push(0x80 | kind);
        match (u8::try_from(body.len()), u16::try_from(body.len())) {
            (Ok(short), _) if short < 126 => out.push(0x80 | short),
            (_, Ok(middle)) => {
                out.push(0x80 | 0x7e);
                out.extend(middle.to_be_bytes());
            }
            _ => {
                out.push(0x80 | 0x7f);
                out.extend(u64::try_from(body.len()).unwrap_or(u64::MAX).to_be_bytes());
            }
        }
        // A client's words are always masked. The mask is there for machines in between, and here there are none.
        let mask = [0x6e, 0x65, 0x75, 0x65];
        out.extend(mask);
        out.extend(body.iter().zip(mask.iter().cycle()).map(|(b, m)| b ^ m));
        self.0.write_all(&out).map_err(|why| silent(why, DIAL))
    }

    /// The connection ended, both ways: whoever reads it hears so at once.
    pub fn end(&self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

impl Hears {
    /// The next text, however many pieces it came in; none once the browser has gone. `pongs` answers what it asks between.
    pub fn next(&mut self, pongs: &Mutex<Says>) -> io::Result<Option<String>> {
        let mut whole: Vec<u8> = Vec::new();
        loop {
            let mut head = [0; 2];
            match self.0.read_exact(&mut head) {
                Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
                read => read?,
            }
            let [first, second] = head;
            let size = match second & 0x7f {
                126 => u64::from(u16::from_be_bytes(self.bytes()?)),
                127 => u64::from_be_bytes(self.bytes()?),
                short => u64::from(short),
            };
            let size = usize::try_from(size).ok().filter(|size| *size <= MAX.saturating_sub(whole.len()));
            let size = size.ok_or_else(|| odd("the browser said more than is heard at once"))?;
            let mask: Option<[u8; 4]> = if second & 0x80 == 0 { None } else { Some(self.bytes()?) };
            let mut body = Vec::new();
            (&mut self.0).take(size as u64).read_to_end(&mut body)?;
            if body.len() < size {
                return Ok(None);
            }
            if let Some(mask) = mask {
                body.iter_mut().zip(mask.iter().cycle()).for_each(|(b, m)| *b ^= m);
            }
            match first & 0x0f {
                CLOSE => return Ok(None),
                PING => pongs.lock().unwrap_or_else(PoisonError::into_inner).frame(PONG, &body)?,
                PONG => {}
                _ => {
                    whole.append(&mut body);
                    if first & 0x80 != 0 {
                        return String::from_utf8(whole).map(Some).map_err(|_| odd("the browser's words are not text"));
                    }
                }
            }
        }
    }

    fn bytes<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut out = [0; N];
        self.0.read_exact(&mut out)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::thread;
    use std::time::Duration;

    use super::{asked, connect, silent};

    /// A browser that answers the first words, then sends `says` and gives back what it was told.
    fn browser(answer: &'static str, says: Vec<u8>, told: usize) -> (u16, thread::JoinHandle<Vec<u8>>) {
        let door = TcpListener::bind(("127.0.0.1", 0)).expect("a door");
        let port = door.local_addr().expect("its place").port();
        let does = thread::spawn(move || {
            let (mut s, _) = door.accept().expect("a guest");
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                let mut one = [0];
                s.read_exact(&mut one).expect("the first words");
                head.extend(one);
            }
            assert!(!String::from_utf8_lossy(&head).contains("Origin"), "a browser refuses a page's");
            let head = String::from_utf8_lossy(&head).into_owned();
            let key = head.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).expect("its key");
            let answer = if answer == YES { crate::ws::accepts(key) } else { answer.to_string() };
            s.write_all(answer.as_bytes()).expect("answered");
            s.write_all(&says).expect("said");
            let mut told_it = vec![0; told];
            s.read_exact(&mut told_it).expect("told_it");
            told_it
        });
        (port, does)
    }

    /// Taken, with the proof that this very asking was read.
    const YES: &str = "yes";

    #[test]
    fn a_text_in_pieces_is_put_together_and_a_ping_between_them_answered() {
        let long = "b".repeat(70_000);
        let mut says = vec![0x01, 2, b'H', b'e', 0x89, 1, b'?', 0x80, 126, 0, 3, b'l', b'l', b'o'];
        says.extend([0x81, 127]);
        says.extend((long.len() as u64).to_be_bytes());
        says.extend(long.as_bytes());
        says.extend([0x88, 0]);
        let (port, does) = browser(YES, says, 7 + 6 + 2);
        let (to, mut from) = connect(port, "/devtools/browser/x").expect("connected");
        let to = std::sync::Mutex::new(to);
        assert_eq!(from.next(&to).expect("read").as_deref(), Some("Hello"));
        assert_eq!(from.next(&to).expect("read"), Some(long));
        assert_eq!(from.next(&to).expect("read"), None, "it said goodbye");
        to.lock().expect("held by nobody").text("hi").expect("said");
        let told_it = does.join().expect("the browser");
        let plain = |at: usize| -> Vec<u8> {
            told_it[at..at + 4].iter().cycle().zip(&told_it[at + 4..]).map(|(m, b)| m ^ b).collect()
        };
        assert_eq!((told_it[0], told_it[1], plain(2)[0]), (0x8a, 0x81, b'?'), "the pong");
        assert_eq!((told_it[7], told_it[8], &plain(9)[..2]), (0x81, 0x82, &b"hi"[..]));
    }

    #[test]
    fn one_that_refuses_or_breaks_off_is_said() {
        for no in [
            "HTTP/1.1 403 Forbidden\r\n\r\n",
            // One that takes whatever is asked, and one whose proof is of another's asking: neither is a browser.
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\n\r\n",
            "HTTP/1.1 101 Switching Protocols\r\nSec-WebSocket-Accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n",
        ] {
            let (port, does) = browser(no, Vec::new(), 0);
            assert!(connect(port, "/x").is_err(), "{no}");
            does.join().expect("the browser");
        }
        assert!(connect(9, "/a b").is_err(), "no address of a browser's");
        let (port, does) = browser(YES, vec![0x81, 9, b'c', b'u', b't'], 0);
        let (to, mut from) = connect(port, "/x").expect("connected");
        does.join().expect("the browser");
        assert_eq!(from.next(&std::sync::Mutex::new(to)).expect("read"), None);
    }

    /// One that takes the connection and says nothing: what is said of it is the app's own words, on every system.
    #[test]
    fn one_that_says_nothing_is_said_in_words() {
        let door = TcpListener::bind(("127.0.0.1", 0)).expect("a door");
        let port = door.local_addr().expect("its place").port();
        let why = asked(port, "/x", Duration::from_millis(50)).err().expect("nobody answered");
        assert_eq!(silent(why, Duration::from_secs(10)).to_string(), "The browser did not answer in 10 seconds.");
        let other = std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "nobody listens there");
        assert_eq!(silent(other, Duration::from_secs(10)).to_string(), "nobody listens there");
    }
}
