//! `RemoteServer.kt`: the desk's door for its paired phones: a handshake pinned both ways ([`crate::identity`]) on the home
//! network alone, then one line of JSON a message.
//!
//! - **An unpinned phone** gets through the handshake only while the person's pairing window is open, and may then send one
//!   thing, its request to pair. Its proof is held to the certificate the handshake showed, never to one it names.
//! - **A pinned phone** has a fresh nonce as it comes and after each message. A message is judged by the core
//!   ([`remote_messages::refusal`]), and only then done.
//! - **A phone let go** loses its pin, its nonces and its connections at once.
//! - **Few at once** ([`Slots`]): whoever has not proved itself gives its place to whoever comes, one address holds two such
//!   places at most, and a handshake has ten seconds in all.
//! - Every connection is logged by the phone's name, and why it was refused; never a key.

#![allow(clippy::disallowed_types)] // One of the files that listen, with `door.rs` and `table.rs`.

use std::cell::Cell;
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::remote::remote_approval::{self, Asked, Nonces};
use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_feed;
use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_core::ai::remote::remote_notices;
use neue_core::ai::remote::remote_pairing::{self, Outcome, PairingWindow};
use neue_core::ai::remote::slots::{Admit, Slots};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use rustls::{Connection, ServerConfig, ServerConnection};

use crate::identity::{self, Signs};
use crate::line::{Heard, Line, Next};

/// `MOST_OPEN`: the most connections at once on the home network: a few paired phones and one pairing.
pub const MOST_OPEN: usize = 5;
/// `DOOR_MOST_OPEN`: the most at once at the door end, apart from the home network's.
pub const DOOR_MOST_OPEN: usize = 4;
/// `HANDSHAKE_MS`: a whole handshake, ending on a pinned certificate, within this; and a request to pair, with it.
pub const HANDSHAKE: Duration = Duration::from_secs(10);
/// `UNPROVED_PER_ADDRESS`: the unproved places one address may hold.
pub const UNPROVED_PER_ADDRESS: usize = 2;
/// `IDLE_MS`: a line's silence, both ways, before it closes.
pub const IDLE: Duration = Duration::from_mins(30);
/// `AGAIN_MS`: how often the feed is said again while something goes and nothing changes.
pub const AGAIN: Duration = Duration::from_mins(10);
/// `FEED_MS`: how often a connected phone's feed is looked at for a change.
pub const FEED: Duration = Duration::from_secs(2);
/// Refusals at the door are logged once in this many milliseconds.
const SAID_MS: i64 = 60_000;
/// Why a phone is not paired when its pin could not be kept.
const UNKEPT: &str = "the desk could not keep this phone; look at the computer's disk, then pair again";
/// How long the last knock on the door is waited for.
const KNOCK: Duration = Duration::from_millis(300);

/// What the server asks of the app.
pub trait Desk: Send + Sync + 'static {
    /// `loadDevices()`: the phones pinned now.
    fn devices(&self) -> Vec<RemoteDevice>;
    /// `saveDevices(list)`.
    ///
    /// # Errors
    ///
    /// They were not kept: why.
    fn save(&self, devices: &[RemoteDevice]) -> Result<(), String>;
    /// `profiles()`: those a phone may start by name.
    fn profiles(&self) -> Vec<String>;
    /// `apply(device, message)`: a message already judged, done: what was done, in words, or why it was not.
    ///
    /// # Errors
    ///
    /// It could not be done.
    fn apply(&self, device: &RemoteDevice, message: &RemoteMessage) -> Result<String, String>;
    /// `log(line)`.
    fn log(&self, line: &str);
    /// `paired(device)`: told of each phone as it is paired.
    fn paired(&self, _: &RemoteDevice) {}
    /// `feed()`: the desk as a phone sees it, encoded; empty for none.
    fn feed(&self) -> String;
    /// `now()`, in milliseconds since 1970.
    fn now(&self) -> i64;
}

/// Each listener's places are its own: the door end can never starve the home network.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Lan,
    Door,
}

struct State {
    nonces: Nonces,
    window: Option<PairingWindow>,
    lan: Slots<u64>,
    door: Slots<u64>,
    /// Every connection there is, to be shut.
    sockets: HashMap<u64, TcpStream>,
    /// Those of a pinned phone, by its certificate.
    live: Vec<(String, u64)>,
    connections: u64,
    /// Refusals since the last was logged, and when that was.
    refused: u32,
    refused_said: Option<i64>,
    lan_at: Option<SocketAddr>,
    door_at: Option<SocketAddr>,
    closed: bool,
}

