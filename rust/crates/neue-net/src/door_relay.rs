//! `DoorRelay.kt`: the phone's way to its desk through the Lounge's door: a WebSocket to the door's `/remote`, which carries
//! the remote's own handshake inside as frames of bytes. Nothing here decides anything: the pins do, and the desk.
//!
//! Kotlin offers the socket to Android's TLS on a loopback port, since that takes a real socket; here the handshake goes over
//! the frames themselves, and no port is opened that another app could take.
//!
//! And the desk's end of it ([`carry`]): what the Lounge's door does with a phone that came there, once it was let in.
//!
//! The way to the door is `wss`, by the system's own trust; `ws` is for this device alone. No redirect is followed, and
//! nothing of the phone's is sent but the asking.

#![allow(clippy::disallowed_types)] // The phone's one way to the door its desk named.

use std::io::{self, Read, Write};
use std::net::{IpAddr, TcpStream, ToSocketAddrs};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use aws_lc_rs::digest;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection};
use rustls_platform_verifier::BuilderVerifierExt;

use crate::ends::{Carries, Ends};
use crate::first::{self, Of};
use crate::identity;
use crate::line::{Until, WRITE, late, shake};

/// The most of the door's answer that is read before its frames begin.
const HEAD: usize = 16 * 1024;
/// `CHUNK`: the most of the inner handshake's bytes in one frame.
const CHUNK: usize = 16 * 1024;
/// The longest frame heard: the desk's side writes no longer ones.
const LONGEST: u64 = 1024 * 1024;

const CONTINUED: u8 = 0;
const BINARY: u8 = 2;
const CLOSE: u8 = 8;
const PING: u8 = 9;
const PONG: u8 = 10;

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where the door is: `wss://host/path`, or `ws://` on this device.
struct Address {
    secure: bool,
    host: String,
    port: u16,
    path: String,
}

fn address(url: &str) -> Option<Address> {
    let (secure, rest) = match url.split_once("://")? {
        ("wss", rest) => (true, rest),
        ("ws", rest) => (false, rest),
        _ => return None,
    };
    let (authority, path) = rest.split_once('/')?;
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse().ok()?),
        None => (authority, if secure { 443 } else { 80 }),
    };
    let here = host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-');
    let reads = !host.is_empty() && host.chars().all(plain) && path.chars().all(|c| c.is_ascii_graphic());
    (reads && (secure || here)).then(|| Address { secure, host: host.to_string(), port, path: format!("/{path}") })
}

/// TLS to the door itself, under the frames.
struct Secure {
    under: TcpStream,
    tls: Mutex<ClientConnection>,
    /// What TLS has read and nobody has taken: it holds little of it back by itself.
    came: Mutex<Vec<u8>>,
}

/// What `tls` has read put with what `had` holds, and whether nothing more will come. One that only goes away has ended all the
/// same: the handshake inside knows whether it was cut short.
fn taken(tls: &mut ClientConnection, had: &mut Vec<u8>) -> io::Result<bool> {
    let mut chunk = [0; 4096];
    loop {
        match tls.reader().read(&mut chunk) {
            Ok(0) => return Ok(true),
            Ok(n) => had.extend_from_slice(&chunk[..n]),
            Err(why) if why.kind() == io::ErrorKind::WouldBlock => return Ok(false),
            Err(why) if why.kind() == io::ErrorKind::UnexpectedEof => return Ok(true),
            Err(why) => return Err(why),
        }
    }
}

impl Secure {
    fn over(under: TcpStream, config: ClientConfig, name: ServerName<'static>, until: Instant) -> io::Result<Self> {
        let mut tls = ClientConnection::new(Arc::new(config), name).map_err(io::Error::other)?;
        shake(&mut tls, &under, until)?;
        Ok(Self { under, tls: Mutex::new(tls), came: Mutex::default() })
    }
}

impl Carries for Secure {
    fn read(&self, into: &mut [u8], within: Duration) -> io::Result<usize> {
        let until = Instant::now() + within;
        // One thread reads: nobody waits for this while it is held.
        let mut had = held(&self.came);
        loop {
            // What is left of the handshake's own reading, the first time.
            let ended = taken(&mut held(&self.tls), &mut had)?;
            if !had.is_empty() {
                let n = into.len().min(had.len());
                into[..n].copy_from_slice(&had[..n]);
                had.drain(..n);
                return Ok(n);
            }
            if ended {
                return Ok(0);
            }
            // Read without holding it, so that others may write meanwhile.
            let mut chunk = [0; 16 * 1024];
            let n = Until(&self.under, until).read(&mut chunk)?;
            let mut tls = held(&self.tls);
            let mut came = &chunk[..n];
            loop {
                tls.read_tls(&mut came)?;
                tls.process_new_packets().map_err(io::Error::other)?;
                // Taken as it comes: with more than a little of it waiting, no more would be read.
                taken(&mut tls, &mut had)?;
                if came.is_empty() {
                    break;
                }
            }
            while tls.wants_write() {
                tls.write_tls(&mut Until(&self.under, until))?;
            }
        }
    }

