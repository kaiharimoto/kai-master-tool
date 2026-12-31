//! `PhoneLink.kt`: the phone's end of the remote's line: a handshake pinned to its desk, one line of JSON a message. What
//! the desk shows goes to whoever asked for it as it comes; replies and nonces, to the message that waits for them. A
//! message that grants something is signed over the desk's last nonce, by whoever [`PhoneLink::send`] is handed: the
//! approval key, after its owner's own yes.

#![allow(clippy::disallowed_types)] // The phone's one connection, to the desk it is paired with.

use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::remote::remote_approval::{self, Approval};
use neue_core::ai::remote::remote_feed::{self, RemoteFeed};
use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_core::ai::remote::remote_pairing::{self, Code, Request};
use neue_core::json::{self, Element, Object};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, Connection};

use crate::ends::Carries;
use crate::line::{Heard, Line, Next};
use crate::{door_relay, identity};

/// `TIMEOUT_MS`: how long a desk is looked for, and each of its answers waited for.
pub const TIMEOUT: Duration = Duration::from_secs(10);
/// The longest line heard of a desk: a feed, and what it is wrapped in.
const LONGEST: usize = remote_feed::BYTES_MOST + 1_024;
/// How long the one who listens waits before it looks whether anybody is left to listen for.
const LOOK: Duration = Duration::from_mins(10);

/// `Reply`: the desk's answer to a message.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reply {
    /// What it said it did.
    pub ok: Option<String>,
    /// Why it refused.
    pub refused: Option<String>,
}

/// Who hears what the desk shows.
pub type Shown = Box<dyn FnMut(RemoteFeed) + Send>;
/// Signs what is asked of it, after its owner's yes: or why not.
pub type Signer<'a> = &'a mut dyn FnMut(&[u8]) -> Result<Vec<u8>, String>;

/// A line to the paired desk. Letting go of it closes it.
pub struct PhoneLink {
    line: Arc<Line>,
    inbox: Receiver<Object>,
    nonce: Option<String>,
    unanswered: bool,
}

impl std::fmt::Debug for PhoneLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PhoneLink")
    }
}

/// Closes a line from any thread, though another waits on it.
#[derive(Clone)]
pub struct Closes(Arc<Line>);

impl std::fmt::Debug for Closes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Closes")
    }
}

impl Closes {
    /// Closed: whoever waits for the desk is told so at once.
    pub fn close(&self) {
        self.0.close();
    }
}

const CLOSED: &str = "The desk closed the connection.";

/// `PhoneRemote.unreachable(why)`: nothing was sent, since the desk was not there.
#[must_use]
pub fn unreachable(why: &str) -> String {
    format!(
        "The desk did not answer ({why}). Is its door open in Settings › Assistant › Runs & usage › Remote, and \
         is this phone on the same network?"
    )
}

/// A handshake with the desk over what carries it.
fn shaken(under: Box<dyn Carries>, tls: &Arc<ClientConfig>, until: Instant) -> Result<Line, String> {
    // Its name is never looked at: the pin is the whole judgement, and none is sent.
    let nobody = ServerName::from(IpAddr::from([127, 0, 0, 1]));
    let client = ClientConnection::new(Arc::clone(tls), nobody).map_err(|why| why.to_string())?;
    Line::begin(under, Connection::Client(client), until).map_err(|why| why.to_string())
}

/// A socket to `address`, which a person's code named.
fn socket(address: &str, port: u16) -> Result<TcpStream, String> {
    let ip: IpAddr = address.parse().map_err(|_| format!("{address} is no address"))?;
    let socket = TcpStream::connect_timeout(&SocketAddr::new(ip, port), TIMEOUT).map_err(|why| why.to_string())?;
    let _ = socket.set_nodelay(true);
    Ok(socket)
}

fn object(line: &str) -> Option<Object> {
    match json::parse_strict(line) {
        Ok(Element::Object(o)) => Some(o),
        _ => None,
    }
}

