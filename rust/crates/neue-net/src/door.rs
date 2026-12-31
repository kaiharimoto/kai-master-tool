//! An HTTP server of this app's own (`AiDesk.startMcp`'s `HttpServer`): the door the command-line apps' tools stand behind on
//! this device, and the one the phone's remote and Claude's at the desk will stand on. It is `std::net`'s alone, beside the
//! one way out and never through it, and it asks nothing of anybody.
//!
//! It knows HTTP and nothing else: who may come in is asked of whoever opened it, before a word of a request's body is read
//! ([`Serves::judge`]), and what it answers is theirs too ([`Serves::answer`]).
//!
//! - **It listens where it is told**, on a port the system gives when none is named, and only while [`Door`] is held.
//! - **Bounded** ([`Bounds`]): a request's head, its body, how long it may take to come, and how many are heard at once.
//!   Time spent on an answer is not bounded: a tool may wait half an hour for the person.
//! - One request a connection, said in every answer, so that nothing waits on one that is done.
//! - **TLS is a seam** ([`Secures`]): what is spoken over a connection is given the connection first.
//! - Nothing here is ever logged, and what goes wrong is said to nobody but whoever asked, by its status alone.

// One of the two files of the workspace that open a socket (`table.rs` is the other): the workspace refuses `std::net`'s
// everywhere else.
#![allow(clippy::disallowed_types)]

use std::io::{self, ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};

/// How much a request may be, and how long it may take to come (`LocalHttp`, for the app's own servers).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    /// The most bytes of its first line and headers.
    pub head: usize,
    /// The most bytes of its body.
    pub body: usize,
    /// How long all of it may take to arrive, and an answer to be taken.
    pub within: Duration,
    /// The most connections at once. One more takes the place of whoever has been there longest without being let in, and
    /// when everybody was, it is told to come back.
    pub at_once: usize,
}

impl Default for Bounds {
    fn default() -> Self {
        Self { head: 64 * 1024, body: 16 * 1024 * 1024, within: Duration::from_secs(30), at_once: 64 }
    }
}

/// The most headers of a request.
const HEADERS: usize = 64;
/// How long the last knock on the door is waited for.
const KNOCK: Duration = Duration::from_millis(300);
/// How much, and for how long, of what was not read is let go by before a connection is closed: closed on it, the answer
/// itself may be lost on the way.
const REST: (usize, Duration) = (1024 * 1024, Duration::from_millis(500));

/// A request before its body.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Head {
    /// `POST`.
    pub method: String,
    /// Where on the server, without what follows a `?`.
    pub path: String,
    /// What follows the `?`, as it is written, when there is one: something only the two ends know may be in it.
    pub query: Option<String>,
    /// Its headers, in their order.
    pub headers: Vec<(String, String)>,
    /// What whoever asked proved to be, where the connection asked it of them ([`Secured::peer`]).
    pub peer: Option<Vec<u8>>,
}

/// Without its headers' values or its query: a token may be one.
impl std::fmt::Debug for Head {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.headers.iter().map(|(name, _)| name.as_str()).collect();
        f.debug_struct("Head")
            .field("method", &self.method)
            .field("path", &self.path)
            .field("headers", &names)
            .finish_non_exhaustive()
    }
}

impl Head {
    /// The first header of this name, in any case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }

    /// Every header of this name.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.headers.iter().filter(move |(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }
}

/// What is answered.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Answer {
    /// The status.
    pub status: u16,
    /// Its headers, but for those that say how long it is and that the connection closes.
    pub headers: Vec<(String, String)>,
    /// Its body, or none.
    pub body: Vec<u8>,
}

impl Answer {
    /// A status and nothing more.
    #[must_use]
    pub fn only(status: u16) -> Self {
        Self { status, ..Self::default() }
    }
}

/// Who may come in, and what they are answered.
pub trait Serves: Send + Sync + 'static {
    /// What is wrong with a request, by its head alone: none when it may be read.
    fn judge(&self, head: &Head) -> Option<Answer>;

    /// The answer to a request read whole. It may take as long as it needs; others are heard meanwhile. `there` says whether
    /// whoever asked is still there to be told.
    fn answer(&self, head: &Head, body: Vec<u8>, there: &There) -> Answer;
}