    fn write(&self, from: &[u8], within: Duration) -> io::Result<usize> {
        let mut tls = held(&self.tls);
        let n = tls.writer().write(from)?;
        while tls.wants_write() {
            tls.write_tls(&mut Until(&self.under, Instant::now() + within))?;
        }
        Ok(n)
    }

    fn shut(&self) {
        self.under.shut();
    }
}

/// What came and is not yet taken.
#[derive(Default)]
struct Came {
    /// As it came, frames and all.
    raw: Vec<u8>,
    /// Bytes of the handshake inside, out of their frames.
    bytes: Vec<u8>,
    over: bool,
}

/// The frames over the way to the door, as one of its ends.
struct Frames {
    /// The phone's end, whose frames are masked; the door's are not.
    phone: bool,
    under: Box<dyn Carries>,
    came: Mutex<Came>,
    /// One frame at a time.
    writes: Mutex<()>,
}

/// A frame, whole: the phone's is masked, with four of the system's random bytes.
fn frame(phone: bool, kind: u8, body: &[u8]) -> io::Result<Vec<u8>> {
    let mut mask = [0; 4];
    let masked = if phone { 0x80 } else { 0 };
    let mut out = vec![0x80 | kind];
    match (u8::try_from(body.len()), u16::try_from(body.len())) {
        (Ok(n), _) if n < 126 => out.push(masked | n),
        (_, Ok(n)) => {
            out.push(masked + 126);
            out.extend(n.to_be_bytes());
        }
        _ => return Err(io::ErrorKind::InvalidInput.into()),
    }
    if phone {
        identity::random(&mut mask).map_err(io::Error::other)?;
        out.extend(mask);
    }
    out.extend(body.iter().zip(mask.iter().cycle()).map(|(b, m)| b ^ m));
    Ok(out)
}

/// The first frame of `raw`, when it is whole: its kind, where its body begins and where it ends. An error when it is none,
/// or not masked as `phone`'s is, or masked as nobody else's may be.
fn first(phone: bool, raw: &[u8]) -> io::Result<Option<(u8, usize, usize)>> {
    let wrong = || io::Error::from(io::ErrorKind::InvalidData);
    let [one, two, ..] = *raw else { return Ok(None) };
    // Nothing was agreed that would use the other bits.
    if one & 0x70 != 0 || (two & 0x80 != 0) != phone {
        return Err(wrong());
    }
    let (at, long) = match two & 0x7f {
        126 => match raw.get(2..4) {
            Some(n) => (4, n.iter().fold(0, |n, b| n << 8 | u64::from(*b))),
            None => return Ok(None),
        },
        127 => match raw.get(2..10) {
            Some(n) => (10, n.iter().fold(0, |n, b| n << 8 | u64::from(*b))),
            None => return Ok(None),
        },
        n => (2, u64::from(n)),
    };
    let kind = one & 0x0f;
    if long > if kind >= CLOSE { 125 } else { LONGEST } {
        return Err(wrong());
    }
    let at = if phone { at + 4 } else { at };
    let end = at + usize::try_from(long).map_err(|_| wrong())?;
    Ok((raw.len() >= end).then_some((kind, at, end)))
}

impl Frames {
    fn put(&self, kind: u8, body: &[u8], within: Duration) -> io::Result<()> {
        let frame = frame(self.phone, kind, body)?;
        let _one = held(&self.writes);
        Until(&*self.under, Instant::now() + within).write_all(&frame)
    }

