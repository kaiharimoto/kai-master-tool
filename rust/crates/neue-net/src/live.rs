//! A request whose answer comes a line at a time: how a model is reached, and how a page Ai asks for is read
//! (`OpenAiChatBackend.turn`'s and `UrlGuard.get`'s way out). It runs on a thread of its own, so that whoever waits for it can
//! be told to stop at any moment, and then the connection is shut at once rather than left to end by itself.
//!
//! - **No redirect is followed.** An answer that sends elsewhere is handed back as it is: a key never goes to another host,
//!   and a page's next address is judged before it is asked ([`neue_core::ai::web::url_guard::refusal`]).
//! - **What a name leads to is judged too** ([`Place`]), every address of it, and the connection goes to one that was
//!   judged: the name is not looked up again.
//! - **Bounded**: how long nothing may arrive and how long it may take in all, how long a line may be, and how much there may
//!   be in all.
//! - Nothing said of a failure holds a header, a body or an address's query: a key may stand in any of them. A page that is
//!   refused is the one exception, since its address is Ai's own and says what was refused.

use std::io::{self, Read};
use std::net::IpAddr;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use neue_core::ai::providers::providers;
use neue_core::ai::web::url_guard;
use neue_core::ai::wire::unreachable::{self, Fault};
use neue_core::kotlin;
use ureq::Agent;
use ureq::config::{AutoHeaderValue, Config};
use ureq::http::{Method, Request, Uri};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

/// What is asked, which says where it may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A model, where the person said it is: `https` anywhere, and plain `http` on this device or its own network alone
    /// (`Providers.plainHttpAllowed`), by the address a name leads to as well as by the name.
    Model,
    /// A page Ai asks for: public `https` alone (`UrlGuard`).
    Page,
}

/// `OpenAiChatBackend.STREAM_TIMEOUT_MS`: nothing arriving for this long is a dead connection.
pub const SILENCE: Duration = Duration::from_mins(10);
/// How long an answer may take in all, which Kotlin bounds as it bounds the silence: one that drips would never end.
pub const WHOLE: Duration = Duration::from_mins(10);
/// How long the connection itself may take.
pub const CONNECT: Duration = Duration::from_secs(30);
/// And to a computer on the person's own network, which is there at once or not at all.
pub const AT_HOME: Duration = Duration::from_secs(10);
/// The longest line, in bytes: a whole answer in one event is far under it.
pub const LONGEST: usize = 16 * 1024 * 1024;
/// The most bytes of an answer.
pub const MOST: usize = 128 * 1024 * 1024;

/// A request.
#[derive(Clone)]
pub struct Ask {
    /// Where.
    pub url: String,
    /// What it is.
    pub place: Place,
    /// Its headers; a key may be one.
    pub headers: Vec<(String, String)>,
    /// What it sends: a `POST` with these words, or a `GET` without any.
    pub body: Option<String>,
    /// How long nothing may arrive.
    pub silence: Duration,
    /// How long it may take in all.
    pub whole: Duration,
    /// The most bytes of its answer.
    pub most: usize,
    /// Its answer comes as it is and not in lines: a page, whose letters are for whoever knows its charset. One longer than
    /// [`Self::most`] ends there, whole as far as it goes.
    pub raw: bool,
}

impl Ask {
    /// A request for `url` with nothing sent.
    #[must_use]
    pub fn new(place: Place, url: &str) -> Self {
        Self {
            url: url.to_string(),
            place,
            headers: Vec::new(),
            body: None,
            silence: SILENCE,
            whole: WHOLE,
            most: MOST,
            raw: false,
        }
    }
}

impl std::fmt::Debug for Ask {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ask")
            .field("place", &self.place)
            .field("host", &unreachable::host(&self.url))
            .finish_non_exhaustive()
    }
}

/// What comes of a request, in this order: a [`Got::Head`], then lines, then one of the last three.
#[derive(Debug, Clone, PartialEq)]
pub enum Got {
    /// The answer began.
    Head(Head),
    /// A line of it, without its end.
    Line(String),
    /// Some of it, when it was asked for as it is ([`Ask::raw`]).
    Bytes(Vec<u8>),
    /// It is whole.
    End,
    /// It could not be asked, or broke off: in Kotlin's words for the same.
    Failed(Fault),
    /// It was stopped.
    Stopped,
}