/// Whoever asked, while an answer is made.
#[derive(Debug)]
pub struct There(TcpStream);

impl There {
    /// Whether they are gone: nothing more will come of them. It is asked, and what is said is left to be read. One who ended
    /// their own half alone, and listens still, counts as gone too: ask it only of an answer that is as good early.
    #[must_use]
    pub fn gone(&self) -> bool {
        match poll(&mut [PollFd::new(&self.0, PollFlags::IN)], Some(&Timespec { tv_sec: 0, tv_nsec: 0 })) {
            Ok(1..) => match self.0.peek(&mut [0]) {
                Ok(said) => said == 0,
                Err(why) => !matches!(why.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted),
            },
            _ => false,
        }
    }
}

/// Both ways of a connection.
pub trait Speaks: Read + Write + Send {
    /// How long the next read or write may take: set on the very socket they go over. One set on a copy of it holds on Linux
    /// and the Mac and is not heard of on Windows.
    ///
    /// # Errors
    ///
    /// The socket would not take it.
    fn within(&self, left: Duration) -> io::Result<()>;
}

impl Speaks for TcpStream {
    fn within(&self, left: Duration) -> io::Result<()> {
        self.set_read_timeout(Some(left))?;
        self.set_write_timeout(Some(left))
    }
}

/// A connection as it is spoken over.
pub struct Secured {
    /// What is read and written.
    pub speaks: Box<dyn Speaks>,
    /// Who the other end proved to be: a certificate.
    pub peer: Option<Vec<u8>>,
}

/// What a connection is given before a word is read: nothing here, TLS for a door on the network. The time a request has is
/// already set on the socket.
pub trait Secures: Send + Sync + 'static {
    /// The connection to speak over.
    ///
    /// # Errors
    ///
    /// Whoever it is could not be spoken with: the connection is closed without a word.
    fn secure(&self, socket: TcpStream) -> io::Result<Secured>;
}

/// In the clear: for this device alone.
#[derive(Debug, Clone, Copy, Default)]
pub struct Plain;

impl Secures for Plain {
    fn secure(&self, socket: TcpStream) -> io::Result<Secured> {
        Ok(Secured { speaks: Box::new(socket), peer: None })
    }
}

/// A door that is open while this is held.
#[derive(Debug)]
pub struct Door {
    at: SocketAddr,
    held: Arc<Mutex<Held>>,
}

#[derive(Debug, Default)]
struct Held {
    shut: bool,
    next: u64,
    /// The longest there first.
    within: Vec<Within>,
}

/// A connection there now.
#[derive(Debug)]
struct Within {
    its: u64,
    socket: TcpStream,
    /// It was judged, and may stay for as long as its answer takes.
    let_in: bool,
}

fn held(lock: &Mutex<Held>) -> MutexGuard<'_, Held> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Opens one at `at`, on a port the system chooses when that is 0.
///
/// # Errors
///
/// Why it cannot listen there.
pub fn open(at: SocketAddr, bounds: Bounds, secures: impl Secures, serves: impl Serves) -> io::Result<Door> {
    let listener = TcpListener::bind(at)?;
    let door = Door { at: listener.local_addr()?, held: Arc::default() };
    let (within, both) = (Arc::clone(&door.held), Arc::new((secures, serves)));
    named("the app's own server", move || {
        loop {
            let came = listener.accept();
            if held(&within).shut {
                return;
            }
            match came {
                Ok((socket, _)) => begin(socket, bounds, &within, &both),
                // Too many files open, or one gone before it was let in: a moment, and the next.
                Err(_) => thread::sleep(Duration::from_millis(20)),
            }
        }
    })?;
    Ok(door)
}

fn named(name: &str, does: impl FnOnce() + Send + 'static) -> io::Result<()> {
    thread::Builder::new().name(name.to_string()).spawn(does).map(drop)
}

