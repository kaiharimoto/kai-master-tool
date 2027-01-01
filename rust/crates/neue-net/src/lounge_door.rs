//! The Lounge's door on the person's own computer (`LoungeServer.kt`, `docs/LOUNGE.md`): a small web server on 127.0.0.1, to
//! which Cloudflare's tunnel carries the Lounge's address. It hands a friend's browser the page, lets them in with the
//! passcode, and carries the Lounge over a WebSocket ([`ws`](super::ws)). Cards and their pictures come from here too, so the
//! page asks nothing of anyone but this computer.
//!
//! What it checks: the passcode (wrong tries wait longer each time by address, thirty a minute from everyone together, two
//! checked at once); a session's cookie on everything after; a socket's `Origin` against the address it was opened on; and the
//! size and pace of what is sent. The address a request is counted under is the tunnel's word only from this computer.
//!
//! It is `std::net`'s alone: HTTP/1.1 as browsers and the tunnel write it, a thread a connection and [`MOST`] of them. What a
//! stranger sends is read up to a bound and within a time, or the connection ends, and an answer has a time for the whole of
//! it. A place is kept for whoever has shown the passcode: when the door is full, the stranger there longest goes first, and
//! one address holds [`EACH`] at most.

#![allow(clippy::disallowed_types)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use neue_core::ai::remote::door_throttle::{self, DoorThrottle};
use neue_core::duel::lounge::lounge_auth;
use neue_core::duel::lounge::lounge_gate::{self, LoungeSessions, PasscodeGate};
use neue_core::duel::lounge::lounge_probe;
use neue_core::duel::lounge::lounge_wire::{self, LoungeWire, Rejected};
use neue_core::sync::sha256::hex_text;

use rustix::event::{PollFd, PollFlags, poll};
use rustix::io::Errno;

use crate::{door_relay, handles, ws};

/// Connections held at once: past it a stranger's is let go of for the new one, and the new one when there is no stranger's.
pub const MOST: usize = 256;
/// And no more than this part of what the app may have open: a connection is three of them, and the app has its own files.
const PART: usize = 8;
/// The most of them that are one address's, its strangers and those let in counted apart: a house of friends stands behind one.
pub const EACH: usize = 64;
/// The most of a request's head that is read.
const HEAD: usize = 16 * 1024;
/// How long a head may take to come, from its first byte or from the last answer.
const HEAD_TIME: Duration = Duration::from_secs(15);
/// How long an answer may take to be read, and what is added to it for each second's worth of a body at [`SLOWEST`].
const WRITE_TIME: Duration = Duration::from_secs(30);
/// The slowest a body may be read, in bytes a second.
const SLOWEST: usize = 16 * 1024;
/// `ENTER_MOST`: the most bytes read of a passcode sent.
const ENTER_MOST: usize = 1024;
/// `PINGS`: address checks one address may ask a minute.
const PINGS: u32 = 20;
/// `VERIFYING`: passcodes checked at once.
const VERIFYING: usize = 2;
/// `WAITING`: and checks that may wait their turn.
const WAITING: usize = 8;
/// `COOKIE`.
const COOKIE: &str = "lounge";
/// What a browser's friend is known by, kept for them where Safari takes away whatever a page's script kept (B1474). Through the
/// tunnel its name says that no other site under the same domain may have set it.
const FRIEND: &str = "lounge_me";
const FRIEND_THERE: &str = "__Host-lounge_me";
/// How long, from their last visit, in seconds.
const FRIEND_AGE: i64 = 90 * 24 * 60 * 60;
/// The most of a body that says who one is.
const KEEP_MOST: usize = 128;
/// `/api/me`'s word that the host knows whoever the cookie names.
const KNOWN: &str = "X-Lounge-Known";
/// How long the last knock on the door's own port is waited for.
const KNOCK: Duration = Duration::from_millis(300);

/// `NO_PAGE`: what a build without the page says.
pub const NO_PAGE: &str = "The Lounge's page is not in this build of Neue. The released installers carry it.";

/// What there is of a card's picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Art {
    /// It, as its file.
    Here(Vec<u8>),
    /// There is none.
    None,
    /// It could not be had just now, and may be in as long.
    Later(Duration),
}