/// How an answer begins.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Head {
    /// The HTTP status, whatever it is.
    pub status: u16,
    /// What it says it is, empty when it does not.
    pub content_type: String,
    /// Where it sends whoever asked, empty when it does not.
    pub location: String,
    /// `Retry-After`, empty when it does not say.
    pub retry_after: String,
}

/// Stops a request, from any thread and at any moment. Once stopped it stays so, for every request it was given to.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<Mutex<Stopping>>);

#[derive(Debug, Default)]
struct Stopping {
    stopped: bool,
    under_way: Vec<UnderWay>,
    also: Vec<(Arc<()>, End)>,
}

/// How something that is no request is ended.
struct End(Box<dyn FnOnce() + Send>);

impl std::fmt::Debug for End {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("End")
    }
}

/// Something a [`Stop`] ends too, until this is let go of.
#[derive(Debug)]
pub struct Also(Arc<()>, Stop);

impl Drop for Also {
    fn drop(&mut self) {
        let mut held = self.1.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.also.retain(|(its, _)| !Arc::ptr_eq(its, &self.0));
    }
}

/// Each request under way: which it is, its connections, and who waits for it.
#[derive(Debug)]
struct UnderWay {
    its: Arc<()>,
    agent: Agent,
    waiting: SyncSender<Got>,
}

impl Stop {
    /// A request's own, not stopped.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Ends the request under way, and every one that would begin.
    pub fn stop(&self) {
        let (under_way, also) = {
            let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            held.stopped = true;
            (std::mem::take(&mut held.under_way), std::mem::take(&mut held.also))
        };
        for UnderWay { agent, waiting, .. } in under_way {
            agent.shutdown();
            // Whoever waits is told now, though the name is still being looked up. One not told for its lines are full has
            // something to read, and finds the stop behind it.
            let _ = waiting.try_send(Got::Stopped);
        }
        for (_, End(end)) in also {
            end();
        }
    }

    /// `end` is called when it is stopped, and at once when it was already: how a program, a tool or a wait is ended with
    /// the requests. It is called on the thread that stops, so it only says that it is over and waits for nothing.
    #[must_use]
    pub fn also(&self, end: impl FnOnce() + Send + 'static) -> Also {
        let also = Also(Arc::new(()), self.clone());
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if held.stopped {
            drop(held);
            end();
        } else {
            held.also.push((also.0.clone(), End(Box::new(end))));
        }
        also
    }

    /// Waits for `time`, or until it is stopped: whether it was.
    #[must_use]
    pub fn wait(&self, time: Duration) -> bool {
        let (told, stopped) = sync_channel(1);
        let _also = self.also(move || {
            let _ = told.try_send(());
        });
        stopped.recv_timeout(time).is_ok()
    }

    /// Whether it was stopped.
    #[must_use]
    pub fn stopped(&self) -> bool {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).stopped
    }

    fn begin(&self, its: &Arc<()>, agent: &Agent, waiting: &SyncSender<Got>) -> bool {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if !held.stopped {
            held.under_way.push(UnderWay { its: its.clone(), agent: agent.clone(), waiting: waiting.clone() });
        }
        !held.stopped
    }

    /// The request `its` is over, or let go of: its connections are shut. Another's under way are left alone.
    fn ended(&self, its: &Arc<()>) {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = held.under_way.iter().position(|u| Arc::ptr_eq(&u.its, its)) {
            held.under_way.swap_remove(at).agent.shutdown();
        }
    }
}

/// A request under way. Letting go of it ends it.
#[derive(Debug)]
pub struct Live {
    its: Arc<()>,
    come: Receiver<Got>,
    stop: Stop,
    over: bool,
}

/// A request's thread, which lets go of it however it ends: one that broke down would else leave whoever waits waiting.
struct Its(Arc<()>, Stop);

impl Drop for Its {
    fn drop(&mut self) {
        self.1.ended(&self.0);
    }
}