/// One connection, on a thread of its own when there is room for it.
fn begin<S: Secures, T: Serves>(socket: TcpStream, bounds: Bounds, all: &Arc<Mutex<Held>>, both: &Arc<(S, T)>) {
    let Ok(copy) = socket.try_clone() else { return };
    let its = {
        let mut held = held(all);
        // Somebody who says nothing, or was not yet let in, never keeps out whoever comes after.
        if held.within.len() >= bounds.at_once
            && let Some(at) = held.within.iter().position(|w| !w.let_in)
        {
            let _ = held.within.remove(at).socket.shutdown(Shutdown::Both);
        }
        // Asked again: it may have been shut since this one came.
        if held.shut || held.within.len() >= bounds.at_once {
            drop(held);
            // Told as it leaves, by whoever has the time: this is the thread that lets everybody in.
            let _ = socket.set_nonblocking(true);
            let _ = (&socket).write_all(&written(&Answer::only(503)));
            return;
        }
        held.next += 1;
        let its = held.next;
        held.within.push(Within { its, socket: copy, let_in: false });
        its
    };
    let its = Its(its, Arc::clone(all));
    let both = Arc::clone(both);
    // A thread that cannot be had lets go of the connection with what it was given.
    let _ = named("a request to the app", move || {
        one(socket, bounds, &both.0, &both.1, &its);
    });
}

/// A connection among those held, until it is done with.
struct Its(u64, Arc<Mutex<Held>>);

impl Its {
    fn let_in(&self) {
        if let Some(its) = held(&self.1).within.iter_mut().find(|w| w.its == self.0) {
            its.let_in = true;
        }
    }
}

impl Drop for Its {
    fn drop(&mut self) {
        held(&self.1).within.retain(|w| w.its != self.0);
    }
}

fn one(socket: TcpStream, bounds: Bounds, secures: &impl Secures, serves: &impl Serves, its: &Its) {
    let _ = socket.set_nodelay(true);
    let mut clock = Clock { until: Instant::now() + bounds.within };
    let Ok(ends) = socket.try_clone().map(There) else { return };
    if clock.wind(&socket).is_err() {
        return;
    }
    let Ok(Secured { mut speaks, peer }) = secures.secure(socket) else { return };
    let (answer, whole) = match asked(&mut *speaks, &mut clock, (bounds, its, &ends), peer, serves) {
        Ok(answered) => answered,
        Err(Wrong::Said(status)) => (Answer::only(status), false),
        Err(Wrong::Gone) => return,
    };
    clock.until = Instant::now() + bounds.within;
    if clock.wind(&*speaks).is_err() || speaks.write_all(&written(&answer)).and_then(|()| speaks.flush()).is_err() {
        return;
    }
    let _ = ends.0.shutdown(Shutdown::Write);
    if whole {
        return;
    }
    // What is left of a request that was refused is let go by, so that the answer is read before the end.
    clock.until = Instant::now() + REST.1;
    let mut chunk = [0; 16 * 1024];
    let mut left = REST.0;
    while let Ok(n @ 1..) = clock.read(&mut *speaks, &mut chunk) {
        left = left.saturating_sub(n);
        if left == 0 {
            return;
        }
    }
}

/// The time a connection has.
struct Clock {
    until: Instant,
}

impl Clock {
    fn wind(&self, speaks: &dyn Speaks) -> io::Result<()> {
        let left = self.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        speaks.within(left)
    }

    fn read(&self, from: &mut dyn Speaks, chunk: &mut [u8]) -> io::Result<usize> {
        loop {
            self.wind(from)?;
            match from.read(chunk) {
                Err(why) if why.kind() == io::ErrorKind::Interrupted => {}
                n => return n,
            }
        }
    }
}

/// Why a request is not answered as it asks.
enum Wrong {
    /// It is told so, by this status.
    Said(u16),
    /// Nobody is there to tell.
    Gone,
}

impl From<io::Error> for Wrong {
    fn from(why: io::Error) -> Self {
        // A socket's time runs out as either, by its system.
        match why.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Self::Said(408),
            _ => Self::Gone,
        }
    }
}