impl State {
    fn slots(&mut self, end: End) -> &mut Slots<u64> {
        if end == End::Lan { &mut self.lan } else { &mut self.door }
    }

    fn shut(&mut self, connection: u64) {
        if let Some(socket) = self.sockets.remove(&connection) {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }

    fn ended(&mut self, end: End, connection: u64) {
        self.slots(end).ended(&connection);
        self.shut(connection);
        self.live.retain(|(_, c)| *c != connection);
    }
}

struct Its {
    who: Arc<dyn Signs>,
    desk: Box<dyn Desk>,
    state: Mutex<State>,
    /// [`IDLE`] and [`AGAIN`].
    idle: Duration,
    again: Duration,
}

impl Its {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn log(&self, why: &str) {
        self.desk.log(&remote_devices::log_line(None, false, why));
    }

    fn pinned(&self, print: &str) -> Option<RemoteDevice> {
        remote_devices::of(&self.desk.devices(), print).cloned()
    }

    /// `said(why)`: a refusal or an eviction, logged once a minute at the most, with how many since.
    fn said(&self, why: &str) {
        let now = self.desk.now();
        let n = {
            let mut state = self.state();
            state.refused += 1;
            if state.refused_said.is_some_and(|at| now.wrapping_sub(at) < SAID_MS) {
                return;
            }
            state.refused_said = Some(now);
            std::mem::take(&mut state.refused)
        };
        self.log(&if n > 1 { format!("{why} ({n} in the last minute)") } else { why.to_string() });
    }
}

/// The remote's server, while it is held.
pub struct RemoteServer(Arc<Its>);

impl std::fmt::Debug for RemoteServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RemoteServer").field("at", &self.0.state().lan_at).finish_non_exhaustive()
    }
}

/// `RemoteDoor.addresses()`: this computer's addresses on a home network, each with its network's name and as it is shown.
/// A phone has none: it is the remote.
#[must_use]
pub fn addresses() -> Vec<(String, IpAddr)> {
    #[cfg(target_os = "android")]
    return Vec::new();
    #[cfg(not(target_os = "android"))]
    {
        let mut all = if_addrs::get_if_addrs().unwrap_or_default();
        all.retain(|one| one.is_oper_up() && !one.is_loopback() && lan(one.ip()));
        // A second address of one network is that network's, as Java has it.
        let name = |name: &str| name.split(':').next().unwrap_or_default().to_string();
        all.iter().map(|one| (format!("{} · {}", name(&one.name), one.ip()), one.ip())).collect()
    }
}

/// `RemoteServer.lan(a)`: an address of a home network (10/8, 172.16/12, 192.168/16) or this device's own: never every
/// address, a public one, or one a device gave itself (169.254/16).
#[must_use]
pub fn lan(at: IpAddr) -> bool {
    matches!(at, IpAddr::V4(at) if at.is_loopback() || at.is_private())
}

fn named(name: &str, does: impl FnOnce() + Send + 'static) -> io::Result<()> {
    thread::Builder::new().name(name.to_string()).spawn(does).map(drop)
}

/// `{"key": value}` as a line.
fn one(key: &str, value: Element) -> String {
    let mut out = Object::default();
    out.put(key, value);
    json::to_text(&Element::Object(out))
}

impl RemoteServer {
    /// One that listens nowhere yet: `who` the desk is, and what it asks of the app.
    #[must_use]
    pub fn new(who: Arc<dyn Signs>, desk: Box<dyn Desk>) -> Self {
        Self::patient(who, desk, IDLE, AGAIN)
    }

    /// The same, whose lines may be silent for `idle`, and which says a feed again every `again` while something goes.
    #[must_use]
    pub fn patient(who: Arc<dyn Signs>, desk: Box<dyn Desk>, idle: Duration, again: Duration) -> Self {
        let state = State {
            nonces: Nonces::default(),
            window: None,
            lan: Slots::new(MOST_OPEN, UNPROVED_PER_ADDRESS),
            door: Slots::new(DOOR_MOST_OPEN, usize::MAX),
            sockets: HashMap::new(),
            live: Vec::new(),
            connections: 0,
            refused: 0,
            refused_said: None,
            lan_at: None,
            door_at: None,
            closed: false,
        };
        Self(Arc::new(Its { who, desk, state: Mutex::new(state), idle, again }))
    }