/// What stands behind the door, asked from its threads.
pub trait Behind: Send + Sync + 'static {
    /// The passcode's hash (`LoungeAuth.hash`), read each time: it may be changed while the door is open.
    fn passcode(&self) -> Option<String>;
    /// A file of the page's, by its path.
    fn page(&self, path: &str) -> Option<Arc<Vec<u8>>>;
    /// Every card, as JSON, and a word that changes when the cards do.
    fn cards(&self) -> (u64, Arc<Vec<u8>>);
    /// A card's picture, the original or the small one.
    fn art(&self, original: bool, id: i32) -> Art;
    /// Whether whoever goes by this token has been here, and was not let go of.
    fn knows(&self, _token: &str) -> bool {
        false
    }
    /// Said before [`Behind::opened`] where the browser's cookie names one.
    fn came(&self, _guest: u64, _token: &str) {}
    /// A browser let in opened a socket: what it is told with.
    fn opened(&self, guest: u64, says: ws::Says);
    /// It said something, a message of the Lounge's by its text ([`lounge_wire`]). Nothing more is read from it until this comes back.
    fn heard(&self, guest: u64, message: String);
    /// Its socket is gone. The last word on it.
    fn gone(&self, guest: u64);
    /// The time, in milliseconds.
    fn now(&self) -> i64;
    /// `remote`: the port of this device the phone's remote answers on for whoever comes through this door; none while the
    /// person has not let phones through.
    fn remote(&self) -> Option<u16> {
        None
    }
}

/// A page's file as it is sent: its tag, and its gzip, made once for the bytes `of` hashes to.
struct Packed {
    of: u64,
    tag: String,
    gzip: Arc<Vec<u8>>,
}

/// Passcodes checked at once, and those waiting their turn.
#[derive(Default)]
struct Turns {
    checking: usize,
    waiting: usize,
}

/// A connection's place at the door.
struct Place {
    stream: TcpStream,
    /// The address it came from itself; none for this computer's, which the tunnel's are and are nobody's until they ask.
    own: Option<String>,
    /// Whose request it carries now.
    who: Option<String>,
    /// That one has shown the passcode.
    known: bool,
}

impl Place {
    fn is_of(&self, who: &str) -> bool {
        self.who.as_deref().or(self.own.as_deref()) == Some(who)
    }
}

/// The stranger there longest let go of, of those `which` names; whether there was one.
fn lets_go(open: &mut BTreeMap<u64, Place>, which: impl Fn(u64, &Place) -> bool) -> bool {
    let Some(number) = open.iter().find(|(n, p)| !p.known && which(**n, p)).map(|(n, _)| *n) else { return false };
    if let Some(place) = open.remove(&number) {
        let _ = place.stream.shutdown(Shutdown::Both);
    }
    true
}

struct Door {
    behind: Box<dyn Behind>,
    /// Which door this is: *Test the address* knows its own door's answer by it.
    id: String,
    sessions: Mutex<LoungeSessions>,
    gate: Mutex<PasscodeGate>,
    turns: Mutex<Turns>,
    turn: Condvar,
    packed: Mutex<HashMap<String, Packed>>,
    pings: Mutex<HashMap<String, (i64, u32)>>,
    /// Phones on their way to the remote.
    phones: Mutex<DoorThrottle>,
    shut: Arc<AtomicBool>,
    /// By their numbers, and so the longest there first.
    open: Mutex<BTreeMap<u64, Place>>,
    next: AtomicU64,
    /// How many connections it holds at once.
    most: usize,
}

/// The door open: let go of, it shuts, and every connection with it.
pub struct Holds {
    door: Arc<Door>,
    /// The port it answers on.
    pub port: u16,
    /// Where else it does, since it was opened.
    also: Mutex<Option<Also>>,
}

/// The door at one more address. An address may go, as a laptop is carried to another network, and nobody can knock at it then to wake whoever
/// waits there: so it has a bell, and whoever waits hears that too.
struct Also {
    at: Ipv4Addr,
    bell: SocketAddr,
    waits: Option<JoinHandle<()>>,
}

impl Drop for Also {
    fn drop(&mut self) {
        let rung = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).and_then(|ringer| ringer.send_to(&[1], self.bell));
        // The port is free once it has gone, and not a moment before: the Lounge may be opened again at once.
        if let (Ok(_), Some(waits)) = (rung, self.waits.take()) {
            let _ = waits.join();
        }
    }
}

impl Holds {
    /// The same door at `at` too, this computer's address on its network, in place of one it had there before: whoever is in it stays, and
    /// friends there may come.
    ///
    /// # Errors
    ///
    /// Why it could not be, in words.
    pub fn answers_at(&self, at: Ipv4Addr) -> Result<(), String> {
        let mut also = held(&self.also);
        if also.as_ref().is_none_or(|also| also.at != at) {
            *also = None;
            *also = Some(beside(&self.door, at, self.port)?);
        }
        Ok(())
    }
}

fn beside(door: &Arc<Door>, at: Ipv4Addr, port: u16) -> Result<Also, String> {
    let told = |why: io::Error| why.to_string();
    let listener = TcpListener::bind((at, port)).map_err(told)?;
    listener.set_nonblocking(true).map_err(told)?;
    let rung = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).map_err(told)?;
    let bell = rung.local_addr().map_err(told)?;
    let hall = Arc::clone(door);
    let listens = move || {
        loop {
            let mut both = [PollFd::new(&listener, PollFlags::IN), PollFd::new(&rung, PollFlags::IN)];
            match poll(&mut both, None) {
                Err(why) if why != Errno::INTR => return,
                _ if !both[1].revents().is_empty() || hall.shut.load(Ordering::SeqCst) => return,
                _ => {}
            }
            match listener.accept() {
                // On some systems it waits for nothing either, as its door does.
                Ok((stream, _)) if stream.set_nonblocking(false).is_ok() => let_in(&hall, stream),
                Err(why) if why.kind() != io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(50)),
                _ => {}
            }
        }
    };
    let named = thread::Builder::new().name("the Lounge's door".into()).spawn(listens);
    named.map(|waits| Also { at, bell, waits: Some(waits) }).map_err(|why| format!("no thread could be started: {why}"))
}

