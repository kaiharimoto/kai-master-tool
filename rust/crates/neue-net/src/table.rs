//! Two apps at one duel over the local network (`DuelNet.kt`): messages, each a length in four bytes and so many of UTF-8,
//! over a plain TCP socket. It is `std::net`'s alone, beside the preview's one way out and never through it: no address of
//! [`HOSTS`](super::HOSTS) is asked here, and nothing is reached but the device a person's code names. It listens only from
//! [`open`] until the way out it gives is let go of.
//!
//! What it is given and gives is the standard library's own, so the pages, which reach no network themselves, take the
//! functions as they are.
//!
//! Nothing here reads what a message says. What a stranger sends is a line, or an end: never more than [`MAX`] bytes, and
//! never a line more once the link is let go of.

// One of the two files of the workspace that open a socket (`door.rs` is the other; the workspace refuses `std::net`'s
// everywhere else): the duel's table on a person's own network, which R7.3 asks of this crate.
#![allow(clippy::disallowed_types)]

use std::any::Any;
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, SocketAddrV4, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use crate::ends::{Carries as _, Ends};

/// `DuelLink.MAX`: the longest a message may be.
pub const MAX: usize = 8 * 1024 * 1024;
/// How long a table is looked for.
const DIAL: Duration = Duration::from_secs(6);
/// How long the last knock on a table's own door is waited for.
const KNOCK: Duration = Duration::from_millis(300);
/// How long what was already sent (a goodbye) has to go out before the socket closes.
const LAST_WORDS: Duration = Duration::from_millis(1500);

/// What a link is heard by: a message, or its end and why, which is told once and is the last of it. It may keep the link
/// waiting: nothing more is read until it comes back.
pub type Hears = Box<dyn FnMut(Result<String, String>) + Send>;
/// What a link is told: a message to send, or none, which closes it. Let go of, it closes too.
pub type Says = Box<dyn Fn(Option<String>)>;
/// A connection not yet spoken on, which [`talk`] alone can read.
pub type Socket = Box<dyn Any + Send>;
/// What a table's guests are handed to: each one's connection and address, or why no more will come.
pub type Guests = Box<dyn FnMut(Result<(Socket, String), String>) + Send>;

/// A table open to the local network: this device's address and the port the system chose, for the code, and what holds it
/// open, which closes it when it is let go of.
pub type Open = (String, u16, Box<dyn Any>);

/// What holds a table open.
struct Holds {
    port: u16,
    shut: Arc<AtomicBool>,
}

impl Drop for Holds {
    fn drop(&mut self) {
        self.shut.store(true, Ordering::SeqCst);
        // The listener waits for a guest and hears nothing else: one last knock from here, and it goes.
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), KNOCK);
    }
}

fn named(name: &str, does: impl FnOnce() + Send + 'static) -> Result<(), String> {
    let thread = thread::Builder::new().name(name.to_string()).spawn(does);
    thread.map(drop).map_err(|why| format!("no thread could be started: {why}"))
}

/// `DuelHosting.lanAddress()`: this device's address on the local network, a home network's before any other. The standard
/// library lists no interfaces, so the system is asked which of its addresses it would write from, and nothing is written.
pub fn lan_address() -> Option<Ipv4Addr> {
    let from = |to: [u8; 4]| {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
        socket.connect((Ipv4Addr::from(to), 9)).ok()?;
        match socket.local_addr().ok()? {
            SocketAddr::V4(at) => Some(*at.ip()),
            SocketAddr::V6(_) => None,
        }
    };
    // Out of the network, by an address kept for examples; and to each kind of home network, where there is no way out.
    let ways = [[192, 0, 2, 1], [192, 168, 0, 1], [192, 168, 1, 1], [10, 0, 0, 1], [172, 16, 0, 1]];
    let mut found: Vec<Ipv4Addr> = ways.into_iter().filter_map(from).collect();
    found.retain(|ip| !ip.is_loopback() && !ip.is_unspecified());
    found.sort_by_key(|ip| !ip.is_private());
    found.first().copied()
}

/// `DuelHosting.open()`: this device open to the local network for guests, each handed over as it connects. Why it cannot be,
/// or none when there is no network to open it on. On `port` where one is given and it is free: a table opened again.
pub fn open(guests: Guests, port: Option<u16>) -> Result<Option<Open>, String> {
    lan_address().map(|at| open_at(at, guests, port)).transpose()
}

