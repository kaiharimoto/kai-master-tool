//! The study's browser spoken to over the Chrome `DevTools` Protocol (`ChromeSurface.Inbox`): its own socket on this computer, a
//! command sent and its answer waited for, and the page's events heard while somebody listens. RFC 6455 as a client speaks it,
//! text alone. A browser that says nothing is a fault after a time, never a wait without end; one that says too much, or what
//! cannot be read, is let go of.

#![allow(clippy::disallowed_types)]

use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::course::web_surface::Fault;
use serde_json::{Value, json};

use crate::identity::base64;
use crate::ws::accepts;

/// How long the socket has to open, and a message to go out.
const OPENS: Duration = Duration::from_secs(10);
/// The most one message may hold: a replay's body is a few megabytes and a page's picture fewer.
const MOST: usize = 256 * 1024 * 1024;
/// The most the answer to the handshake may.
const HEAD: u64 = 16 * 1024;
/// How often a wait looks whether it is still wanted.
const LOOK: Duration = Duration::from_millis(50);

const MORE: u8 = 0;
const TEXT: u8 = 1;
const CLOSE: u8 = 8;
const ASKS: u8 = 9;
const ANSWERS: u8 = 10;

/// Whether whoever waits wants no more of it.
pub type Stops = Arc<dyn Fn() -> bool + Send + Sync>;

/// Hears a page's event: its name, and what it says.
type Hears = Box<dyn FnMut(&str, &Value) + Send>;

/// A number of the moment, for a mask and a handshake's key, which are there to be told apart and are no secret.
fn moments() -> [u8; 8] {
    std::hash::RandomState::new().build_hasher().finish().to_ne_bytes()
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the thread that reads the socket and the ones that ask share.
#[derive(Default)]
struct Inbox {
    waiting: Mutex<HashMap<i64, SyncSender<Result<Value, String>>>>,
    closed: AtomicBool,
    hears: Mutex<Option<Hears>>,
}

impl Inbox {
    fn heard(&self, text: &[u8]) {
        let Ok(mut message) = serde_json::from_slice::<Value>(text) else { return };
        if let Some(id) = message.get("id").and_then(Value::as_i64) {
            if let Some(waits) = held(&self.waiting).remove(&id) {
                let _ = waits.try_send(Ok(message));
            }
        } else if let Some(method) = message.get("method").and_then(Value::as_str).map(str::to_string) {
            let says = message.get_mut("params").map(Value::take).unwrap_or_default();
            if let Some(hears) = held(&self.hears).as_mut() {
                hears(&method, &says);
            }
        }
    }

    /// Nothing more comes: whoever waits is told why.
    fn ends(&self, why: &str) {
        self.closed.store(true, Ordering::SeqCst);
        for (_, waits) in held(&self.waiting).drain() {
            let _ = waits.try_send(Err(why.to_string()));
        }
    }
}

/// The browser's socket.
pub(crate) struct DevTools {
    stream: Arc<Mutex<TcpStream>>,
    inbox: Arc<Inbox>,
    ids: AtomicI64,
    stops: Stops,
}

/// A frame as a client writes it: whole, and masked.
fn frame(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![0x80 | kind];
    match (u8::try_from(body.len()), u16::try_from(body.len())) {
        (Ok(n), _) if n < 126 => out.push(0x80 | n),
        (_, Ok(n)) => {
            out.push(0x80 | 0x7e);
            out.extend(n.to_be_bytes());
        }
        _ => {
            out.push(0x80 | 0x7f);
            out.extend(u64::try_from(body.len()).unwrap_or(u64::MAX).to_be_bytes());
        }
    }
    let [a, b, c, d, ..] = moments();
    let mask = [a, b, c, d];
    out.extend(mask);
    out.extend(body.iter().zip(mask.iter().cycle()).map(|(byte, with)| byte ^ with));
    out
}

fn bad(why: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.to_string())
}