impl Drop for Holds {
    fn drop(&mut self) {
        self.door.shut.store(true, Ordering::SeqCst);
        // Everyone was told goodbye before this: what is still in the pipe has a moment, and then the sockets end.
        for place in held(&self.door.open).values() {
            let _ = place.stream.shutdown(Shutdown::Read);
        }
        *held(&self.also) = None;
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), KNOCK);
    }
}

/// A lock, whoever died holding it: nothing here is left half done under one.
fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `start(port, lan)`: the door opened on `port` (0: one the system chooses), for this computer and so the tunnel alone, or on
/// every address when `lan`.
///
/// # Errors
///
/// Why it could not be, in words: most often the port is in use.
pub fn open(behind: Box<dyn Behind>, id: &str, port: u16, lan: bool) -> Result<Holds, String> {
    let at = if lan { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST };
    let listener = TcpListener::bind((at, port)).map_err(|why| why.to_string())?;
    let port = listener.local_addr().map_err(|why| why.to_string())?.port();
    let door = Arc::new(Door {
        behind,
        id: id.to_string(),
        sessions: Mutex::default(),
        gate: Mutex::default(),
        turns: Mutex::default(),
        turn: Condvar::new(),
        packed: Mutex::default(),
        pings: Mutex::default(),
        phones: Mutex::default(),
        shut: Arc::default(),
        open: Mutex::default(),
        next: AtomicU64::new(1),
        most: handles::most().map_or(MOST, |all| (all / PART).clamp(1, MOST)),
    });
    let hall = Arc::clone(&door);
    let listens = move || {
        for came in listener.incoming() {
            if hall.shut.load(Ordering::SeqCst) {
                return;
            }
            match came {
                Ok(stream) => let_in(&hall, stream),
                // Out of handles, or a visitor gone before the door was answered: a moment, and the next.
                Err(_) => thread::sleep(Duration::from_millis(50)),
            }
        }
    };
    let named = thread::Builder::new().name("the Lounge's door".into()).spawn(listens);
    named.map_err(|why| format!("no thread could be started: {why}"))?;
    Ok(Holds { door, port, also: Mutex::default() })
}

/// A connection given a thread of its own, and a place: a stranger's, when there is none left.
fn let_in(door: &Arc<Door>, stream: TcpStream) {
    let (Ok(copy), Ok(from)) = (stream.try_clone(), stream.peer_addr()) else { return };
    let from = from.ip().to_string();
    let own = lounge_gate::parse(&from).filter(|ip| !ip.loopback()).map(|_| lounge_gate::counted_as(&from, None));
    let number = door.next.fetch_add(1, Ordering::SeqCst);
    {
        let mut open = held(&door.open);
        if let Some(own) = &own
            && open.values().filter(|p| !p.known && p.is_of(own)).count() >= EACH
        {
            lets_go(&mut open, |_, p| p.is_of(own));
        }
        if open.len() >= door.most && !lets_go(&mut open, |_, _| true) {
            return;
        }
        open.insert(number, Place { stream: copy, own, who: None, known: false });
    }
    let leaves = Leaves(Arc::clone(door), number);
    // A thread that cannot be had lets go of what it was given, its place too.
    let _ = thread::Builder::new().name("a guest of the Lounge".into()).spawn(move || {
        let _ = leaves.0.serve(stream, &from, number);
    });
}

/// A connection's place, given back when it is done with.
struct Leaves(Arc<Door>, u64);

impl Drop for Leaves {
    fn drop(&mut self) {
        held(&self.0.open).remove(&self.1);
    }
}

/// A request's head.
struct Asked {
    method: String,
    path: String,
    query: String,
    headers: Vec<(String, String)>,
}