/// [`open`], at an address already known.
pub fn open_at(at: Ipv4Addr, mut guests: Guests, port: Option<u16>) -> Result<Open, String> {
    let on = |port: u16| TcpListener::bind((Ipv4Addr::UNSPECIFIED, port));
    let same = port.and_then(|port| on(port).ok());
    let listener = same.map_or_else(|| on(0), Ok).map_err(|why| why.to_string())?;
    let port = listener.local_addr().map_err(|why| why.to_string())?.port();
    let shut = Arc::new(AtomicBool::new(false));
    let over = Arc::clone(&shut);
    named("a table on the network", move || {
        loop {
            let came = listener.accept();
            if over.load(Ordering::SeqCst) {
                return;
            }
            match came {
                Ok((socket, from)) => {
                    let _ = socket.set_nodelay(true);
                    crate::alive::asked_after(&socket);
                    guests(Ok((Box::new(socket), from.ip().to_string())));
                }
                // A guest gone before it was let in is no end of the table.
                Err(why) if why.kind() == io::ErrorKind::ConnectionAborted => {}
                Err(why) => return guests(Err(why.to_string())),
            }
        }
    })?;
    Ok((at.to_string(), port, Box::new(Holds { port, shut })))
}

/// `dial(table)`: a connection to the table a code names.
pub fn dial(host: &str, port: u16) -> Result<Socket, String> {
    let host: Ipv4Addr = host.parse().map_err(|_| format!("{host} is no address"))?;
    let socket =
        TcpStream::connect_timeout(&SocketAddrV4::new(host, port).into(), DIAL).map_err(|why| why.to_string())?;
    let _ = socket.set_nodelay(true);
    crate::alive::asked_after(&socket);
    Ok(Box::new(socket))
}

/// One message read.
fn read(from: &mut impl Read) -> io::Result<String> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let n = i32::from_be_bytes(length);
    let wrong = || io::Error::new(io::ErrorKind::InvalidData, format!("A message of {n} bytes"));
    let long = usize::try_from(n).ok().filter(|n| (1..=MAX).contains(n)).ok_or_else(wrong)?;
    // Room is made as it comes, never for what was only said to be coming.
    let mut bytes = Vec::new();
    if from.take(long as u64).read_to_end(&mut bytes)? < long {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn write(to: &mut impl Write, message: &str) -> io::Result<()> {
    let length = i32::try_from(message.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    to.write_all(&length.to_be_bytes())?;
    to.write_all(message.as_bytes())?;
    to.flush()
}

/// The closing of a link: once, however it comes about.
struct Closing {
    closed: Arc<AtomicBool>,
    socket: TcpStream,
    ends: Ends,
    says: Sender<String>,
    gone: std::sync::mpsc::Receiver<()>,
}

impl Closing {
    /// What was already sent goes out before the socket closes, and never takes more than a moment.
    fn close(self) {
        self.closed.store(true, Ordering::SeqCst);
        drop(self.says);
        let (gone, socket, ends) = (self.gone, self.socket, self.ends);
        let spare = ends.clone();
        let last = move || {
            if !matches!(gone.recv_timeout(LAST_WORDS), Err(RecvTimeoutError::Timeout)) {
                // The other side reads to the end of what was sent before it hears of the end.
                let _ = socket.shutdown(Shutdown::Write);
            }
            ends.shut();
        };
        if named("a link's end", last).is_err() {
            spare.shut();
        }
    }
}

/// `DuelLink`: one connection between two apps, heard from now on by `hears`; what is sent goes out in order, from a thread of
/// its own.
pub fn talk(socket: Socket, mut hears: Hears) -> Result<Says, String> {
    let socket = *socket.downcast::<TcpStream>().map_err(|_| "that is no connection".to_string())?;
    let copy = |socket: &TcpStream| socket.try_clone().map_err(|why| why.to_string());
    let (writes, ends) = (copy(&socket)?, Ends::of(copy(&socket)?, None));
    let (reads, fails) = (ends.clone(), ends.clone());
    let closed = Arc::new(AtomicBool::new(false));
    let (says, said) = channel::<String>();
    let (wrote, gone) = channel::<()>();
    let over = Arc::clone(&closed);
    named("what a link hears", move || {
        let mut from = BufReader::new(reads);
        loop {
            let read = read(&mut from);
            // A link closed on this side hears nothing more, what was read just before included.
            if over.load(Ordering::SeqCst) {
                return;
            }
            let last = read.is_err();
            hears(read.map_err(|why| why.to_string()));
            if last {
                return;
            }
        }
    })?;
    let write_all = move || {
        let _wrote = wrote;
        let mut to = BufWriter::new(writes);
        for message in said {
            // A write that failed ends the link: the socket closes, so what hears it wakes and says so.
            if write(&mut to, &message).is_err() {
                fails.shut();
                return;
            }
        }
    };
    if let Err(why) = named("what a link says", write_all) {
        ends.shut();
        return Err(why);
    }
    let link = Link(std::cell::RefCell::new(Some(Closing { closed, socket, ends, says, gone })));
    Ok(Box::new(move |message| link.say(message)))
}

/// A link's own end of it: closed when it is let go of.
struct Link(std::cell::RefCell<Option<Closing>>);

impl Link {
    fn say(&self, message: Option<String>) {
        match message {
            Some(message) => {
                if let Some(link) = &*self.0.borrow() {
                    let _ = link.says.send(message);
                }
            }
            None => self.close(),
        }
    }

    fn close(&self) {
        if let Some(link) = self.0.borrow_mut().take() {
            link.close();
        }
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        self.close();
    }
}