fn said(o: &Object, key: &str) -> Option<String> {
    o.get(key).and_then(Element::content).map(ToString::to_string)
}

impl PhoneLink {
    /// `open(address, port, tls, onFeed)`: a line to the desk at `address`, which `tls` pins ([`identity::phone_end`]). It
    /// waits for the desk.
    ///
    /// # Errors
    ///
    /// Why there is none.
    pub fn open(address: &str, port: u16, tls: &Arc<ClientConfig>, shown: Shown) -> Result<Self, String> {
        let until = Instant::now() + TIMEOUT;
        Self::over(shaken(Box::new(socket(address, port)?), tls, until)?, shown)
    }

    /// `openThroughDoor(url, tls, onFeed)`: a line to the same desk through the Lounge's door at `url`, which the desk's feed
    /// named (`DoorThrottle.url`): the same handshake inside, so that the door and what is before it carry what they cannot read.
    ///
    /// # Errors
    ///
    /// Why there is none.
    pub fn open_through_door(url: &str, tls: &Arc<ClientConfig>, shown: Shown) -> Result<Self, String> {
        let until = Instant::now() + TIMEOUT;
        let under = door_relay::open(url, until)?;
        // The handshake inside has a time of its own.
        Self::over(shaken(under, tls, Instant::now() + TIMEOUT)?, shown)
    }

    fn over(line: Line, mut shown: Shown) -> Result<Self, String> {
        let line = Arc::new(line);
        let (to, inbox) = channel();
        let desk = Arc::clone(&line);
        let listening = move || {
            let mut heard = Heard::default();
            loop {
                match desk.next(&mut heard, LONGEST, Instant::now() + LOOK) {
                    Next::End | Next::Broken => return,
                    Next::Quiet => {}
                    Next::Line(line) => {
                        let Some(o) = object(&line) else { continue };
                        if let Some(feed) = o.get("feed") {
                            if let Some(feed) = remote_feed::decode(&json::to_text(feed)) {
                                shown(feed);
                            }
                        } else if to.send(o).is_err() {
                            return;
                        }
                    }
                }
            }
        };
        let name = thread::Builder::new().name("the remote's line".to_string());
        name.spawn(listening).map_err(|why| why.to_string())?;
        Ok(Self { line, inbox, nonce: None, unanswered: false })
    }

    /// What closes it while it is in use.
    #[must_use]
    pub fn closes(&self) -> Closes {
        Closes(Arc::clone(&self.line))
    }

    /// `unanswered`: a message was sent and not answered: whether the desk did it is not known.
    #[must_use]
    pub fn unanswered(&self) -> bool {
        self.unanswered
    }

    fn receive(&self) -> Result<Object, String> {
        use std::sync::mpsc::RecvTimeoutError as E;
        self.inbox.recv_timeout(TIMEOUT).map_err(|why| match why {
            E::Timeout => "The desk did not answer.".to_string(),
            E::Disconnected => CLOSED.to_string(),
        })
    }

    fn next_nonce(&self) -> Result<String, String> {
        said(&self.receive()?, "nonce").ok_or_else(|| "The desk issued no nonce.".to_string())
    }