impl Asked {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }

    /// Whether a header's list of words has one.
    fn says(&self, name: &str, word: &str) -> bool {
        self.header(name).is_some_and(|v| v.split(',').any(|w| plain(w).eq_ignore_ascii_case(word)))
    }

    /// Whether the browser has what goes by `tag` already. One a tunnel packed again on the way is named weakly, `W/` before it.
    fn has(&self, tag: &str) -> bool {
        let asks = self.header("if-none-match");
        asks.is_some_and(|v| v.split(',').map(plain).any(|t| t == "*" || t.strip_prefix("W/").unwrap_or(t) == tag))
    }

    fn cookie(&self, name: &str) -> Option<&str> {
        let pairs = self.headers.iter().filter(|(n, _)| n.eq_ignore_ascii_case("cookie"));
        pairs
            .flat_map(|(_, v)| v.split(';'))
            .find_map(|p| plain(p).split_once('=').filter(|(n, _)| *n == name))
            .map(|(_, v)| v)
    }

    /// The key of an asking for a WebSocket.
    fn socket(&self) -> Option<&str> {
        let is = self.says("upgrade", "websocket") && self.header("sec-websocket-version") == Some("13");
        self.header("sec-websocket-key").filter(|_| is)
    }

    /// Whether it came through the tunnel, which is where the way to the browser is a secure one.
    fn secure(&self) -> bool {
        self.header("x-forwarded-proto") == Some("https")
            || self.header("cf-visitor").is_some_and(|v| v.contains("https"))
    }

    /// Whether it was asked by the page this door handed out.
    fn of_this_page(&self) -> bool {
        let origin = self.header("origin").and_then(|o| o.split_once("://")).map(|(_, rest)| host_of(rest));
        let host = self.header("host").map(host_of);
        matches!((origin, host), (Some(o), Some(h)) if !o.is_empty() && o.eq_ignore_ascii_case(h))
    }

    /// Who the browser says its friend is, by the cookie of [`Door::keeps`].
    fn friend(&self) -> Option<&str> {
        self.cookie(if self.secure() { FRIEND_THERE } else { FRIEND }).filter(|token| is_a_token(token))
    }

    fn length(&self) -> Option<usize> {
        self.header("content-length").map_or(Some(0), |n| n.parse().ok())
    }
}

/// A header's word without the blanks around it.
fn plain(word: &str) -> &str {
    word.trim_matches([' ', '\t'])
}

/// An answer: its status, its headers, and its body.
struct Answer {
    status: u16,
    headers: Vec<(&'static str, String)>,
    body: Arc<Vec<u8>>,
}

impl Answer {
    fn empty(status: u16) -> Self {
        Answer { status, headers: Vec::new(), body: Arc::default() }
    }

    fn words(status: u16, words: &str) -> Self {
        Self::bytes(status, "text/plain; charset=utf-8", Arc::new(words.as_bytes().to_vec()))
    }

    fn bytes(status: u16, kind: &str, body: Arc<Vec<u8>>) -> Self {
        Answer { status, headers: vec![("Content-Type", kind.to_string())], body }
    }

    fn with(mut self, name: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((name, value.into()));
        self
    }

    fn write(&self, to: &TcpStream, goes_on: bool) -> io::Result<()> {
        let until = Instant::now() + time_for(self.body.len());
        let reason = match self.status {
            200 => "OK",
            204 => "No Content",
            304 => "Not Modified",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            405 => "Method Not Allowed",
            413 => "Payload Too Large",
            429 => "Too Many Requests",
            _ => "Service Unavailable",
        };
        let mut head = format!("HTTP/1.1 {} {reason}\r\n", self.status);
        for (name, value) in &self.headers {
            let _ = write!(head, "{name}: {value}\r\n");
        }
        // The page is this door's and nothing else's: no other site frames it, and nothing in it is guessed at.
        head.push_str("X-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\n");
        if !matches!(self.status, 204 | 304) {
            let _ = write!(head, "Content-Length: {}\r\n", self.body.len());
        }
        head.push_str(if goes_on { "Connection: keep-alive\r\n\r\n" } else { "Connection: close\r\n\r\n" });
        send(to, head.as_bytes(), until)?;
        if matches!(self.status, 204 | 304) { Ok(()) } else { send(to, &self.body, until) }
    }
}

/// How long a body so long may take to be read.
fn time_for(length: usize) -> Duration {
    WRITE_TIME + Duration::from_secs(u64::try_from(length / SLOWEST).unwrap_or(u64::MAX))
}

/// All of it written by `until`, however little is read of it at a time.
fn send(mut to: &TcpStream, mut bytes: &[u8], until: Instant) -> io::Result<()> {
    while !bytes.is_empty() {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        // Set on the very handle that writes: one set on a copy is not heard of on Windows.
        to.set_write_timeout(Some(left))?;
        match to.write(&bytes[..bytes.len().min(64 * 1024)]) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => bytes = &bytes[n..],
            Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
            Err(why) => return Err(why),
        }
    }
    Ok(())
}