    /// Every whole frame of what came, out of it; what each asks for is answered.
    fn open(&self, came: &mut Came) -> io::Result<()> {
        // What comes from a phone is masked, and what comes from the door is not.
        while let Some((kind, at, end)) = first(!self.phone, &came.raw)? {
            let mask = if self.phone { [0; 4] } else { [1, 2, 3, 4].map(|n| came.raw[at + n - 5]) };
            let frame = came.raw.drain(..end).skip(at);
            let body: Vec<u8> = frame.zip(mask.iter().cycle()).map(|(b, m)| b ^ m).collect();
            match kind {
                // A message in several frames is the same bytes one after another.
                BINARY | CONTINUED => came.bytes.extend(body),
                // Given the time every other write has, however little the reader has left (B1630): one cut off in its middle
                // would leave the next frame unread. One who asks and does not listen for so long is gone, and that is no
                // reading that ran out of time, which is only begun again.
                PING => self
                    .put(PONG, &body, WRITE)
                    .map_err(|why| if late(&why) { io::ErrorKind::BrokenPipe.into() } else { why })?,
                PONG => {}
                CLOSE => {
                    // Whatever is said after a goodbye is not looked at.
                    came.raw.clear();
                    came.over = true;
                }
                // Words are no part of a handshake.
                _ => return Err(io::ErrorKind::InvalidData.into()),
            }
        }
        Ok(())
    }
}

impl Carries for Frames {
    fn read(&self, into: &mut [u8], within: Duration) -> io::Result<usize> {
        let until = Instant::now() + within;
        // One thread reads: nobody waits for this while it is held.
        let mut came = held(&self.came);
        loop {
            self.open(&mut came)?;
            if !came.bytes.is_empty() {
                let n = into.len().min(came.bytes.len());
                into[..n].copy_from_slice(&came.bytes[..n]);
                came.bytes.drain(..n);
                return Ok(n);
            }
            if came.over {
                return Ok(0);
            }
            let mut chunk = [0; 16 * 1024];
            let n = Until(&*self.under, until).read(&mut chunk)?;
            came.raw.extend_from_slice(&chunk[..n]);
            came.over = n == 0;
        }
    }

    fn write(&self, from: &[u8], within: Duration) -> io::Result<usize> {
        let n = from.len().min(CHUNK);
        self.put(BINARY, &from[..n], within).map(|()| n)
    }

    fn shut(&self) {
        // 1000: it is done. Said only when nothing else is being written, which may be to somebody who does not listen.
        if let (Ok(_one), Ok(goodbye)) = (self.writes.try_lock(), frame(self.phone, CLOSE, &1000_u16.to_be_bytes())) {
            let _ = Until(&*self.under, Instant::now() + Duration::from_secs(1)).write_all(&goodbye);
        }
        self.under.shut();
    }
}

/// `DoorRelay(url)`: the way to the desk through the door at `url`, open before `until`.
///
/// # Errors
///
/// Why it is not, never with more than the door's own status.
pub(crate) fn open(url: &str, until: Instant) -> Result<Box<dyn Carries>, String> {
    let at = address(url).ok_or("That is no address of a door.")?;
    let under = reach(&at, until).map_err(|why| match why.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => "The door did not answer.".to_string(),
        _ => format!("The door could not be reached: {why}"),
    })?;
    upgrade(&at, under, until)
}

fn reach(at: &Address, until: Instant) -> io::Result<Box<dyn Carries>> {
    let all: Vec<_> = (at.host.as_str(), at.port).to_socket_addrs()?.collect();
    let none = if all.is_empty() { io::ErrorKind::NotFound } else { io::ErrorKind::TimedOut };
    let mut one = |to, wait| TcpStream::connect_timeout(&to, wait);
    let under = first::first(all, until, &mut one, &|why| if crate::line::late(why) { Of::Late } else { Of::No });
    let under = under.map_err(|why| why.unwrap_or_else(|| none.into()))?;
    let _ = under.set_nodelay(true);
    if at.secure { secured(at, under, until) } else { Ok(Box::new(under)) }
}

fn secured(at: &Address, under: TcpStream, until: Instant) -> io::Result<Box<dyn Carries>> {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .and_then(BuilderVerifierExt::with_platform_verifier)
        .map_err(io::Error::other)?
        .with_no_client_auth();
    let name = ServerName::try_from(at.host.clone()).map_err(io::Error::other)?;
    Ok(Box::new(Secure::over(under, config, name, until)?))
}

/// How long neither end may say anything before what carries them ends: longer than the desk lets a phone be silent.
const IDLE: Duration = Duration::from_mins(31);