/// How many lines wait to be read before the network is: one who reads slowly is not sent more than it can hold.
const WAITING: usize = 256;

/// Asks it, on a thread of its own.
#[must_use]
pub fn ask(ask: Ask, stop: &Stop) -> Live {
    let (send, come) = sync_channel(WAITING);
    let live = Live { its: Arc::new(()), come, stop: stop.clone(), over: false };
    let its = Its(live.its.clone(), stop.clone());
    let asking = thread::Builder::new().name("neue-live".into());
    let begun = asking.spawn(move || {
        let end = asked(&ask, &its, &send);
        let end = if its.1.stopped() { Got::Stopped } else { end };
        drop(its);
        let _ = send.send(end);
    });
    // A thread that could not begin lets go of its end, which is read as a request that broke off.
    drop(begun);
    live
}

impl Live {
    /// The next of it, waited for. After the end it says the end again.
    pub fn got(&mut self) -> Got {
        if self.over || self.stop.stopped() {
            self.over = true;
            return if self.stop.stopped() { Got::Stopped } else { Got::End };
        }
        let got = self.come.recv().unwrap_or_else(|_| Got::Failed(fault("IOException", "the request ended by itself")));
        // One stopped while a line was on its way says so, and not the line.
        let got = if self.stop.stopped() { Got::Stopped } else { got };
        self.over = !matches!(got, Got::Head(_) | Got::Line(_) | Got::Bytes(_));
        got
    }

    /// What is left of the answer as one text, at most `most` bytes of it: a page, or an error's words.
    ///
    /// # Errors
    ///
    /// What ended it before its end.
    pub fn rest(&mut self, most: usize) -> Result<String, Got> {
        let mut said = String::new();
        loop {
            match self.got() {
                Got::Line(line) if said.len() + line.len() < most => {
                    if !said.is_empty() {
                        said.push('\n');
                    }
                    said += &line;
                }
                Got::Line(_) | Got::End => return Ok(said),
                Got::Head(_) | Got::Bytes(_) => {}
                other => return Err(other),
            }
        }
    }
}

impl Live {
    /// What is left of an answer asked for as it is ([`Ask::raw`]).
    ///
    /// # Errors
    ///
    /// What ended it before its end.
    pub fn bytes(&mut self) -> Result<Vec<u8>, Got> {
        let mut all = Vec::new();
        loop {
            match self.got() {
                Got::Bytes(some) => all.extend(some),
                Got::End => return Ok(all),
                Got::Head(_) | Got::Line(_) => {}
                other => return Err(other),
            }
        }
    }
}

/// The words that go with a status, empty for one of no known kind.
#[must_use]
pub fn reason(status: u16) -> &'static str {
    ureq::http::StatusCode::from_u16(status).ok().and_then(|s| s.canonical_reason()).unwrap_or_default()
}

impl Drop for Live {
    fn drop(&mut self) {
        // The connection of one let go of half read is shut, so that a model does not write on for nobody.
        self.stop.ended(&self.its);
    }
}

fn fault(kind: &str, message: &str) -> Fault {
    Fault {
        kind: Some(kind.to_string()),
        message: Some(message.to_string()),
        illegal_state: kind == "IllegalStateException",
        cause: None,
    }
}

/// Why `ask` may not be asked at all; none when it may.
fn refused(ask: &Ask) -> Option<String> {
    match ask.place {
        Place::Page => url_guard::refusal(&ask.url),
        Place::Model if !providers::plain_http_allowed(&ask.url) => {
            Some("Plain http only on this machine or your own network; anything further needs https.".to_string())
        }
        Place::Model => None,
    }
}