fn wrong(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// A request's head, read whole within its bound and its time; none at the connection's quiet end.
fn head(from: &mut BufReader<TcpStream>) -> io::Result<Option<Asked>> {
    let begun = Instant::now();
    let mut raw = Vec::new();
    while !raw.ends_with(b"\r\n\r\n") {
        let left = HEAD_TIME.checked_sub(begun.elapsed()).filter(|t| !t.is_zero()).ok_or_else(|| wrong("too slow"))?;
        from.get_ref().set_read_timeout(Some(left))?;
        let mut byte = [0];
        if from.read(&mut byte)? == 0 {
            return if raw.is_empty() { Ok(None) } else { Err(wrong("cut short")) };
        }
        raw.push(byte[0]);
        if raw.len() > HEAD {
            return Err(wrong("too long"));
        }
    }
    let text = std::str::from_utf8(&raw).map_err(|_| wrong("no text"))?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(target), Some(version), None) = (first.next(), first.next(), first.next(), first.next())
    else {
        return Err(wrong("no request"));
    };
    if !version.starts_with("HTTP/1.") || !target.starts_with('/') {
        return Err(wrong("no request of HTTP/1"));
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut headers = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        let (name, value) = line.split_once(':').ok_or_else(|| wrong("no header"))?;
        headers.push((name.to_string(), plain(value).to_string()));
    }
    Ok(Some(Asked { method: method.into(), path: path.into(), query: query.into(), headers }))
}

/// `%41` and `+` as what they stand for; as it is where it stands for nothing.
fn unescaped(text: &str) -> String {
    let mut out = Vec::new();
    let mut rest = text.as_bytes();
    while let Some((&b, after)) = rest.split_first() {
        let hex = after.get(..2).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b, hex) {
            (b'%', Some(byte)) => {
                out.push(byte);
                rest = &after[2..];
            }
            (b'+', _) => {
                out.push(b' ');
                rest = after;
            }
            _ => {
                out.push(b);
                rest = after;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The host an address or a `Host` header names, without its port.
fn host_of(authority: &str) -> &str {
    let authority = authority.rsplit('@').next().unwrap_or_default();
    match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    }
}

/// `gzipOf`: RFC 1952's wrapping of what the workspace's own deflate makes.
pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 255];
    out.extend(miniz_oxide::deflate::compress_to_vec(bytes, 6));
    let mut crc = u32::MAX;
    for b in bytes {
        crc ^= u32::from(*b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    out.extend((!crc).to_le_bytes());
    // The size, as the format has it, is its last 32 bits.
    let [a, b, c, d, ..] = u64::try_from(bytes.len()).unwrap_or(u64::MAX).to_le_bytes();
    out.extend([a, b, c, d]);
    out
}

/// A number nobody can tell beforehand: a duel's seed is made of one, and a member's token. The system's own chance has never
/// been known to fail; the door is not opened without it.
pub fn chance() -> u64 {
    let mut raw = [0; 8];
    let filled = rustls::crypto::aws_lc_rs::default_provider().secure_random.fill(&mut raw);
    assert!(filled.is_ok(), "the system gives no random numbers");
    u64::from_ne_bytes(raw)
}

/// So many bytes nobody can tell beforehand, in hexadecimal.
fn token(bytes: usize) -> Option<String> {
    let mut raw = vec![0; bytes];
    rustls::crypto::aws_lc_rs::default_provider().secure_random.fill(&mut raw).ok()?;
    Some(raw.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    }))
}

fn kind(path: &str) -> (&'static str, bool) {
    match path.rsplit('.').next().unwrap_or_default() {
        "html" => ("text/html; charset=utf-8", true),
        "js" | "mjs" => ("text/javascript; charset=utf-8", true),
        "wasm" => ("application/wasm", true),
        "css" => ("text/css; charset=utf-8", false),
        "json" => ("application/json", true),
        "png" => ("image/png", false),
        "ttf" => ("font/ttf", true),
        _ => ("application/octet-stream", false),
    }
}

impl Door {
    /// A connection's requests, one after another, until it ends or a socket takes it over.
    fn serve(self: &Arc<Self>, stream: TcpStream, from: &str, number: u64) -> io::Result<()> {
        stream.set_nodelay(true)?;
        crate::alive::asked_after(&stream);
        let to = stream.try_clone()?;
        let mut reads = BufReader::new(stream);
        while let Some(asked) = head(&mut reads)? {
            if self.shut.load(Ordering::SeqCst) {
                return Ok(());
            }
            let who = lounge_gate::counted_as(from, asked.header(lounge_gate::HEADER));
            if !self.takes(number, &who, self.signed_in(&asked)) {
                let full = "Too many are here from your address: try again in a moment";
                return Answer::words(429, full).with("Retry-After", "5").write(&to, false);
            }
            if asked.method == "GET" && asked.path == "/ws" {
                return self.socket(&asked, reads, to, number);
            }
            if asked.method == "GET" && asked.path == door_throttle::PATH {
                return self.phone(&asked, &reads, to, (number, &who));
            }
            // A body is read of a passcode alone, and never one of no stated length.
            let body = asked.length().filter(|_| asked.header("transfer-encoding").is_none());
            let goes_on = body == Some(0) && !asked.says("connection", "close");
            let answer = match (asked.method.as_str(), asked.path.as_str()) {
                ("POST", "/api/enter") => match body {
                    Some(n) => {
                        let sent = body_of(&mut reads, n.min(ENTER_MOST + 1))?;
                        self.enter(&asked, &who, &sent)
                    }
                    None => Answer::empty(400),
                },
                ("POST", "/api/keep") => match body {
                    Some(n) if n <= KEEP_MOST => self.keeps(&asked, &body_of(&mut reads, n)?),
                    _ => Answer::empty(400),
                },
                ("GET", _) => self.get(&asked, &who),
                _ => Answer::empty(405),
            };
            answer.write(&to, goes_on)?;
            if !goes_on {
                return Ok(());
            }
            self.waits(number);
        }
        Ok(())
    }