    /// `start(address, port)`: listens on `address`, which must be of a home network or this device's own.
    ///
    /// # Errors
    ///
    /// It is not, or cannot be listened on.
    pub fn start(&self, address: IpAddr, port: u16) -> Result<SocketAddr, String> {
        if !lan(address) {
            return Err(format!("the remote listens on a private LAN address only, never {address}"));
        }
        let at = self.listen(SocketAddr::new(address, port), End::Lan)?;
        self.0.state().lan_at = Some(at);
        Ok(at)
    }

    /// `startDoorEnd()`: the end the Lounge's door hands a phone's connection to: this device alone, the same handshake, and
    /// never pairing. Once open, it is the same one again.
    ///
    /// # Errors
    ///
    /// It cannot be listened on.
    pub fn start_door_end(&self) -> Result<u16, String> {
        if let Some(port) = self.door_port() {
            return Ok(port);
        }
        let at = self.listen(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), End::Door)?;
        self.0.state().door_at = Some(at);
        Ok(at.port())
    }

    /// `port`: where it listens on the home network, once it does.
    #[must_use]
    pub fn port(&self) -> Option<u16> {
        self.0.state().lan_at.map(|at| at.port())
    }

    /// `doorPort`: where its door end listens, once it does.
    #[must_use]
    pub fn door_port(&self) -> Option<u16> {
        self.0.state().door_at.map(|at| at.port())
    }

    fn listen(&self, at: SocketAddr, end: End) -> Result<SocketAddr, String> {
        let (pins, admits) = (Arc::clone(&self.0), Arc::clone(&self.0));
        let config = identity::desk_end(
            Arc::clone(&self.0.who),
            Box::new(move |print| pins.pinned(print).is_some()),
            Box::new(move || {
                let now = admits.desk.now();
                end == End::Lan && admits.state().window.as_ref().is_some_and(|w| w.open(now))
            }),
        );
        let config = Arc::new(config.map_err(|why| why.to_string())?);
        let listener = TcpListener::bind(at).map_err(|why| why.to_string())?;
        let at = listener.local_addr().map_err(|why| why.to_string())?;
        let its = Arc::clone(&self.0);
        let name = if end == End::Door { "the remote's door end" } else { "the remote's door" };
        named(name, move || {
            loop {
                let came = listener.accept();
                if its.state().closed {
                    return;
                }
                match came {
                    // Nothing one connection brings ends the listening.
                    Ok((socket, from)) => admit(&its, &config, socket, from.ip(), end),
                    Err(_) => thread::sleep(Duration::from_millis(20)),
                }
            }
        })
        .map_err(|why| why.to_string())?;
        Ok(at)
    }

    /// `openWindow(address)`: the person's pairing window: its code's words, good for ten minutes and one phone.
    ///
    /// # Errors
    ///
    /// It does not listen yet, or the system gave no secret.
    pub fn open_window(&self, address: IpAddr) -> Result<String, String> {
        let port = self.port().ok_or("Open the door first.")?;
        let mut secret = [0; remote_pairing::SECRET_BYTES];
        identity::random(&mut secret)?;
        let window = remote_pairing::open(self.0.desk.now(), |_| secret.to_vec())?;
        let print = identity::fingerprint(self.0.who.certificate());
        let code = remote_pairing::qr(&address.to_string(), i32::from(port), &window.secret, &print);
        self.0.state().window = Some(window);
        Ok(code)
    }

    /// `closeWindow()`.
    pub fn close_window(&self) {
        self.0.state().window = None;
    }

    /// `windowLeft()`: the seconds the window has left; 0 when none is open.
    #[must_use]
    pub fn window_left(&self) -> i64 {
        let now = self.0.desk.now();
        self.0.state().window.as_ref().map_or(0, |w| w.seconds_left(now))
    }

    /// `revoke(fingerprint)`: a phone let go: its pin, its nonces and its connections, at once.
    ///
    /// # Errors
    ///
    /// Its pin could not be taken out of what is kept, so it may come back: its connections are closed all the same.
    pub fn revoke(&self, fingerprint: &str) -> Result<(), String> {
        let print = kotlin::lowercase(fingerprint);
        let kept = {
            // All under one lock, so that no connection of its comes in between.
            let mut state = self.0.state();
            let kept = self.0.desk.save(&remote_devices::revoke(&self.0.desk.devices(), &print));
            state.nonces.forget_phone(&print);
            let its: Vec<u64> = state.live.iter().filter(|(p, _)| *p == print).map(|(_, c)| *c).collect();
            for connection in its {
                state.shut(connection);
            }
            state.live.retain(|(p, _)| *p != print);
            kept
        };
        self.0.desk.log(match &kept {
            Ok(()) => "Remote: a phone was unpaired; its connections were closed.",
            Err(_) => "Remote: a phone's connections were closed, but it could not be unpaired.",
        });
        kept
    }

    /// `close()`: nobody more comes in, and whoever is in is let go of.
    pub fn close(&self) {
        let ends = {
            let mut state = self.0.state();
            state.closed = true;
            state.window = None;
            for (_, socket) in state.sockets.drain() {
                let _ = socket.shutdown(Shutdown::Both);
            }
            [state.lan_at.take(), state.door_at.take()]
        };
        for at in ends.into_iter().flatten() {
            // It waits for somebody and hears nothing else: one last knock from here, and it goes.
            let _ = TcpStream::connect_timeout(&at, KNOCK);
        }
    }
}