/// The request, whole: how it ended.
fn asked(ask: &Ask, its: &Its, send: &SyncSender<Got>) -> Got {
    if let Some(why) = refused(ask) {
        return Got::Failed(fault("IllegalStateException", &why));
    }
    let agent = agent(ask);
    if !its.1.begin(&its.0, &agent, send) {
        return Got::Stopped;
    }
    let url = kotlin::trim(&ask.url);
    let method = if ask.body.is_some() { Method::POST } else { Method::GET };
    let mut request = Request::builder().method(method).uri(url);
    for (name, value) in &ask.headers {
        request = request.header(name, value);
    }
    let Ok(request) = request.body(ask.body.clone().unwrap_or_default()) else {
        // Its own words would quote what does not read, and that may be the key.
        return Got::Failed(fault("IllegalArgumentException", "the address or a header does not read"));
    };
    if !request.uri().authority().is_some_and(crate::port_reads) {
        return Got::Failed(fault("IllegalArgumentException", "the address or a header does not read"));
    }
    let answer = if ask.body.is_some() { agent.run(request) } else { agent.run(request.map(|_| ())) };
    let answer = match answer {
        Ok(answer) => answer,
        Err(why) => return Got::Failed(said(&why, &ask.url)),
    };
    let header = |name: &str| {
        let held = answer.headers().get(name).map(|v| String::from_utf8_lossy(v.as_bytes()).into_owned());
        held.unwrap_or_default()
    };
    let head = Head {
        status: answer.status().as_u16(),
        content_type: header("content-type"),
        location: header("location"),
        retry_after: header("retry-after"),
    };
    if send.send(Got::Head(head)).is_err() {
        return Got::Stopped;
    }
    // One byte more than there may be, so that an answer of just that many is whole.
    let most = u64::try_from(ask.most).unwrap_or(u64::MAX).saturating_add(1);
    let mut body = answer.into_body().into_with_config().limit(most).reader();
    let whole = if ask.raw {
        bytes(&mut body, ask.most, &mut |some| send.send(Got::Bytes(some)).is_ok())
    } else {
        lines(&mut body, (LONGEST, ask.most), &mut |line| send.send(Got::Line(line)).is_ok())
    };
    match whole {
        Ok(true) => Got::End,
        Ok(false) => Got::Stopped,
        Err(why) => {
            let why = why.downcast::<ureq::Error>().unwrap_or_else(ureq::Error::Io);
            Got::Failed(said(&why, &ask.url))
        }
    }
}