    /// `send(m, now, sign)`: `message` to the desk, signed when it grants something, and its reply.
    ///
    /// # Errors
    ///
    /// It was not signed, or not answered: the line is to be opened again.
    pub fn send(&mut self, message: &RemoteMessage, now: i64, sign: Signer<'_>) -> Result<Reply, String> {
        self.unanswered = false;
        // Never signed when the desk could read it in two ways: refused here, as the desk would.
        if let Some(why) = remote_messages::ambiguity(message) {
            return Ok(Reply { refused: Some(why.to_string()), ok: None });
        }
        let nonce = match self.nonce.take() {
            Some(nonce) => nonce,
            None => self.next_nonce()?,
        };
        let mut message = message.clone();
        if let Some((kind, id)) = remote_messages::approves(&message) {
            let bytes = remote_approval::signed(kind, &id, &nonce, now)?;
            let signed = match sign(&bytes) {
                Ok(signed) => identity::base64(&signed),
                Err(why) => {
                    // Not signed, so not spent.
                    self.nonce = Some(nonce);
                    return Err(why);
                }
            };
            approve(&mut message, Approval { nonce, time: now, signature: signed });
        }
        let words = remote_messages::encode(&message).map_err(|why| format!("{why:?}"))?;
        self.unanswered = true;
        self.line.say(&words).map_err(|_| CLOSED.to_string())?;
        let reply = self.receive()?;
        self.unanswered = false;
        // The desk issues the next after each answer; what it answered stands though none comes.
        self.nonce = self.receive().ok().and_then(|next| said(&next, "nonce"));
        Ok(Reply { ok: said(&reply, "ok"), refused: said(&reply, "refused") })
    }
}

impl Drop for PhoneLink {
    fn drop(&mut self) {
        self.line.close();
    }
}

fn approve(message: &mut RemoteMessage, approval: Approval) {
    let its = match message {
        RemoteMessage::Stop(_) => return,
        RemoteMessage::Answer(m) => &mut m.approval,
        RemoteMessage::Start(m) => &mut m.approval,
        RemoteMessage::Review(m) => &mut m.approval,
        RemoteMessage::Feedback(m) => &mut m.approval,
        RemoteMessage::Schedule(m) => &mut m.approval,
        RemoteMessage::SwarmReverse(m) => &mut m.approval,
        RemoteMessage::SwarmReverseBatch(m) => &mut m.approval,
        RemoteMessage::SwarmSteer(m) => &mut m.approval,
        RemoteMessage::SwarmRoute(m) => &mut m.approval,
        RemoteMessage::SwarmClass(m) => &mut m.approval,
        RemoteMessage::SwarmStart(m) => &mut m.approval,
        RemoteMessage::Decide(m) => &mut m.approval,
    };
    *its = Some(approval);
}

/// `PhoneLink.pair(code, tls, name, certFingerprint, approvalPublic)`: pairs with the desk `code` names: proves that the code
/// was read, over this phone's own certificate, and gives its approval key's public half.
///
/// # Errors
///
/// Why it is not paired: in the desk's words when it had any, or [`remote_pairing::NOT_TAKEN`] where it hung up, which it does to
/// a phone it does not know once a code is used or its time is up.
pub fn pair(code: &Code, tls: &Arc<ClientConfig>, name: &str, print: &str, approval: &[u8]) -> Result<(), String> {
    let port = u16::try_from(code.port).map_err(|_| "the code's port is none".to_string())?;
    let not_taken = || remote_pairing::NOT_TAKEN.to_string();
    let until = Instant::now() + TIMEOUT;
    let socket = socket(&code.address, port).map_err(|why| unreachable(&why))?;
    let line = shaken(Box::new(socket), tls, until).map_err(|_| not_taken())?;
    let proof = identity::base64(&remote_pairing::proof(&code.secret, print));
    let request = Request { name: name.to_string(), proof, approval_key: identity::base64(approval) };
    let words = remote_pairing::encode(&request).map_err(|why| format!("{why:?}"))?;
    // Not taken by the socket is no more than hung up on, and what the desk said before it did is still to be heard.
    let _ = line.say(&words);
    let answer = line.next(&mut Heard::default(), LONGEST, Instant::now() + TIMEOUT);
    line.close();
    let Next::Line(answer) = answer else { return Err(not_taken()) };
    match object(&answer) {
        Some(o) if o.get("paired").is_some() => Ok(()),
        o => Err(o
            .and_then(|o| said(&o, "refused"))
            .filter(|why| why != remote_pairing::NO_WINDOW)
            .unwrap_or_else(not_taken)),
    }
}