impl Drop for RemoteServer {
    fn drop(&mut self) {
        self.close();
    }
}

/// A connection given a place, and a thread.
fn admit(its: &Arc<Its>, config: &Arc<ServerConfig>, socket: TcpStream, from: IpAddr, end: End) {
    let Ok(copy) = socket.try_clone() else { return };
    // At the door end every connection comes from this device, by the Lounge's relay, which counts addresses itself.
    let source = if end == End::Door { String::new() } else { from.to_string() };
    let (connection, admitted) = {
        let mut state = its.state();
        if state.closed {
            return;
        }
        state.connections += 1;
        let connection = state.connections;
        let admitted = state.slots(end).admit(connection, &source);
        match admitted {
            Admit::In(evicted) => {
                state.sockets.insert(connection, copy);
                if let Some(old) = evicted {
                    state.shut(old);
                }
            }
            Admit::Refused => {}
        }
        (connection, admitted)
    };
    match admitted {
        Admit::Refused => return its.said("too many connections at once"),
        Admit::In(Some(_)) => its.said("unfinished handshakes gave up their places"),
        Admit::In(None) => {}
    }
    let place = Place { its: Arc::clone(its), connection, end };
    let config = Arc::clone(config);
    // A thread that cannot be had lets go of the connection with what it was given.
    let _ = named("a remote phone", move || serve(&place, &config, socket));
}

/// A connection's place, until it is let go of.
struct Place {
    its: Arc<Its>,
    connection: u64,
    end: End,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.its.state().ended(self.end, self.connection);
    }
}

fn serve(place: &Place, config: &Arc<ServerConfig>, socket: TcpStream) {
    let its = &place.its;
    let until = Instant::now() + HANDSHAKE;
    let _ = socket.set_nodelay(true);
    let begun = ServerConnection::new(Arc::clone(config))
        .map_err(io::Error::other)
        .and_then(|tls| Line::begin(Box::new(socket), Connection::Server(tls), until));
    let line = match begun {
        Ok(line) => line,
        Err(why) => {
            // One that only went away again is not worth a line.
            match why.kind() {
                io::ErrorKind::InvalidData => its.said("the connection failed: SSLHandshakeException"),
                io::ErrorKind::TimedOut => its.said("the connection failed: SocketTimeoutException"),
                _ => {}
            }
            return;
        }
    };
    let Some(certificate) = line.certificate() else { return };
    let print = identity::fingerprint(&certificate);
    let device = {
        // Its pin looked up and its connection put among the live ones at once: no letting go between can miss it.
        let mut state = its.state();
        let device = its.pinned(&print).filter(|_| state.sockets.contains_key(&place.connection));
        if device.is_some() {
            state.live.push((print.clone(), place.connection));
            state.slots(place.end).prove(&place.connection);
        }
        device
    };
    match device {
        Some(device) => {
            let nonces = remote_approval::connection(&print, place.connection as i64);
            talk(its, &device, &nonces, &line);
            its.state().nonces.forget(&nonces);
        }
        // Through the door a phone this desk has not pinned gets nothing: pairing is on the home network alone.
        None if place.end == End::Door => {
            its.log("an unpaired phone through the door: pairing is on the home network only");
        }
        None => pair(place, &print, &line, until),
    }
    line.close();
}

const PAIRED: &str = "Remote: a phone was paired";