    /// A place taken for a request of `who`'s: a stranger's address over its count lets go of its oldest, and one let in is
    /// refused. False when there is none for it, or its own was given to another meanwhile.
    fn takes(&self, number: u64, who: &str, known: bool) -> bool {
        let mut open = held(&self.open);
        let Some(mine) = open.get_mut(&number) else { return false };
        (mine.who, mine.known) = (Some(who.to_string()), known);
        let theirs = open.values().filter(|p| p.known == known && p.is_of(who)).count();
        theirs <= EACH || !known && lets_go(&mut open, |n, p| n != number && p.is_of(who))
    }

    /// The request is answered: until the next, the place is nobody's of the tunnel's visitors.
    fn waits(&self, number: u64) {
        if let Some(mine) = held(&self.open).get_mut(&number) {
            (mine.who, mine.known) = (None, false);
        }
    }

    fn get(&self, asked: &Asked, who: &str) -> Answer {
        match asked.path.as_str() {
            lounge_probe::PATH => self.ping(asked, who),
            "/api/me" | "/cards.json" if !self.signed_in(asked) => Answer::empty(401),
            "/api/me" => {
                let known = asked.friend().is_some_and(|token| self.behind.knows(token));
                let answer = Answer::empty(204).with("Cache-Control", "no-store");
                if known { answer.with(KNOWN, "1") } else { answer }
            }
            "/cards.json" => {
                let (of, body) = self.behind.cards();
                // Megabytes, and the same from one visit to the next: Kotlin's door sends them whole each time.
                let (tag, gzip) = self.packed("/cards.json", of, &body);
                let answer = if asked.has(&tag) {
                    Answer::empty(304)
                } else {
                    Answer::bytes(200, "application/json", gzip).with("Content-Encoding", "gzip")
                };
                answer.with("Cache-Control", "private, no-cache").with("ETag", tag)
            }
            "/" if self.behind.page("index.html").is_none() => Answer::words(503, NO_PAGE),
            "/" => self.file(asked, "index.html"),
            path => match path.strip_prefix("/art/") {
                Some(name) => self.art(asked, name),
                None => self.file(asked, &unescaped(&path[1..]).replace('\\', "/")),
            },
        }
    }

    // ---- getting in