/// `from` as it comes, and no more of it than `most`; whether whoever reads it stayed to the end.
fn bytes(from: &mut dyn Read, most: usize, some: &mut dyn FnMut(Vec<u8>) -> bool) -> io::Result<bool> {
    let mut chunk = [0; 16 * 1024];
    let mut left = most;
    while left > 0 {
        let n = match from.read(&mut chunk) {
            Err(why) if why.kind() == io::ErrorKind::Interrupted => continue,
            n => n?.min(left),
        };
        if n == 0 {
            break;
        }
        left -= n;
        if !some(chunk[..n].to_vec()) {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Every line of `from`, however it ends (`\n`, `\r\n` or `\r`), and what is left after the last end; whether whoever reads
/// them stayed to the end.
///
/// # Errors
///
/// It broke off, or was longer than `longest` in a line or `most` in all.
pub fn lines(
    from: &mut dyn Read,
    (longest, most): (usize, usize),
    line: &mut dyn FnMut(String) -> bool,
) -> io::Result<bool> {
    let mut chunk = [0; 16 * 1024];
    let mut held: Vec<u8> = Vec::new();
    let mut read = 0;
    // A `\r` ended the last line, so a `\n` that comes next is the same end.
    let mut returned = false;
    loop {
        let n = match from.read(&mut chunk) {
            Err(why) if why.kind() == io::ErrorKind::Interrupted => continue,
            n => n?,
        };
        if n == 0 {
            return Ok(held.is_empty() || line(kotlin::decode_to_string(&held)));
        }
        read += n;
        if read > most {
            return Err(io::Error::other("the answer is longer than the app reads"));
        }
        for part in chunk[..n].split_inclusive(|b| matches!(b, b'\n' | b'\r')) {
            let end = part.last().copied().filter(|b| matches!(b, b'\n' | b'\r'));
            if end == Some(b'\n') && part.len() == 1 && std::mem::take(&mut returned) {
                continue;
            }
            returned = end == Some(b'\r');
            held.extend_from_slice(&part[..part.len() - usize::from(end.is_some())]);
            if held.len() > longest {
                return Err(io::Error::other("a line of the answer is longer than the app reads"));
            }
            if end.is_some() && !line(kotlin::decode_to_string(&std::mem::take(&mut held))) {
                return Ok(false);
            }
        }
    }
}

/// What went wrong, as the request Kotlin makes says the same: by its kind, never with what was sent.
fn said(why: &ureq::Error, url: &str) -> Fault {
    use ureq::Error as E;
    let host = unreachable::host(url);
    match why {
        E::HostNotFound => fault("UnknownHostException", &format!("{host}: Name or service not known")),
        E::Timeout(_) => fault("SocketTimeoutException", &format!("{host} timed out")),
        E::ConnectionFailed => fault("ConnectException", "Connection refused"),
        E::Io(io) if io.kind() == io::ErrorKind::TimedOut => {
            fault("SocketTimeoutException", &format!("{host} timed out"))
        }
        E::Io(io) if io.kind() == io::ErrorKind::ConnectionRefused => fault("ConnectException", "Connection refused"),
        E::Io(io) => fault("IOException", system_words(&io.to_string())),
        E::Tls(_) | E::Rustls(_) => fault("SSLHandshakeException", &format!("{host} could not be trusted: {why}")),
        E::Other(other) if other.is::<Elsewhere>() => fault("IllegalStateException", &other.to_string()),
        E::BadUri(_) | E::Http(_) => fault("IllegalArgumentException", "the address or a header does not read"),
        _ => fault("IOException", "the connection ended before the answer did"),
    }
}

/// What went wrong with a request to `url`, in the words the same request of Kotlin's says it with.
pub(crate) fn words(why: &ureq::Error, url: &str) -> String {
    said(why, url).message.unwrap_or_default()
}

/// A system's words without the number Rust puts after them, as Java has them.
fn system_words(error: &str) -> &str {
    error.rsplit_once(" (os error ").filter(|(_, n)| n.ends_with(')')).map_or(error, |(words, _)| words)
}

/// The one agent of a request: its connections are its own, so that ending it ends them.
fn agent(ask: &Ask) -> Agent {
    let judge = Judge { place: ask.place, plain: plain(&ask.url), look: DefaultResolver::default() };
    Agent::with_parts(config(ask), crate::first::connector(), judge)
}

/// Whether its words go in the clear.
fn plain(url: &str) -> bool {
    kotlin::trim(url).get(..7).is_some_and(|s| s.eq_ignore_ascii_case("http://"))
}

fn config(ask: &Ask) -> Config {
    Agent::config_builder()
        .tls_config(crate::trust())
        // Read here, never followed.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .http_status_as_error(false)
        // Straight there: through another's proxy the address judged would not be the one asked.
        .proxy(None)
        .timeout_connect(Some(if plain(&ask.url) { AT_HOME } else { CONNECT }))
        .timeout_per_read(Some(ask.silence))
        .timeout_per_write(Some(ask.silence))
        .timeout_global(Some(ask.whole))
        .user_agent(crate::USER_AGENT)
        // A page may come packed. A model's words are read as each is said, and are asked for as they are.
        .accept_encoding(if ask.place == Place::Page { AutoHeaderValue::Default } else { AutoHeaderValue::None })
        .build()
}

/// Looks a name up, and refuses it when any address it leads to is not of its [`Place`].
#[derive(Debug)]
struct Judge<L = DefaultResolver> {
    place: Place,
    plain: bool,
    look: L,
}

/// A name led somewhere it may not.
#[derive(Debug)]
struct Elsewhere(&'static str);

impl std::fmt::Display for Elsewhere {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for Elsewhere {}

impl<L> Judge<L> {
    fn judge(&self, at: IpAddr) -> Option<Elsewhere> {
        // Whatever is this device or its own network is what a page may not be, and where plain words may go.
        let near = match at {
            IpAddr::V4(four) => url_guard::address_refused(&four.octets()),
            IpAddr::V6(six) => url_guard::address_refused(&six.octets()),
        };
        match self.place {
            Place::Page if near => {
                Some(Elsewhere("That address leads to this computer or its own network, which Ai may not read."))
            }
            Place::Model if self.plain && !near => Some(Elsewhere(
                "Plain http only on this machine or your own network, and that address leads further: it needs https.",
            )),
            _ => None,
        }
    }
}

impl<L: Resolver> Resolver for Judge<L> {
    fn resolve(&self, uri: &Uri, config: &Config, timeout: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
        // The system says a name it does not know in its own language: here it is that, in any.
        let found = self.look.resolve(uri, config, timeout).map_err(|why| match why {
            ureq::Error::Io(_) => ureq::Error::HostNotFound,
            other => other,
        })?;
        match found.iter().find_map(|at| self.judge(at.ip())) {
            Some(why) => Err(ureq::Error::Other(Box::new(why))),
            None => Ok(found),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(chunks: &[&[u8]], most: (usize, usize)) -> Result<Vec<String>, String> {
        struct Chunks<'a>(std::slice::Iter<'a, &'a [u8]>);
        impl Read for Chunks<'_> {
            fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
                let Some(next) = self.0.next() else { return Ok(0) };
                into[..next.len()].copy_from_slice(next);
                Ok(next.len())
            }
        }
        let mut out = Vec::new();
        let kept = |line: String| {
            out.push(line);
            true
        };
        let mut kept = kept;
        lines(&mut Chunks(chunks.iter()), most, &mut kept).map_err(|e| e.to_string())?;
        Ok(out)
    }

    const ALL: (usize, usize) = (LONGEST, MOST);

    #[test]
    fn a_line_is_a_line_however_it_ends_and_wherever_it_is_cut() {
        let whole = "one\ntwo\r\n\r\nthr\u{e9}e\rfour\n\r\nfive";
        let wanted = ["one", "two", "", "thr\u{e9}e", "four", "", "five"];
        assert_eq!(read(&[whole.as_bytes()], ALL).expect("read"), wanted);
        for at in 1..whole.len() {
            let (a, b) = whole.as_bytes().split_at(at);
            assert_eq!(read(&[a, b], ALL).expect("read"), wanted, "cut at {at}");
        }
        let each: Vec<&[u8]> = whole.as_bytes().chunks(1).collect();
        assert_eq!(read(&each, ALL).expect("read"), wanted);
        assert_eq!(read(&[], ALL).expect("read"), Vec::<String>::new());
        assert_eq!(read(&[b"\n"], ALL).expect("read"), [""]);
        assert_eq!(read(&[b"\xff\xfe\n"], ALL).expect("read"), ["\u{fffd}\u{fffd}"]);
    }

    /// A `\r\n` is one end, and what follows it begins anew: a blank line after one ends an event of the stream.
    #[test]
    fn a_blank_line_after_a_line_is_not_lost() {
        assert_eq!(read(&[b"a\r\n\nb"], ALL).expect("read"), ["a", "", "b"]);
        assert_eq!(read(&[b"a\r", b"\n", b"\nb"], ALL).expect("read"), ["a", "", "b"]);
        assert_eq!(read(&[b"a\r\r\n\n"], ALL).expect("read"), ["a", "", ""]);
        assert_eq!(read(&[b"a\rb\n\nc"], ALL).expect("read"), ["a", "b", "", "c"]);
    }

    #[test]
    fn an_answer_has_a_most_and_so_has_a_line() {
        assert_eq!(read(&[b"abc\n"], (9, 4)).expect("just as many"), ["abc"]);
        assert!(read(&[b"abc\n", b"d"], (9, 4)).is_err());
        assert_eq!(read(&[b"ab", b"c\nabc\n"], (3, 99)).expect("each as long"), ["abc", "abc"]);
        assert!(read(&[b"ab", b"cd"], (3, 99)).is_err() && read(&[b"abcd\n"], (3, 99)).is_err());
    }

    /// A name that leads where a test says it does.
    #[derive(Debug)]
    struct Leads(Vec<&'static str>);

    impl Resolver for Leads {
        fn resolve(&self, _: &Uri, _: &Config, _: NextTimeout) -> Result<ResolvedSocketAddrs, ureq::Error> {
            let mut found = self.empty();
            for at in &self.0 {
                found.push(std::net::SocketAddr::new(at.parse().expect("an address"), 443));
            }
            if self.0.is_empty() { Err(ureq::Error::Io(io::Error::other("H\u{f4}te inconnu"))) } else { Ok(found) }
        }
    }

    fn looked_up(place: Place, plain: bool, leads: &[&'static str]) -> Result<usize, Fault> {
        use ureq::unversioned::transport::time;
        let judge = Judge { place, plain, look: Leads(leads.to_vec()) };
        let url = "https://example.org/x?key=made-up-key";
        let timeout = NextTimeout {
            after: time::Duration::NotHappening,
            reason: ureq::Timeout::Global,
            per_read: None,
            per_write: None,
        };
        let found = judge.resolve(&url.parse().expect("an address"), &Config::default(), timeout);
        found.map(|all| all.len()).map_err(|why| said(&why, url))
    }

    #[test]
    fn every_address_of_a_name_is_judged() {
        assert_eq!(looked_up(Place::Page, false, &["1.1.1.1", "2606:4700::1111"]), Ok(2));
        for leads in [&["1.1.1.1", "127.0.0.1"], &["127.0.0.1", "1.1.1.1"], &["2606:4700::1111", "::1"]] {
            let why = looked_up(Place::Page, false, leads).expect_err("refused");
            assert!(why.illegal_state, "{why:?}");
            assert!(why.message.expect("words").starts_with("That address leads to this computer"));
        }
        assert_eq!(looked_up(Place::Model, true, &["10.0.0.2", "fd00::2"]), Ok(2));
        let why = looked_up(Place::Model, true, &["10.0.0.2", "1.1.1.1"]).expect_err("refused");
        assert!(why.illegal_state && why.message.expect("words").starts_with("Plain http only"));
        assert_eq!(looked_up(Place::Model, false, &["127.0.0.1", "1.1.1.1"]), Ok(2));
    }

    #[test]
    fn a_name_nobody_knows_is_that_in_any_language() {
        let why = looked_up(Place::Model, false, &[]).expect_err("unknown");
        assert_eq!(why.kind.as_deref(), Some("UnknownHostException"));
        assert!(
            unreachable::of("https://example.org/v1", &why).starts_with("This device could not look up example.org")
        );
    }

    #[test]
    fn what_went_wrong_is_said_by_the_host_alone() {
        let url = "https://example.org/x?key=made-up-key";
        let certificate = || ureq::Error::Tls("not trusted");
        let late = || ureq::Error::Timeout(ureq::Timeout::Global);
        for (why, kind) in [
            (ureq::Error::HostNotFound, "UnknownHostException"),
            (certificate(), "SSLHandshakeException"),
            (late(), "SocketTimeoutException"),
            (ureq::Error::Io(io::ErrorKind::TimedOut.into()), "SocketTimeoutException"),
        ] {
            let said = said(&why, url);
            let words = said.message.expect("words");
            assert!(
                said.kind.as_deref() == Some(kind) && words.contains("example.org") && !words.contains('?'),
                "{words}"
            );
        }
    }

    #[test]
    fn where_something_may_be_asked() {
        let may = |place, url: &str| refused(&Ask::new(place, url)).is_none();
        assert!(may(Place::Page, "https://example.org/") && !may(Place::Page, "http://example.org/"));
        assert!(!may(Place::Page, "https://127.0.0.1/") && !may(Place::Page, "http://127.0.0.1/"));
        assert!(may(Place::Model, "https://example.org/v1") && !may(Place::Model, "http://example.org/v1"));
        assert!(may(Place::Model, "http://127.0.0.1:11434/v1"));
        for url in ["http://x", "HTTP://x", " Http://x"] {
            assert!(plain(url), "{url}");
        }
        assert!(!plain("https://x") && !plain("http"));
    }

    #[test]
    fn a_request_is_bounded_in_every_part() {
        let mut ask = Ask::new(Place::Model, "https://example.org");
        ask.silence = Duration::from_secs(7);
        ask.whole = Duration::from_secs(9);
        let config = config(&ask);
        let held = config.timeouts();
        assert_eq!((held.connect, held.global), (Some(CONNECT), Some(ask.whole)));
        assert_eq!((config.timeout_per_read(), config.timeout_per_write()), (Some(ask.silence), Some(ask.silence)));
        assert!(config.proxy().is_none() && config.max_redirects() == 0);
        let home = Ask::new(Place::Model, "http://192.168.1.20:11434/v1");
        assert_eq!(super::config(&home).timeouts().connect, Some(AT_HOME));
    }

    #[test]
    fn a_thread_that_breaks_down_lets_go_of_its_request() {
        let stop = Stop::new();
        let (send, come) = sync_channel(4);
        let its = Its(Arc::new(()), stop.clone());
        assert!(stop.begin(&its.0, &agent(&Ask::new(Place::Page, "https://example.org")), &send));
        let broken = thread::spawn(move || {
            let _held = (its, send);
            // What a test plants: the harness prints it, and nothing more comes of it.
            std::panic::resume_unwind(Box::new("broken"));
        });
        assert!(broken.join().is_err());
        assert!(
            come.recv_timeout(Duration::from_secs(1))
                .is_err_and(|e| e == std::sync::mpsc::RecvTimeoutError::Disconnected)
        );
    }

    /// Whoever waits is told at once, though the name is still being looked up; and a line that was on its way when it was
    /// stopped is not told in its place.
    #[test]
    fn whoever_waits_is_told_of_a_stop() {
        let stop = Stop::new();
        let (send, come) = sync_channel(4);
        let its = Arc::new(());
        assert!(stop.begin(&its, &agent(&Ask::new(Place::Page, "https://example.org")), &send));
        stop.stop();
        assert_eq!(come.try_recv().ok(), Some(Got::Stopped));

        let stop = Stop::new();
        let (send, come) = sync_channel(4);
        let mut live = Live { its: Arc::new(()), come, stop: stop.clone(), over: false };
        let stopping = thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            stop.stop();
            let _ = send.send(Got::Line("late".to_string()));
        });
        assert_eq!((live.got(), live.got()), (Got::Stopped, Got::Stopped));
        stopping.join().expect("stopped");
    }

    #[test]
    fn a_stop_ends_what_is_no_request_too() {
        let stop = Stop::new();
        let (told, heard) = sync_channel(4);
        let end = |n: u8| {
            let told = told.clone();
            move || told.send(n).expect("heard")
        };
        let _kept = stop.also(end(1));
        drop(stop.also(end(2)));
        let waits = stop.clone();
        let waiting = thread::spawn(move || waits.wait(Duration::from_mins(1)));
        assert!(!stop.wait(Duration::from_millis(30)));
        stop.stop();
        stop.stop();
        assert!(waiting.join().expect("waited"));
        assert!(stop.wait(Duration::from_mins(1)), "one stopped waits for nothing");
        let _late = stop.also(end(3));
        assert_eq!(heard.try_iter().collect::<Vec<_>>(), [1, 3]);
    }

    #[test]
    fn where_a_name_leads_is_judged() {
        let at = |a: &str| a.parse::<IpAddr>().expect("an address");
        let judge = |place, plain| Judge { place, plain, look: DefaultResolver::default() };
        let refused = |place, plain, a: &str| judge(place, plain).judge(at(a)).is_some();
        for near in
            ["127.0.0.1", "10.0.0.1", "192.168.1.9", "169.254.169.254", "::1", "fe80::1", "::ffff:127.0.0.1", "fd00::1"]
        {
            assert!(refused(Place::Page, false, near), "a page at {near}");
            assert!(!refused(Place::Model, true, near), "a model of one's own at {near}");
        }
        for far in ["1.1.1.1", "2606:4700::1111"] {
            assert!(!refused(Place::Page, false, far) && !refused(Place::Model, false, far));
            assert!(refused(Place::Model, true, far), "plain words to {far}");
        }
    }

    #[test]
    fn nothing_kept_of_a_request_shows_its_key() {
        let mut ask = Ask::new(Place::Model, "https://example.org/v1?key=made-up-key");
        ask.headers = vec![("Authorization".into(), "Bearer made-up-key".into())];
        ask.body = Some("made-up-key".into());
        assert!(!format!("{ask:?}").contains("made-up-key"));
    }
}