/// An unpinned phone in the window: its request to pair and nothing else, then closed either way.
fn pair(place: &Place, print: &str, line: &Line, until: Instant) {
    let its = &place.its;
    let said = match line.next(&mut Heard::default(), remote_pairing::MOST, until) {
        Next::Line(said) => Some(said),
        Next::End => None,
        // Silent past its time, or broken off: no attempt, so that nobody closes the window by saying nothing.
        Next::Quiet => return its.log("the connection failed: SocketTimeoutException"),
        Next::Broken => return its.log("the connection failed: IOException"),
    };
    let request = said.as_deref().and_then(remote_pairing::request);
    let now = its.desk.now();
    let (answer, log) = {
        let mut state = its.state();
        // Its place is let go of before it is answered, so that its quick return never meets its own last connection.
        state.slots(place.end).ended(&place.connection);
        let refused = |why: String, closed: bool| {
            let ended = if closed { "; the pairing window closed" } else { "" };
            let log = remote_devices::log_line(None, false, &format!("{why}{ended}"));
            (one("refused", Element::string(why)), log)
        };
        if let Some(request) = request {
            let proof = identity::unbase64(&request.proof).unwrap_or_default();
            let known: Vec<String> = its.desk.devices().into_iter().map(|d| d.fingerprint).collect();
            match remote_pairing::attempt(state.window.as_mut(), now, print, &proof, &known) {
                Outcome::Refused { why, closed } => refused(why.to_string(), closed),
                Outcome::Paired(print) => {
                    state.window = None;
                    let phone = RemoteDevice {
                        name: request.name.clone(),
                        fingerprint: print,
                        approval_key: request.approval_key,
                        paired_at: now,
                        last_seen: 0,
                    };
                    // A full list is said, never "paired".
                    match remote_devices::pin(&its.desk.devices(), &phone) {
                        None => refused(format!("{} phones are paired: unpair one first", remote_devices::MOST), true),
                        // Nor is one the desk could not keep.
                        Some(all) if its.desk.save(&all).is_err() => refused(UNKEPT.to_string(), true),
                        Some(_) => (one("paired", Element::literal("true".to_string())), PAIRED.to_string()),
                    }
                }
            }
        } else {
            if let Some(window) = state.window.as_mut() {
                window.fail();
            }
            let closed = state.window.as_ref().is_some_and(|w| w.closed);
            refused("only a pairing request may come from an unpaired phone".to_string(), closed)
        }
    };
    its.desk.log(&log);
    if let Some(device) = its.pinned(print).filter(|_| log == PAIRED) {
        its.desk.paired(&device);
    }
    let _ = line.say(&answer);
}

/// A nonce of this connection's own.
fn issue(its: &Its, key: &str, line: &Line) -> Result<(), ()> {
    let mut random = [0; 16];
    // Without random numbers nothing is asked to be signed: the connection ends.
    identity::random(&mut random).map_err(|_| ())?;
    let nonce = its.state().nonces.issue(key, its.desk.now(), |_| random.to_vec());
    line.say(&one("nonce", Element::string(nonce))).map_err(|_| ())
}