/// A request read, judged and answered, and whether it was read whole.
fn asked(
    speaks: &mut dyn Speaks,
    clock: &mut Clock,
    (bounds, its, there): (Bounds, &Its, &There),
    peer: Option<Vec<u8>>,
    serves: &impl Serves,
) -> Result<(Answer, bool), Wrong> {
    let mut came = Vec::new();
    let mut chunk = [0; 16 * 1024];
    let (mut head, minor, long) = loop {
        if let Some(whole) = parsed(&came)? {
            break whole;
        }
        if came.len() >= bounds.head {
            return Err(Wrong::Said(431));
        }
        let room = chunk.len().min(bounds.head - came.len());
        match clock.read(speaks, &mut chunk[..room])? {
            0 => return Err(if came.is_empty() { Wrong::Gone } else { Wrong::Said(400) }),
            n => came.extend_from_slice(&chunk[..n]),
        }
    };
    head.peer = peer;
    let length = length(&head)?;
    if let Some(refused) = sure(|| serves.judge(&head))? {
        return Ok((refused, false));
    }
    its.let_in();
    if let Length::Known(n) = length
        && n > bounds.body
    {
        return Err(Wrong::Said(413));
    }
    if minor > 0 && head.header("expect").is_some_and(|e| e.eq_ignore_ascii_case("100-continue")) {
        speaks.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        speaks.flush()?;
    }
    let mut from = Coming { came: came.split_off(long), at: 0, speaks, clock };
    let body = match length {
        Length::Known(n) => from.just(n)?,
        Length::Chunks => from.chunks(bounds.body)?,
    };
    Ok((sure(|| serves.answer(&head, body, there))?, true))
}

/// What is asked of whoever opened the door, which a fault of theirs answers as a server's own.
fn sure<T>(asks: impl FnOnce() -> T) -> Result<T, Wrong> {
    catch_unwind(AssertUnwindSafe(asks)).map_err(|_| Wrong::Said(500))
}

/// A head, once it is all there: with the version's second number, and how long it was.
fn parsed(came: &[u8]) -> Result<Option<(Head, u8, usize)>, Wrong> {
    let mut headers = [httparse::EMPTY_HEADER; HEADERS];
    let mut request = httparse::Request::new(&mut headers);
    let long = match request.parse(came) {
        Ok(httparse::Status::Complete(long)) => long,
        Ok(httparse::Status::Partial) => return Ok(None),
        Err(httparse::Error::TooManyHeaders) => return Err(Wrong::Said(431)),
        Err(_) => return Err(Wrong::Said(400)),
    };
    let path = request.path.unwrap_or_default();
    let (path, query) = path.split_once('?').map_or((path, None), |(before, after)| (before, Some(after)));
    let head = Head {
        method: request.method.unwrap_or_default().to_string(),
        path: path.to_string(),
        query: query.map(ToString::to_string),
        headers: request
            .headers
            .iter()
            .map(|h| (h.name.to_string(), String::from_utf8_lossy(h.value).into_owned()))
            .collect(),
        peer: None,
    };
    Ok(Some((head, request.version.unwrap_or_default(), long)))
}

#[derive(Clone, Copy)]
enum Length {
    Known(usize),
    Chunks,
}

/// How long its body is. One that says so in two ways says nothing that can be trusted.
fn length(head: &Head) -> Result<Length, Wrong> {
    let mut said = head.all("content-length");
    let known = said.next();
    if said.next().is_some() {
        return Err(Wrong::Said(400));
    }
    let mut coded = head.all("transfer-encoding");
    match (coded.next(), known) {
        (None, None) => Ok(Length::Known(0)),
        (None, Some(n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
            // A number past any there is is only too long.
            Ok(Length::Known(n.parse().unwrap_or(usize::MAX)))
        }
        (Some(how), None) if coded.next().is_none() => {
            if how.eq_ignore_ascii_case("chunked") {
                Ok(Length::Chunks)
            } else {
                Err(Wrong::Said(501))
            }
        }
        _ => Err(Wrong::Said(400)),
    }
}

/// A body coming: what came with the head, then what comes after.
struct Coming<'a> {
    came: Vec<u8>,
    at: usize,
    speaks: &'a mut dyn Speaks,
    clock: &'a mut Clock,
}