/// One frame read: whether it is the last of its message, its kind and what it holds, `room` bytes at most.
fn read_frame(from: &mut impl Read, room: usize) -> io::Result<(bool, u8, Vec<u8>)> {
    let mut head = [0; 2];
    from.read_exact(&mut head)?;
    let [first, second] = head;
    if first & 0x70 != 0 || second & 0x80 != 0 {
        return Err(bad("The browser spoke another protocol."));
    }
    let long = match second {
        126 => {
            let mut two = [0; 2];
            from.read_exact(&mut two)?;
            u64::from(u16::from_be_bytes(two))
        }
        127 => {
            let mut eight = [0; 8];
            from.read_exact(&mut eight)?;
            u64::from_be_bytes(eight)
        }
        n => u64::from(n),
    };
    if usize::try_from(long).map_or(true, |long| long > room) {
        return Err(bad("The browser said more than this app reads."));
    }
    // Room is made as it comes, not as it is promised.
    let mut body = Vec::new();
    from.take(long).read_to_end(&mut body)?;
    if u64::try_from(body.len()).ok() != Some(long) {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok((first & 0x80 != 0, first & 0x0f, body))
}

/// Everything the browser says, until it says no more; why it ended.
fn reads(from: &mut impl Read, to: &Mutex<TcpStream>, inbox: &Inbox) -> String {
    let mut message = Vec::new();
    let mut open = false;
    loop {
        match read_frame(from, MOST - message.len()) {
            Ok((_, CLOSE, _)) => return "The browser closed.".into(),
            Ok((_, ASKS, body)) => {
                if held(to).write_all(&frame(ANSWERS, &body)).is_err() {
                    return "The browser closed.".into();
                }
            }
            Ok((_, ANSWERS, _)) => {}
            Ok((last, kind, body)) if (kind == TEXT && !open) || (kind == MORE && open) => {
                message.extend(body);
                open = !last;
                if last {
                    inbox.heard(&std::mem::take(&mut message));
                }
            }
            Ok(_) => return "The browser spoke another protocol.".into(),
            Err(why) if why.kind() == io::ErrorKind::InvalidData => return why.to_string(),
            Err(_) => return "The browser closed.".into(),
        }
    }
}

/// The socket opened at `path` of the browser listening on `port` of this computer.
fn shakes(port: u16, path: &str) -> io::Result<BufReader<TcpStream>> {
    if !path.starts_with('/') || path.bytes().any(|b| !(0x21..0x7f).contains(&b)) {
        return Err(bad("the browser named no socket"));
    }
    let mut stream = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, port)), OPENS)?;
    stream.set_nodelay(true)?;
    stream.set_write_timeout(Some(OPENS))?;
    stream.set_read_timeout(Some(OPENS))?;
    let key = base64(&[moments(), moments()].concat());
    stream.write_all(
        format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        )
        .as_bytes(),
    )?;
    let mut from = BufReader::new(stream);
    let mut head = Vec::new();
    while !head.ends_with(b"\r\n\r\n") {
        let room = HEAD.saturating_sub(u64::try_from(head.len()).unwrap_or(HEAD));
        if from.by_ref().take(room).read_until(b'\n', &mut head)? == 0 {
            return Err(bad("the browser's answer was cut off"));
        }
    }
    let head = String::from_utf8_lossy(&head).into_owned();
    let proof = accepts(&key);
    let proof = proof.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Accept: ")).unwrap_or_default();
    let said = head.lines().filter_map(|l| l.split_once(':'));
    let said = said.filter(|(name, _)| name.eq_ignore_ascii_case("Sec-WebSocket-Accept")).map(|(_, value)| value);
    if !head.starts_with("HTTP/1.1 101") || !said.into_iter().any(|value| value.trim_ascii() == proof) {
        return Err(bad("what answered there is no browser"));
    }
    from.get_ref().set_read_timeout(None)?;
    Ok(from)
}

impl DevTools {
    /// The browser's socket, at the port and the path it wrote down as it started.
    pub(crate) fn open(port: u16, path: &str, stops: Stops) -> Result<Self, Fault> {
        let failed = |why: io::Error| Fault::Said(format!("The browser could not be reached: {why}"));
        let mut from = shakes(port, path).map_err(failed)?;
        let stream = Arc::new(Mutex::new(from.get_ref().try_clone().map_err(failed)?));
        let inbox = Arc::new(Inbox::default());
        let (to, tells) = (Arc::clone(&stream), Arc::clone(&inbox));
        let listens = move || {
            let why = reads(&mut from, &to, &tells);
            tells.ends(&why);
            let _ = from.get_ref().shutdown(Shutdown::Both);
        };
        let name = "the study's browser".to_string();
        if let Err(why) = thread::Builder::new().name(name).spawn(listens) {
            let _ = held(&stream).shutdown(Shutdown::Both);
            return Err(failed(why));
        }
        Ok(DevTools { stream, inbox, ids: AtomicI64::new(0), stops })
    }