/// `talk(…)`: a pinned phone: a nonce now and after each message; each message judged, then done. What changes at the desk
/// reaches it without its asking.
fn talk(its: &Its, device: &RemoteDevice, key: &str, line: &Line) {
    {
        let _one = its.state();
        let now = its.desk.now();
        let mut all = its.desk.devices();
        if let Some(its_own) = all.iter_mut().find(|d| d.fingerprint == device.fingerprint) {
            its_own.last_seen = now;
            // When it was last here is only told to the person.
            let _ = its.desk.save(&all);
        }
    }
    its.desk.log(&remote_devices::log_line(Some(device), true, ""));
    let mut shown = String::new();
    // A phone that only follows a run says nothing, so what the desk says counts, and while something goes it says its feed
    // again though nothing changed (B540): a phone that is gone does not take it, and its line ends there.
    let last = Cell::new(Instant::now());
    let mut show = || {
        let feed = its.desk.feed();
        let again = || last.get().elapsed() >= its.again && remote_notices::going(remote_feed::decode(&feed).as_ref());
        if !feed.is_empty() && (feed != shown || again()) {
            let said = line.say(&format!("{{\"feed\":{feed}}}"));
            shown = feed;
            last.set(Instant::now());
            return said.map_err(|_| ());
        }
        Ok(())
    };
    if issue(its, key, line).is_err() || show().is_err() {
        return;
    }
    let mut heard = Heard::default();
    loop {
        let said = match line.next(&mut heard, remote_messages::MOST, Instant::now() + FEED) {
            Next::End | Next::Broken => return,
            Next::Quiet if last.get().elapsed() >= its.idle => return,
            Next::Quiet => {
                if show().is_err() {
                    return;
                }
                continue;
            }
            Next::Line(said) => said,
        };
        last.set(Instant::now());
        let message = remote_messages::decode(&said);
        let refused = {
            let mut state = its.state();
            // Let go of while it was connected: nothing more is taken from it.
            if its.pinned(&device.fingerprint).is_none() {
                return;
            }
            match &message {
                None => Some(remote_messages::unreadable(&said).to_string()),
                Some(message) => {
                    let public = identity::unbase64(&device.approval_key).unwrap_or_default();
                    let check = |key: &[u8], data: &[u8], signature: &[u8]| identity::signed_by(key, data, signature);
                    let asked = Asked { device: key, public_key: &public, now: its.desk.now(), check: &check };
                    remote_messages::refusal(message, &its.desk.profiles(), &mut state.nonces, &asked)
                }
            }
        };
        let answer = match (message, refused) {
            (Some(message), None) => {
                // Let go of after it was judged: dropped, never done.
                if its.pinned(&device.fingerprint).is_none() {
                    return;
                }
                let done = its.desk.apply(device, &message);
                one("ok", Element::string(done.unwrap_or_else(|why| why)))
            }
            (_, refused) => {
                let why = refused.unwrap_or_default();
                its.desk.log(&remote_devices::log_line(Some(device), false, &why));
                one("refused", Element::string(why))
            }
        };
        if line.say(&answer).is_err() || issue(its, key, line).is_err() || show().is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;
    use crate::identity::Identity;

    struct Nobody;

    impl Desk for Nobody {
        fn devices(&self) -> Vec<RemoteDevice> {
            Vec::new()
        }

        fn save(&self, _: &[RemoteDevice]) -> Result<(), String> {
            Ok(())
        }

        fn profiles(&self) -> Vec<String> {
            Vec::new()
        }

        fn apply(&self, _: &RemoteDevice, _: &RemoteMessage) -> Result<String, String> {
            Err("nobody".into())
        }

        fn log(&self, _: &str) {}

        fn feed(&self) -> String {
            String::new()
        }

        fn now(&self) -> i64 {
            1_000
        }
    }

    fn server() -> RemoteServer {
        RemoteServer::new(Arc::new(Identity::make("A desk", 1_000).expect("made")), Box::new(Nobody))
    }

    /// Let go of, nothing the desk asked a phone to sign is good any more, on any of its connections; another phone's is.
    #[test]
    fn a_phone_let_go_leaves_no_nonce_behind() {
        let server = server();
        let (gone, stays) = ("ab".repeat(32), "cd".repeat(32));
        let keys = [(&gone, 1), (&gone, 2), (&stays, 3)].map(|(print, n)| remote_approval::connection(print, n));
        let issued = keys.clone().map(|key| server.0.state().nonces.issue(&key, 1_000, |_| key.clone().into_bytes()));
        server.revoke(&gone.to_uppercase()).expect("let go");
        let good = [0, 1, 2].map(|i| server.0.state().nonces.consume(&keys[i], &issued[i], 1_001));
        assert_eq!(good, [false, false, true]);
    }

    /// Whoever was at the door as it closed is not let in after: no place, no thread, and the line ends.
    #[test]
    fn one_who_came_as_it_closed_is_let_go_of() {
        let server = server();
        let its = Arc::clone(&server.0);
        let config = identity::desk_end(Arc::clone(&its.who), Box::new(|_| true), Box::new(|| true)).expect("a desk");
        let config = Arc::new(config);
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
        let comes = || {
            let phone = TcpStream::connect(door.local_addr().expect("its address")).expect("there");
            phone.set_read_timeout(Some(Duration::from_secs(5))).expect("a time");
            let (socket, from) = door.accept().expect("one");
            admit(&its, &config, socket, from.ip(), End::Lan);
            phone
        };
        let _open = comes();
        let held = || {
            let state = its.state();
            (state.lan.size(), state.sockets.len())
        };
        assert_eq!(held(), (1, 1), "open, it has a place");
        server.close();
        let mut late = comes();
        assert_eq!(held().1, 0, "it has none");
        assert_eq!(late.read(&mut [0]).expect("ended, not left waiting"), 0);
        assert!(server.port().is_none() && server.open_window(IpAddr::V4(Ipv4Addr::LOCALHOST)).is_err());
    }
}