/// The desk's end (`LoungeServer`'s `/remote`): `phone`, whose asking for a WebSocket was answered with [`proof`], carried to
/// the remote's door end on this device's `port` and back, until either goes. `begun` is what came after its asking. Who may
/// come so is the door's to say, before: a page never (`Origin`), and nobody while the person has not let phones through. Once
/// the door is `shut` nobody is carried on.
///
/// # Errors
///
/// The door end was not there.
pub fn carry(phone: TcpStream, begun: Vec<u8>, port: u16, shut: &Arc<AtomicBool>) -> io::Result<()> {
    let _ = phone.set_nodelay(true);
    let desk = TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))?;
    let _ = desk.set_nodelay(true);
    let ends = |socket| Ends::of(socket, Some(Arc::clone(shut)));
    let (desk, phone) = (ends(desk), ends(phone));
    let came = Mutex::new(Came { raw: begun, ..Came::default() });
    let phone = Arc::new(Frames { phone: false, under: Box::new(phone), came, writes: Mutex::new(()) });
    let (to, from) = (Arc::clone(&phone), desk.clone());
    let back = move || {
        copy(&from, &*to);
        // Whichever goes first ends the other.
        to.shut();
        from.shut();
    };
    let named = std::thread::Builder::new().name("the remote through the door".to_string()).spawn(back)?;
    copy(&*phone, &desk);
    phone.shut();
    desk.shut();
    let _ = named.join();
    Ok(())
}

fn copy(from: &dyn Carries, to: &dyn Carries) {
    let mut chunk = [0; CHUNK];
    while let Ok(n @ 1..) = from.read(&mut chunk, IDLE) {
        if Until(to, Instant::now() + WRITE).write_all(&chunk[..n]).is_err() {
            return;
        }
    }
}

/// The proof a server gives that it read a key (`Sec-WebSocket-Accept`, RFC 6455). It keeps nothing secret.
#[must_use]
pub fn proof(key: &str) -> String {
    let said = format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    identity::base64(digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, said.as_bytes()).as_ref())
}