    /// Whether nothing more comes of it.
    pub(crate) fn closed(&self) -> bool {
        self.inbox.closed.load(Ordering::SeqCst)
    }

    /// Whether whoever asked wants no more of it.
    pub(crate) fn stopped(&self) -> bool {
        (self.stops)()
    }

    /// The page's events told to `hears` from now on, or to nobody.
    pub(crate) fn listen(&self, hears: Option<Hears>) {
        *held(&self.inbox.hears) = hears;
    }

    /// `method` sent, to the page of `session` or to the browser itself, and its answer waited for.
    pub(crate) fn send(
        &self,
        method: &str,
        params: &Value,
        session: Option<&str>,
        within: Duration,
    ) -> Result<Value, Fault> {
        if self.closed() {
            return Err(Fault::Said("The browser was closed.".into()));
        }
        let id = self.ids.fetch_add(1, Ordering::SeqCst) + 1;
        let mut message = json!({ "id": id, "method": method, "params": params });
        if let (Some(session), Some(message)) = (session, message.as_object_mut()) {
            message.insert("sessionId".into(), session.into());
        }
        let (tells, answer) = sync_channel(1);
        held(&self.inbox.waiting).insert(id, tells);
        let sent = held(&self.stream).write_all(&frame(TEXT, message.to_string().as_bytes()));
        let reply = match sent {
            Err(why) => Err(Fault::Said(format!("The browser was closed: {why}"))),
            Ok(()) if self.closed() && answer.try_recv().is_err() => Err(Fault::Said("The browser was closed.".into())),
            Ok(()) => self.wait(&answer, within, || {
                let seconds = within.as_secs();
                format!("The browser did not answer ({method}) in {seconds} seconds.")
            }),
        };
        held(&self.inbox.waiting).remove(&id);
        let mut reply = reply?.map_err(Fault::Said)?;
        if let Some(error) = reply.get("error").filter(|error| !error.is_null()) {
            let why = error.get("message").and_then(Value::as_str).map_or_else(|| error.to_string(), str::to_string);
            return Err(Fault::Said(format!("{method}: {why}")));
        }
        Ok(reply.get_mut("result").map(Value::take).unwrap_or_default())
    }

    /// What `from` brings within `within`, or what `late` says; stopped at once when nobody wants it.
    pub(crate) fn wait<T>(
        &self,
        from: &Receiver<T>,
        within: Duration,
        late: impl FnOnce() -> String,
    ) -> Result<T, Fault> {
        let until = Instant::now() + within;
        loop {
            if self.stopped() {
                return Err(Fault::Stopped);
            }
            let left = until.saturating_duration_since(Instant::now());
            match from.recv_timeout(left.min(LOOK)) {
                Ok(got) => return Ok(got),
                Err(RecvTimeoutError::Timeout) if !left.is_zero() => {}
                Err(RecvTimeoutError::Timeout) => return Err(Fault::Said(late())),
                Err(RecvTimeoutError::Disconnected) => return Err(Fault::Said("The browser closed.".into())),
            }
        }
    }

    /// Asked to close itself. Its answer is not waited for.
    pub(crate) fn bid_close(&self) {
        let id = self.ids.fetch_add(1, Ordering::SeqCst) + 1;
        let message = json!({ "id": id, "method": "Browser.close" }).to_string();
        let _ = held(&self.stream).write_all(&frame(TEXT, message.as_bytes()));
    }

    /// The socket let go of.
    pub(crate) fn shut(&self) {
        let _ = held(&self.stream).shutdown(Shutdown::Both);
        self.inbox.ends("The browser closed.");
    }
}

#[cfg(test)]
mod tests;