    fn enter(&self, asked: &Asked, who: &str, sent: &[u8]) -> Answer {
        let too_many = |wait: i64| {
            let seconds = (wait.saturating_add(999) / 1000).max(1);
            Answer::words(429, "Too many wrong passcodes: wait a little and try again")
                .with("Retry-After", seconds.to_string())
        };
        let waits = || held(&self.gate).wait_ms(who, self.behind.now());
        let wait = waits();
        if wait > 0 {
            return too_many(wait);
        }
        let Some(hash) = self.behind.passcode() else {
            return Answer::words(503, "The Lounge has no passcode set");
        };
        if sent.len() > ENTER_MOST {
            return Answer::words(413, "That is too long for a passcode");
        }
        let given = serde_json::from_slice::<serde_json::Value>(sent).ok();
        let given = given.as_ref().and_then(|v| v.get("passcode")).and_then(|v| v.as_str()).unwrap_or_default();
        // A crowd of checks at once: so many wait their turn and no more, and each asks the gate again once it comes, so the
        // wrong ones counted meanwhile stop it before any work is done.
        {
            let mut turns = held(&self.turns);
            if turns.checking >= VERIFYING {
                if turns.waiting >= WAITING {
                    return Answer::words(429, "The door is busy: try again in a moment").with("Retry-After", "5");
                }
                turns.waiting += 1;
                while turns.checking >= VERIFYING {
                    turns = self.turn.wait(turns).unwrap_or_else(PoisonError::into_inner);
                }
                turns.waiting -= 1;
            }
            turns.checking += 1;
        }
        let wait = waits();
        let right = wait <= 0 && lounge_auth::verify(given, &hash);
        held(&self.turns).checking -= 1;
        self.turn.notify_one();
        if wait > 0 {
            return too_many(wait);
        }
        if !right {
            held(&self.gate).failed(who, self.behind.now());
            return Answer::words(403, "That is not the passcode");
        }
        held(&self.gate).passed(who);
        let Some(token) = token(32) else { return Answer::empty(503) };
        held(&self.sessions).add(&session(&token, &hash), self.behind.now());
        // Secure through the tunnel; a visit on the local network is plain, where such a cookie would never come back.
        let secure = if asked.secure() { "; Secure" } else { "" };
        let age = lounge_gate::MAX_AGE_MS / 1000;
        Answer::empty(204)
            .with("Set-Cookie", format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={age}{secure}"))
    }

    /// The token the page was given, back to it as a cookie, for a page of this door's in a browser that gave the passcode.
    fn keeps(&self, asked: &Asked, sent: &[u8]) -> Answer {
        if !self.signed_in(asked) {
            return Answer::empty(401);
        }
        let json = asked.header("content-type").is_some_and(|kind| kind.starts_with("application/json"));
        if !json || !asked.of_this_page() {
            return Answer::empty(403);
        }
        let given = serde_json::from_slice::<serde_json::Value>(sent).ok();
        // It goes into a line of the answer's head, so it is one of ours or none.
        let token = given.as_ref().and_then(|v| v.get("token")).and_then(|v| v.as_str()).filter(|t| is_a_token(t));
        let Some(token) = token else { return Answer::empty(400) };
        let (name, secure) = if asked.secure() { (FRIEND_THERE, "; Secure") } else { (FRIEND, "") };
        Answer::empty(204).with(
            "Set-Cookie",
            format!("{name}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={FRIEND_AGE}{secure}"),
        )
    }

    /// `signedIn`: a session given for the passcode as it is now.
    fn signed_in(&self, asked: &Asked) -> bool {
        let Some(token) = asked.cookie(COOKIE) else { return false };
        self.goes_on(token)
    }

    fn goes_on(&self, token: &str) -> bool {
        let Some(hash) = self.behind.passcode() else { return false };
        held(&self.sessions).has(&session(token, &hash), self.behind.now())
    }

    /// *Test the address*'s answer: the nonce back and which door this is; no passcode asked, and nothing else told.
    fn ping(&self, asked: &Asked, who: &str) -> Answer {
        let minute = self.behind.now().div_euclid(60_000);
        let mut pings = held(&self.pings);
        if pings.len() > 4096 {
            pings.retain(|_, (at, _)| *at == minute);
        }
        let mine = pings.entry(who.to_string()).or_insert((minute, 0));
        *mine = if mine.0 == minute { (minute, mine.1.saturating_add(1)) } else { (minute, 1) };
        let too_many = mine.1 > PINGS;
        drop(pings);
        if too_many {
            return Answer::empty(429);
        }
        let nonce = asked.query.split('&').find_map(|p| p.strip_prefix("n=")).map(unescaped).unwrap_or_default();
        let body = lounge_probe::answer(&nonce, &self.id);
        Answer::bytes(200, "application/json", Arc::new(body.into_bytes())).with("Cache-Control", "no-store")
    }

    // ---- the page, the cards and their pictures

    /// A body's tag and gzip, made once for what it is.
    fn packed(&self, path: &str, of: u64, bytes: &Arc<Vec<u8>>) -> (String, Arc<Vec<u8>>) {
        if let Some(p) = held(&self.packed).get(path).filter(|p| p.of == of) {
            return (p.tag.clone(), Arc::clone(&p.gzip));
        }
        let tag = format!("\"{}\"", &neue_core::sync::sha256::hex(bytes)[..24]);
        let gzip = Arc::new(gzip(bytes));
        held(&self.packed).insert(path.to_string(), Packed { of, tag: tag.clone(), gzip: Arc::clone(&gzip) });
        (tag, gzip)
    }

    fn file(&self, asked: &Asked, path: &str) -> Answer {
        if path.split('/').any(|part| part == ".." || part.is_empty()) {
            return Answer::empty(404);
        }
        let Some(bytes) = self.behind.page(path) else { return Answer::empty(404) };
        let (kind, packs) = kind(path);
        let mut hasher = DefaultHasher::new();
        bytes.hash(&mut hasher);
        // Asked again every time and answered "unchanged" by its tag: a new version's page is never mixed with an old one's
        // files in a friend's browser. The WebAssembly is megabytes, so it goes packed, once.
        let (tag, gzip) = self.packed(path, hasher.finish(), &bytes);
        let same = asked.has(&tag);
        let answer = if same {
            Answer::empty(304)
        } else if packs && asked.header("accept-encoding").is_some_and(|v| v.contains("gzip")) {
            Answer::bytes(200, kind, gzip).with("Content-Encoding", "gzip")
        } else {
            Answer::bytes(200, kind, bytes)
        };
        answer.with("Cache-Control", "no-cache").with("ETag", tag).with("Vary", "Accept-Encoding")
    }

    fn art(&self, asked: &Asked, name: &str) -> Answer {
        if !self.signed_in(asked) {
            return Answer::empty(401);
        }
        let wanted = name.split_once('/').and_then(|(size, file)| {
            let id = file.strip_suffix(".jpg")?.parse::<i32>().ok().filter(|id| *id > 0)?;
            Some((size == "f", id))
        });
        let picture = match wanted.map_or(Art::None, |(original, id)| self.behind.art(original, id)) {
            Art::Here(picture) => picture,
            Art::None => return Answer::empty(404),
            Art::Later(wait) => {
                let seconds = wait.as_millis().div_ceil(1000).max(1);
                return Answer::empty(503).with("Retry-After", seconds.to_string());
            }
        };
        Answer::bytes(200, "image/jpeg", Arc::new(picture)).with("Cache-Control", "private, max-age=604800, immutable")
    }

    // ---- the socket

    /// `/ws`: the Lounge itself, for a browser that gave the passcode and opened it from this very page.
    fn socket(
        self: &Arc<Self>,
        asked: &Asked,
        reads: BufReader<TcpStream>,
        to: TcpStream,
        number: u64,
    ) -> io::Result<()> {
        let Some(key) = asked.socket() else {
            return Answer::empty(400).write(&to, false);
        };
        send(&to, ws::accepts(key).as_bytes(), Instant::now() + WRITE_TIME)?;
        let token = asked.cookie(COOKIE).unwrap_or_default().to_string();
        let same = asked.of_this_page();
        if !same || !self.goes_on(&token) {
            // A page that asks for the passcode itself needs the code alone. One of before knows no more than the door says: in
            // the week an app of Rust stands where Kotlin's did, every page still open is one.
            if same && !asked.query.split('&').any(|word| word == lounge_auth::ASKS) {
                let away = LoungeWire::Rejected(Rejected { reason: lounge_auth::RELOAD.into() });
                if let Ok(words) = lounge_wire::encode(&away) {
                    ws::tell(&to, &words)?;
                }
            }
            return ws::refuse(&to, ws::AGAINST, "Enter the passcode first");
        }
        let (door, mine) = (Arc::clone(self), token.clone());
        let says = ws::says(to, Box::new(move || door.goes_on(&mine)))?;
        if let Some(friend) = asked.friend() {
            self.behind.came(number, friend);
        }
        self.behind.opened(number, says.clone());
        ws::hears(reads, &says, &self.shut, || self.goes_on(&token), |text| self.behind.heard(number, text));
        self.behind.gone(number);
        says.close();
        Ok(())
    }
}

impl Door {
    /// `/remote`: a phone's bytes carried to the desk's remote on this device and back. The phone and the desk prove
    /// themselves to each other inside, end to end, so nothing of it is read here: no passcode, no cookie, never a page's.
    fn phone(
        &self,
        asked: &Asked,
        reads: &BufReader<TcpStream>,
        to: TcpStream,
        (number, who): (u64, &str),
    ) -> io::Result<()> {
        struct Released<'a>(&'a Door, &'a str);
        impl Drop for Released<'_> {
            fn drop(&mut self) {
                held(&self.0.phones).release(self.1);
            }
        }
        let Some(key) = asked.socket() else { return Answer::empty(400).write(&to, false) };
        send(&to, ws::accepts(key).as_bytes(), Instant::now() + WRITE_TIME)?;
        let Some(port) = self.behind.remote() else { return ws::refuse(&to, ws::AGAINST, "Not open") };
        if asked.header("origin").is_some() {
            return ws::refuse(&to, ws::AGAINST, "Not for a page");
        }
        if let Some(why) = held(&self.phones).admit(who, self.behind.now()) {
            return ws::refuse(&to, ws::LATER, why);
        }
        let _released = Released(self, who);
        // One let in keeps its place: they are counted, and few.
        if !self.takes(number, who, true) {
            return Ok(());
        }
        to.set_write_timeout(None)?;
        to.set_read_timeout(None)?;
        door_relay::carry(to, reads.buffer().to_vec(), port, &self.shut)
    }
}

/// What is kept of a cookie: its hash with the passcode it was given for, so a new passcode asks everyone for it again.
fn session(token: &str, passcode: &str) -> String {
    hex_text(&format!("{token}\n{passcode}"))
}

/// Whether it is written as the Lounge writes the tokens it gives: two numbers of 63 bits, in digits and small letters.
fn is_a_token(text: &str) -> bool {
    (2..=26).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
}

/// So many bytes of a body, within a head's time.
fn body_of(from: &mut BufReader<TcpStream>, length: usize) -> io::Result<Vec<u8>> {
    let begun = Instant::now();
    let mut body = vec![0; length];
    let mut have = 0;
    while have < length {
        let left = HEAD_TIME.checked_sub(begun.elapsed()).filter(|t| !t.is_zero()).ok_or_else(|| wrong("too slow"))?;
        from.get_ref().set_read_timeout(Some(left))?;
        match from.read(&mut body[have..])? {
            0 => return Err(wrong("cut short")),
            n => have += n,
        }
    }
    Ok(body)
}

#[cfg(test)]
mod tests;