fn upgrade(at: &Address, under: Box<dyn Carries>, until: Instant) -> Result<Box<dyn Carries>, String> {
    let gone = |_: io::Error| "The door did not answer.".to_string();
    let mut key = [0; 16];
    identity::random(&mut key)?;
    let key = identity::base64(&key);
    // A port is said when it is not the one meant without it.
    let port = if at.port == if at.secure { 443 } else { 80 } { String::new() } else { format!(":{}", at.port) };
    let asks = format!(
        "GET {} HTTP/1.1\r\nHost: {}{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\n\
         Sec-WebSocket-Version: 13\r\nUser-Agent: {}\r\n\r\n",
        at.path,
        at.host,
        crate::USER_AGENT
    );
    Until(&*under, until).write_all(asks.as_bytes()).map_err(gone)?;
    let mut raw = Vec::new();
    let long = loop {
        let mut headers = [httparse::EMPTY_HEADER; 64];
        let mut answer = httparse::Response::new(&mut headers);
        match answer.parse(&raw) {
            Ok(httparse::Status::Complete(long)) => {
                let status = answer.code.unwrap_or_default();
                if status != 101 {
                    return Err(format!("The door refused the remote ({status})."));
                }
                let of =
                    |name: &str| answer.headers.iter().find(|h| h.name.eq_ignore_ascii_case(name)).map(|h| h.value);
                if of("sec-websocket-accept") != Some(proof(&key).as_bytes()) {
                    return Err("What answered is no door of Neue's.".to_string());
                }
                break long;
            }
            Ok(httparse::Status::Partial) if raw.len() < HEAD => {}
            _ => return Err("What answered is no door of Neue's.".to_string()),
        }
        let mut chunk = [0; 4096];
        match Until(&*under, until).read(&mut chunk).map_err(gone)? {
            0 => return Err("The door did not answer.".to_string()),
            n => raw.extend_from_slice(&chunk[..n]),
        }
    };
    // Its first frames may have come with its answer.
    let came = Came { raw: raw.split_off(long), ..Came::default() };
    Ok(Box::new(Frames { phone: true, under, came: Mutex::new(came), writes: Mutex::new(()) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quick::quick;

    #[test]
    fn a_doors_address_is_read_and_nothing_else_is_one() {
        let one = address("wss://made-up.example/remote").expect("one");
        assert_eq!(
            (one.secure, one.host.as_str(), one.port, one.path.as_str()),
            (true, "made-up.example", 443, "/remote")
        );
        let here = address("ws://127.0.0.1:81/remote").expect("one");
        assert_eq!((here.secure, here.port), (false, 81));
        for not in [
            "ws://made-up.example/remote",
            "https://made-up.example/remote",
            "wss://made-up.example",
            "wss:///remote",
            "wss://me@made-up.example/remote",
            "wss://made-up.example/re mote",
            "wss://made-up.example/remote\r\nX: y",
            "wss://made-up.example:port/remote",
            "",
        ] {
            assert!(address(not).is_none(), "{not}");
        }
    }

    #[test]
    fn the_proof_is_the_standards_own() {
        assert_eq!(proof("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn a_frame_is_masked_and_a_servers_is_read_when_it_is_whole() {
        for long in [0, 125, 126, 300, CHUNK] {
            let body = vec![7; long];
            let made = frame(true, BINARY, &body).expect("made");
            let head = if long < 126 { 2 } else { 4 };
            assert_eq!((made[0], made[1] & 0x80, made.len()), (0x82, 0x80, head + 4 + long));
            let mask: Vec<u8> = made[head..head + 4].to_vec();
            assert!(made[head + 4..].iter().zip(mask.iter().cycle()).all(|(b, m)| b ^ m == 7));
        }
        assert_ne!(frame(true, BINARY, b"same").expect("made"), frame(true, BINARY, b"same").expect("made"));
        let whole = [&[0x82, 126, 0, 200][..], &[1; 200]].concat();
        for cut in 0..whole.len() {
            assert!(matches!(first(false, &whole[..cut]), Ok(None)), "{cut}");
        }
        assert_eq!(first(false, &whole).expect("one"), Some((BINARY, 4, 204)));
        // A proxy before the door may join frames into a longer one than either end writes.
        let joined = [&[0x82, 127, 0, 0, 0, 0, 0, 1, 0x11, 0x70][..], &vec![1; 70_000]].concat();
        assert_eq!(first(false, &joined).expect("one"), Some((BINARY, 10, 70_010)));
        for not in [&[0xc2, 0][..], &[0x82, 0x80], &[0x89, 126, 0, 200], &[0x82, 127, 0, 0, 0, 0, 0x7f, 0, 0, 0]] {
            assert!(first(false, not).is_err(), "{not:?}");
        }
        // The door's own end takes a phone's, and never one that is not masked.
        let theirs = frame(true, BINARY, b"abc").expect("made");
        assert_eq!(first(true, &theirs).expect("one"), Some((BINARY, 6, 9)));
        assert!(first(false, &theirs).is_err() && first(true, &frame(false, BINARY, b"abc").expect("made")).is_err());
    }

    /// What is under the frames: what comes, a piece at a time, and what was written.
    #[derive(Default)]
    struct Wire(Mutex<Vec<Vec<u8>>>, Arc<Mutex<Vec<u8>>>);

    impl Carries for Wire {
        fn read(&self, into: &mut [u8], _: Duration) -> io::Result<usize> {
            let mut pieces = held(&self.0);
            if pieces.is_empty() {
                return Ok(0);
            }
            let piece = pieces.remove(0);
            into[..piece.len()].copy_from_slice(&piece);
            Ok(piece.len())
        }

        fn write(&self, from: &[u8], _: Duration) -> io::Result<usize> {
            held(&self.1).extend_from_slice(from);
            Ok(from.len())
        }

        fn shut(&self) {}
    }

    fn frames(phone: bool, pieces: &[&[u8]]) -> (Frames, Arc<Mutex<Vec<u8>>>) {
        let wire = Wire(Mutex::new(pieces.iter().map(|p| p.to_vec()).collect()), Arc::default());
        let wrote = Arc::clone(&wire.1);
        (Frames { phone, under: Box::new(wire), came: Mutex::default(), writes: Mutex::new(()) }, wrote)
    }

    fn all(frames: &Frames) -> io::Result<Vec<u8>> {
        let (mut out, mut two) = (Vec::new(), [0; 2]);
        loop {
            match Carries::read(frames, &mut two, Duration::from_secs(1))? {
                0 => return Ok(out),
                n => out.extend_from_slice(&two[..n]),
            }
        }
    }

    /// The standard's own bytes, as a door or a proxy before it writes them.
    #[test]
    fn a_ping_is_answered_and_a_message_in_pieces_is_one() {
        // A ping, a pong, a message in two frames cut across the reads, and a close with a frame after it.
        let pieces: [&[u8]; 3] =
            [&[0x89, 2, b'h', b'i', 0x8a, 0, 0x02, 3, 1, 2], &[3, 0x80, 1], &[4, 0x88, 2, 0x03, 0xe8, 0x82, 1, 9]];
        let (phone, wrote) = frames(true, &pieces);
        assert_eq!(all(&phone).expect("read"), [1, 2, 3, 4]);
        let pong = std::mem::take(&mut *held(&wrote));
        assert_eq!((&pong[..2], pong.len()), (&[0x8a, 0x82][..], 8));
        assert_eq!([pong[6] ^ pong[2], pong[7] ^ pong[3]], *b"hi");
        phone.shut();
        let close = held(&wrote).clone();
        assert_eq!((&close[..2], [close[6] ^ close[2], close[7] ^ close[3]]), (&[0x88, 0x82][..], [0x03, 0xe8]));
        // The door's own end says the same unmasked.
        let (door, wrote) = frames(false, &[&[0x82, 0x81, 1, 1, 1, 1, 8]]);
        assert_eq!(all(&door).expect("read"), [9]);
        door.shut();
        assert_eq!(*held(&wrote), [0x88, 2, 0x03, 0xe8]);
    }

    /// A way back that is full for so long: who gives it less time is late.
    struct Full(Wire, Duration);

    impl Carries for Full {
        fn read(&self, into: &mut [u8], within: Duration) -> io::Result<usize> {
            self.0.read(into, within)
        }

        fn write(&self, from: &[u8], within: Duration) -> io::Result<usize> {
            if within < self.1 { Err(io::ErrorKind::TimedOut.into()) } else { self.0.write(from, within) }
        }

        fn shut(&self) {}
    }

    /// A ping that comes while the way back is full (B1630): waited for as anything else said on that line, though the one who reads has
    /// a second left; and one that is never taken ends the line, and is not taken for a quiet one.
    #[test]
    fn a_ping_is_answered_though_the_way_back_is_full_for_a_while() {
        let asked = |full| {
            let wire = Wire(Mutex::new(vec![vec![0x89, 0, 0x82, 1, 7]]), Arc::default());
            let wrote = Arc::clone(&wire.1);
            let under = Box::new(Full(wire, Duration::from_secs(full)));
            (Frames { phone: true, under, came: Mutex::default(), writes: Mutex::new(()) }, wrote)
        };
        let (line, wrote) = asked(7);
        assert_eq!(all(&line).expect("goes on"), [7]);
        assert_eq!(held(&wrote)[..2], [0x8a, 0x80]);
        let (line, _) = asked(11);
        assert!(!late(&all(&line).expect_err("nobody listens")));
    }

    #[test]
    fn nothing_is_heard_after_a_goodbye() {
        let after = [0x82, 1, 9];
        assert_eq!(all(&frames(true, &[&[0x82, 1, 7, 0x88, 0], &after]).0).expect("read"), [7]);
    }

    /// What a phone said in one breath with its upgrade is the beginning of its handshake; and whichever end goes, the other hears of it.
    #[test]
    fn a_phone_is_carried_from_its_first_word_until_either_end_goes() {
        for desk_goes in [true, false] {
            let desk = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
            let door = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
            let mut phone = TcpStream::connect(door.local_addr().expect("its address")).expect("there");
            let (came, _) = door.accept().expect("a phone");
            let port = desk.local_addr().expect("its address").port();
            let begun = frame(true, BINARY, b"first").expect("made");
            let (done, over) = std::sync::mpsc::channel();
            std::thread::spawn(move || done.send(carry(came, begun, port, &Arc::default()).is_ok()));
            let (mut desk, _) = desk.accept().expect("carried");
            for end in [&desk, &phone] {
                end.set_read_timeout(Some(Duration::from_secs(20))).expect("a time");
            }
            let mut said = [0; 5];
            desk.read_exact(&mut said).expect("what came with it");
            assert_eq!(&said, b"first");
            phone.write_all(&frame(true, BINARY, b"after").expect("made")).expect("said");
            desk.read_exact(&mut said).expect("what came after");
            assert_eq!(&said, b"after");
            desk.write_all(b"back").expect("said");
            let mut back = [0; 6];
            phone.read_exact(&mut back).expect("the desk's");
            assert_eq!(&back, b"\x82\x04back");
            let (goes, stays) = if desk_goes { (desk, &mut phone) } else { (phone, &mut desk) };
            drop(goes);
            let mut rest = Vec::new();
            stays.read_to_end(&mut rest).expect("its end, and no silence");
            assert!(over.recv_timeout(Duration::from_secs(20)).expect("over"));
        }
    }

    /// The door's first frames may come in one piece with its answer.
    #[test]
    fn what_a_door_says_with_its_answer_is_heard() {
        let door = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
        let port = door.local_addr().expect("its address").port();
        let (answers, asked) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for proves in [true, false] {
                let (mut phone, _) = door.accept().expect("a phone");
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut one = [0];
                    phone.read_exact(&mut one).expect("asked");
                    head.push(one[0]);
                }
                let head = String::from_utf8(head).expect("words");
                let key = head.split("Sec-WebSocket-Key: ").nth(1).and_then(|l| l.lines().next()).expect("a key");
                let proof = if proves { proof(key) } else { proof("another") };
                let mut said = format!("HTTP/1.1 101 Upgraded\r\nSec-WebSocket-Accept: {proof}\r\n\r\n").into_bytes();
                said.extend(b"\x82\x03one");
                phone.write_all(&said).expect("answered");
                answers.send(head).expect("told");
            }
        });
        let go = || {
            let at = address(&format!("ws://127.0.0.1:{port}/remote")).expect("one");
            let under = TcpStream::connect(("127.0.0.1", port)).expect("there");
            upgrade(&at, Box::new(under), Instant::now() + Duration::from_secs(20))
        };
        let first = go().map_err(|why| panic!("{why}")).expect("a door");
        let mut said = [0; 8];
        let n = first.read(&mut said, Duration::from_secs(20)).expect("heard");
        assert_eq!(&said[..n], b"one");
        assert!(go().is_err_and(|why| why.contains("no door of Neue's")));
        let asked: Vec<String> = asked.iter().take(2).collect();
        assert!(asked[0].starts_with(&format!("GET /remote HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n")), "{}", asked[0]);
        let key = |head: &str| head.lines().find(|l| l.starts_with("Sec-WebSocket-Key")).map(str::to_string);
        assert_ne!(key(&asked[0]), key(&asked[1]), "each asks with a key of its own");
    }

    #[test]
    fn what_is_no_part_of_a_handshake_ends_it() {
        for not in [
            &[0x81, 1, b'x'][..],
            &[0x83, 0],
            &[0xc2, 0],
            &[0x82, 0x80, 0, 0, 0, 0],
            &[0x89, 126, 0, 126],
            &[0x88, 126, 0, 126],
        ] {
            assert!(all(&frames(true, &[not]).0).is_err(), "{not:?}");
        }
        assert!(all(&frames(false, &[&[0x82, 1, 9]]).0).is_err(), "a phone's is masked");
        let long = [0x82, 127, 0, 0, 0, 0, 0, 0x10, 0, 1];
        assert!(all(&frames(true, &[&long]).0).is_err(), "never a frame of any length");
    }

    /// A door over TLS, as every one on the internet is: `does` is the door, once it has shaken hands.
    fn secure(
        does: impl FnOnce(rustls::StreamOwned<rustls::ServerConnection, TcpStream>) + Send + 'static,
    ) -> (Secure, std::thread::JoinHandle<()>) {
        let who = |name| Arc::new(identity::Identity::make(name, 0).expect("made"));
        let (door, phone) = (who("A door"), who("A phone"));
        let print = identity::fingerprint(identity::Signs::certificate(&*door));
        let theirs = identity::desk_end(door, Box::new(|_| true), Box::new(|| false)).expect("a door");
        let ours = identity::phone_end(phone, &print).expect("a phone");
        let listens = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
        let at = listens.local_addr().expect("its address");
        let runs = std::thread::spawn(move || {
            let (socket, _) = listens.accept().expect("a phone");
            let tls = rustls::ServerConnection::new(Arc::new(theirs)).expect("an end");
            let mut both = rustls::StreamOwned::new(tls, socket);
            while both.conn.is_handshaking() {
                both.conn.complete_io(&mut both.sock).expect("shaken");
            }
            does(both);
        });
        let under = TcpStream::connect(at).expect("there");
        let until = Instant::now() + Duration::from_secs(10);
        (Secure::over(under, ours, ServerName::from(at.ip()), until).expect("shaken"), runs)
    }

    /// When a wait is given up: nothing here is timed by it. A Mac once took more than five seconds over 200,000 bytes to itself.
    const SOON: Duration = Duration::from_mins(1);

    #[test]
    fn what_the_door_carries_goes_over_its_own_tls_both_ways() {
        let long: Vec<u8> = (0..200_000_u32).map(|n| n as u8).collect();
        let sent = long.clone();
        let (phone, door) = secure(move |mut both| {
            let mut came = vec![0; sent.len()];
            both.read_exact(&mut came).expect("all of it");
            assert_eq!(identity::fingerprint(&came), identity::fingerprint(&sent));
            both.write_all(&came).and_then(|()| both.flush()).expect("said");
            both.conn.send_close_notify();
            both.flush().expect("goodbye");
        });
        Until(&phone, Instant::now() + SOON).write_all(&long).expect("written");
        let mut back = Vec::new();
        let mut chunk = [0; 5000];
        loop {
            match Carries::read(&phone, &mut chunk, SOON).expect("read") {
                0 => break,
                n => back.extend_from_slice(&chunk[..n]),
            }
        }
        assert_eq!(identity::fingerprint(&back), identity::fingerprint(&long));
        door.join().expect("no complaint");
    }

    #[test]
    fn a_door_that_goes_or_says_nothing_or_nonsense_is_known_for_it() {
        crate::quick::quick(Duration::from_secs(1), says_nothing);

        let (phone, door) = secure(|mut both| both.sock.write_all(b"HTTP/1.1 502 Oh\r\n\r\n").expect("said"));
        assert!(Carries::read(&phone, &mut [0; 8], SOON).is_err());
        door.join().expect("no complaint");
    }

    /// How long one that says nothing was waited for, asked for a tenth of a second.
    fn says_nothing() -> Duration {
        let (go, waits) = std::sync::mpsc::channel::<()>();
        let (phone, door) = secure(move |both| {
            waits.recv().expect("told");
            drop(both);
        });
        let began = Instant::now();
        let late = Carries::read(&phone, &mut [0; 8], Duration::from_millis(100)).expect_err("nothing yet");
        let took = began.elapsed();
        assert!(crate::line::late(&late));
        go.send(()).expect("told");
        assert_eq!(Carries::read(&phone, &mut [0; 8], SOON).expect("only gone"), 0);
        door.join().expect("no complaint");
        took
    }

    /// Records of any length, as whoever is before the door cuts them.
    #[test]
    fn records_that_come_unevenly_are_all_read() {
        let (phone, door) = secure(|mut both| {
            for n in 0..40_u8 {
                for long in [16_384, 4, 16_000, 2_000] {
                    both.write_all(&vec![n; long]).and_then(|()| both.flush()).expect("said");
                }
            }
            both.conn.send_close_notify();
            both.flush().expect("goodbye");
        });
        let (mut all, mut chunk) = (0, [0; 9_000]);
        while let n @ 1.. = Carries::read(&phone, &mut chunk, SOON).expect("read") {
            assert_eq!(usize::from(chunk[0]), all / 34_388, "in order");
            all += n;
        }
        assert_eq!(all, 40 * 34_388);
        door.join().expect("no complaint");
    }

    /// One who pings and never listens: whoever is on the other end can go at once, and is not held for it.
    #[test]
    fn one_who_never_listens_holds_nobody() {
        quick(Duration::from_secs(4), || {
            let desk = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
            let port = desk.local_addr().expect("its address").port();
            let door = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
            let mut stranger = TcpStream::connect(door.local_addr().expect("its address")).expect("there");
            let (phone, _) = door.accept().expect("one");
            let carrying = std::thread::spawn(move || carry(phone, Vec::new(), port, &Arc::default()));
            let (its_end, _) = desk.accept().expect("carried");
            stranger.set_write_timeout(Some(Duration::from_millis(500))).expect("a time");
            let pings = frame(true, PING, &[7; 125]).expect("made").repeat(500);
            // Until the way back is full, and nobody reads what is asked for any more.
            while Write::write(&mut stranger, &pings).is_ok() {}
            drop(its_end);
            let began = Instant::now();
            while !carrying.is_finished() {
                if began.elapsed() >= Duration::from_secs(4) {
                    return began.elapsed();
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            let took = began.elapsed();
            assert!(carrying.join().expect("carried").is_ok());
            took
        });
    }

    /// A phone and a desk that say nothing: carried until one goes or the door is shut, and not a moment longer.
    #[test]
    fn those_who_say_nothing_are_let_go_of_with_the_other_and_with_the_door() {
        for door_shuts in [false, true] {
            quick(Duration::from_secs(4), || {
                let desk = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
                let port = desk.local_addr().expect("its address").port();
                let door = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a port");
                let _silent = TcpStream::connect(door.local_addr().expect("its address")).expect("there");
                let (phone, _) = door.accept().expect("one");
                let shut = Arc::new(AtomicBool::new(false));
                let its = Arc::clone(&shut);
                let carrying = std::thread::spawn(move || carry(phone, Vec::new(), port, &its));
                let its_end = desk.accept().expect("carried");
                std::thread::sleep(Duration::from_millis(50));
                assert!(!carrying.is_finished());
                let _stays = if door_shuts {
                    shut.store(true, std::sync::atomic::Ordering::SeqCst);
                    Some(its_end)
                } else {
                    drop(its_end);
                    None
                };
                let began = Instant::now();
                while !carrying.is_finished() {
                    if began.elapsed() >= Duration::from_secs(4) {
                        return began.elapsed();
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
                let took = began.elapsed();
                assert!(carrying.join().expect("carried").is_ok());
                took
            });
        }
    }
}