impl Coming<'_> {
    /// More of it had.
    fn more(&mut self) -> Result<(), Wrong> {
        let mut chunk = [0; 16 * 1024];
        self.came.drain(..std::mem::take(&mut self.at));
        match self.clock.read(self.speaks, &mut chunk)? {
            0 => Err(Wrong::Gone),
            n => {
                self.came.extend_from_slice(&chunk[..n]);
                Ok(())
            }
        }
    }

    fn just(&mut self, n: usize) -> Result<Vec<u8>, Wrong> {
        let mut out = Vec::new();
        while out.len() < n {
            if self.at == self.came.len() {
                self.more()?;
            }
            let take = (n - out.len()).min(self.came.len() - self.at);
            out.extend_from_slice(&self.came[self.at..self.at + take]);
            self.at += take;
        }
        Ok(out)
    }

    /// A line of the body's own making, never long.
    fn line(&mut self) -> Result<String, Wrong> {
        let mut line = Vec::new();
        while !line.ends_with(b"\r\n") {
            if line.len() > 1024 {
                return Err(Wrong::Said(400));
            }
            line.extend(self.just(1)?);
        }
        line.truncate(line.len() - 2);
        String::from_utf8(line).map_err(|_| Wrong::Said(400))
    }

    fn chunks(&mut self, most: usize) -> Result<Vec<u8>, Wrong> {
        let mut out = Vec::new();
        loop {
            let line = self.line()?;
            let size = line.split(';').next().unwrap_or_default().trim_ascii();
            if size.is_empty() || !size.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Wrong::Said(400));
            }
            let size = usize::from_str_radix(size, 16).unwrap_or(usize::MAX);
            if size > most - out.len() {
                return Err(Wrong::Said(413));
            }
            if size == 0 {
                // What may follow it is let go by.
                for _ in 0..HEADERS {
                    if self.line()?.is_empty() {
                        return Ok(out);
                    }
                }
                return Err(Wrong::Said(431));
            }
            out.extend(self.just(size)?);
            if self.just(2)? != b"\r\n" {
                return Err(Wrong::Said(400));
            }
        }
    }
}

/// An answer as it is written.
fn written(answer: &Answer) -> Vec<u8> {
    let mut out = format!("HTTP/1.1 {} {}\r\n", answer.status, reason(answer.status));
    for (name, value) in &answer.headers {
        // One that would end its line begins another: it is not said.
        if !name.is_empty() && !format!("{name}{value}").contains(['\r', '\n', '\0']) {
            out += &format!("{name}: {value}\r\n");
        }
    }
    out += &format!("Content-Length: {}\r\nConnection: close\r\n\r\n", answer.body.len());
    let mut out = out.into_bytes();
    out.extend_from_slice(&answer.body);
    out
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        413 => "Content Too Large",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        503 => "Service Unavailable",
        _ => "",
    }
}

impl Door {
    /// Where it listens.
    #[must_use]
    pub fn at(&self) -> SocketAddr {
        self.at
    }

    /// Shuts it: nobody more comes in, and whoever is in is let go of, answered or not. What is making an answer finds out
    /// when it gives it.
    pub fn shut(&self) {
        let within = {
            let mut held = held(&self.held);
            if std::mem::replace(&mut held.shut, true) {
                return;
            }
            std::mem::take(&mut held.within)
        };
        for w in within {
            let _ = w.socket.shutdown(Shutdown::Both);
        }
        // It waits for somebody and hears nothing else: one last knock from here, and it goes.
        let mut at = self.at;
        if at.ip().is_unspecified() {
            at.set_ip(std::net::Ipv4Addr::LOCALHOST.into());
        }
        let _ = TcpStream::connect_timeout(&at, KNOCK);
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.shut();
    }
}
