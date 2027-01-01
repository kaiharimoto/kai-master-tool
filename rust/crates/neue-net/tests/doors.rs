//! Damaged requests, frames and messages at the doors this computer opens: the app's own, the Lounge's with a browser's socket
//! behind it, a table between two people, and a paired phone's. Whatever comes, nothing falls on a thread of the app's, each request has one answer
//! at most, nobody without the key or the passcode hears more, and a whole request is answered afterwards as before.
//!
//! A short round runs with the tests. `NEUE_DOORS=<seconds a door> cargo test -p neue-net --test doors -- --ignored --nocapture`
//! knocks for as long as is asked, from `NEUE_SEED`.

#![allow(clippy::disallowed_types)] // Whoever knocks is this test.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::duel::lounge::lounge_auth;
use neue_core::duel::lounge::lounge_wire::{self, LoungeWire, MAX_IN};
use neue_core::kotlin::random::Random;
use neue_net::door::{self, Answer, Bounds, Head, Plain, Serves, There};
use neue_net::lounge_door::{self, Art, Behind};
use neue_net::{table, ws};

#[path = "doors/phone.rs"]
mod phone;

const SOON: Duration = Duration::from_secs(20);
/// The most the app's own door takes of a body, here.
const BODY: usize = 4_000;
const KEY: &str = "made-up-key";
const PASSCODE: &str = "a-quiet-night";
const SECRET: &str = "what only the one with the key hears";

/// What fell on any thread but this test's own, and where.
static FELL: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Bytes that mean something to a reader of requests or of frames.
const ODD: &[&[u8]] = &[
    b"\0",
    b"\r",
    b"\n",
    b"\r\n",
    b"\r\n\r\n",
    b" ",
    b":",
    b"\t",
    b"\xff",
    b"\xc3",
    b"\xf0\x9f\x98\x80",
    b"%",
    b"%00",
    b"%2e%2e%2f",
    b"%ff",
    b"../",
    b"//",
    b"?",
    b"#",
    b"@",
    b"[",
    b"]",
    b"[::1",
    b"HTTP/1.1",
    b"HTTP/9.9",
    b"GET ",
    b"Host: ",
    b"Host: x\r\n",
    b"Content-Length: 5\r\n",
    b"Content-Length: 0\r\n",
    b"Content-Length: -1\r\n",
    b"Content-Length: 18446744073709551616\r\n",
    b"Transfer-Encoding: chunked\r\n",
    b"Transfer-Encoding: gzip, chunked\r\n",
    b"Expect: 100-continue\r\n",
    b"Connection: keep-alive\r\n",
    b"Cookie: lounge=\r\n",
    b"0\r\n\r\n",
    b"ffffffffffffffff\r\n",
    b"+5\r\n",
    b"7fffffff\r\n",
    b"\x7f\xff\xff\xff",
    b"\xff\xff\xff\xff",
    b"\0\0\0\0",
    b"\x81\xfe\xff\xff",
    b"\x81\xff\xff\xff\xff\xff\xff\xff\xff\xff",
    b"\x81\xff\0\0\0\0\0\x01\0\0",
    b"\x88\x80\0\0\0\0",
    b"\x89\xfd",
    b"\x00\x80\0\0\0\0",
    b"\x01\x80\0\0\0\0",
];

fn below(dice: &mut Random, n: usize) -> usize {
    usize::try_from(dice.next_int_until(i32::try_from(n.max(1)).unwrap_or(i32::MAX))).unwrap_or(0)
}

/// `s` spoilt once.
fn spoilt(s: &[u8], all: &[Vec<u8>], dice: &mut Random) -> Vec<u8> {
    let from = below(dice, s.len() + 1);
    let to = (from + below(dice, 24)).min(s.len());
    let (before, cut, after) = (&s[..from], &s[from..to], &s[to..]);
    let odd = ODD[below(dice, ODD.len())];
    match below(dice, 9) {
        0 => [before, after].concat(),
        1 | 2 => [before, odd, after].concat(),
        3 | 4 => [before, odd, cut, after].concat(),
        5 => before.to_vec(),
        6 => {
            let mut out = s.to_vec();
            if let Some(b) = out.get_mut(from) {
                *b ^= 1 << below(dice, 8);
            }
            out
        }
        7 => [before, &cut.repeat(2 + below(dice, 200)), after].concat(),
        _ => {
            let other = &all[below(dice, all.len())];
            [before, &other[below(dice, other.len() + 1)..]].concat()
        }
    }
}

/// What is said back, to the end of it.
fn said_to(at: SocketAddr, words: &[u8]) -> Vec<u8> {
    let mut to = TcpStream::connect(at).expect("let in");
    to.set_read_timeout(Some(SOON)).expect("a time");
    // It may be answered, and let go of, before all of it is written.
    let _ = to.write_all(words);
    let _ = to.shutdown(Shutdown::Write);
    let (mut said, began) = (Vec::new(), Instant::now());
    let _ = to.read_to_end(&mut said);
    assert!(began.elapsed() < SOON, "no end to it: {:?}", shown(words));
    said
}

fn shown(words: &[u8]) -> String {
    format!("{} bytes: {:?}", words.len(), String::from_utf8_lossy(&words[..words.len().min(1_500)]))
}

fn has(all: &[u8], some: &[u8]) -> bool {
    all.windows(some.len()).any(|w| w == some)
}

/// The app's own door, asked with the key and without.
struct Keeps;

impl Serves for Keeps {
    fn judge(&self, head: &Head) -> Option<Answer> {
        assert!(!head.path.contains(['\r', '\n', ' ']), "a path of two lines");
        assert!(
            head.headers.iter().all(|(n, v)| !format!("{n}{v}").contains(['\r', '\n', '\0'])),
            "a header of two lines"
        );
        (head.header("x-key") != Some(KEY)).then(|| Answer::only(401))
    }

    fn answer(&self, head: &Head, body: Vec<u8>, _there: &There) -> Answer {
        assert_eq!(head.header("x-key"), Some(KEY), "answered with no key");
        assert!(body.len() <= BODY, "a body of {}", body.len());
        Answer { status: 200, headers: Vec::new(), body: SECRET.into() }
    }
}

fn own_requests() -> Vec<Vec<u8>> {
    let head = format!("Host: x\r\nX-Key: {KEY}\r\n");
    [
        format!("GET /mcp?a=b HTTP/1.1\r\n{head}\r\n"),
        format!("GET / HTTP/1.0\r\n{head}\r\n"),
        format!("POST /mcp HTTP/1.1\r\n{head}Content-Length: 14\r\n\r\n{{\"method\":\"x\"}}"),
        format!("POST /mcp HTTP/1.1\r\n{head}Expect: 100-continue\r\nContent-Length: 2\r\n\r\n{{}}"),
        format!("POST /mcp HTTP/1.1\r\n{head}Transfer-Encoding: chunked\r\n\r\n3;x=y\r\nabc\r\n0A\r\n0123456789\r\n0\r\nT: r\r\n\r\n"),
        "POST /mcp HTTP/1.1\r\nHost: x\r\nX-Key: another\r\nContent-Length: 2\r\n\r\n{}".to_string(),
    ]
    .map(String::into_bytes)
    .to_vec()
}

/// What stands behind the Lounge's door: a guest is told what they said, and what it was handed is held to what it may be.
#[derive(Default)]
struct House {
    here: Mutex<Vec<(u64, ws::Says)>>,
    heard: AtomicUsize,
    /// How many were let in to it.
    opened: AtomicUsize,
}

struct Doorman(Arc<House>, String);

impl Behind for Doorman {
    fn passcode(&self) -> Option<String> {
        Some(self.1.clone())
    }

    fn page(&self, path: &str) -> Option<Arc<Vec<u8>>> {
        assert!(!path.split(['/', '\\']).any(|p| p == ".."), "asked for a file by a way up: {path:?}");
        (path == "index.html").then(|| Arc::new(b"<!doctype html>".to_vec()))
    }

    fn cards(&self) -> (u64, Arc<Vec<u8>>) {
        (1, Arc::new(SECRET.into()))
    }

    fn art(&self, _original: bool, id: i32) -> Art {
        if id == 1001 { Art::Here(SECRET.into()) } else { Art::None }
    }

    fn opened(&self, guest: u64, says: ws::Says) {
        self.0.opened.fetch_add(1, Ordering::SeqCst);
        self.0.here.lock().expect("nobody fell").push((guest, says));
    }

    fn heard(&self, guest: u64, message: String) {
        assert!(message.len() <= MAX_IN && lounge_wire::decode(&message).is_some(), "no message of the Lounge's");
        self.0.heard.fetch_add(1, Ordering::SeqCst);
        if let Some((_, says)) = self.0.here.lock().expect("nobody fell").iter().find(|(id, _)| *id == guest) {
            says.say(&message);
        }
    }

    fn gone(&self, guest: u64) {
        self.0.here.lock().expect("nobody fell").retain(|(id, _)| *id != guest);
    }

    fn now(&self) -> i64 {
        1_700_000_000_000
    }
}

fn lounge_requests(port: u16) -> Vec<Vec<u8>> {
    let head = format!("Host: 127.0.0.1:{port}\r\n");
    [
        format!("GET / HTTP/1.1\r\n{head}Accept-Encoding: gzip\r\nConnection: close\r\n\r\n"),
        format!("GET /../a%2e%2e%2fb HTTP/1.1\r\n{head}Connection: close\r\n\r\n"),
        format!("GET /api/ping HTTP/1.1\r\n{head}Connection: close\r\n\r\n"),
        format!("GET /api/me HTTP/1.1\r\n{head}Cookie: lounge=ab; lounge_me=cd\r\nConnection: close\r\n\r\n"),
        format!("POST /api/keep HTTP/1.1\r\n{head}Cookie: lounge=ab\r\nContent-Length: 10\r\nConnection: close\r\n\r\nash0known1"),
        format!("GET /cards.json HTTP/1.1\r\n{head}Cookie: lounge=ab\r\nIf-None-Match: \"1\"\r\n\r\n"),
        format!("GET /art/small/1001 HTTP/1.1\r\n{head}Cookie: lounge=ab\r\n\r\n"),
        format!(
            "POST /api/enter HTTP/1.1\r\n{head}CF-Connecting-IP: 192.0.2.7\r\nCF-Visitor: {{\"scheme\":\"https\"}}\r\nContent-Length: 20\r\n\r\n{{\"passcode\":\"wrong\"}}"
        ),
        format!(
            "GET /ws HTTP/1.1\r\n{head}Upgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nOrigin: http://127.0.0.1:{port}\r\nCookie: lounge=ab\r\n\r\n"
        ),
    ]
    .map(String::into_bytes)
    .to_vec()
}

/// A frame as a browser writes it.
fn frame(first: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    match u16::try_from(body.len()) {
        Ok(n) if n < 126 => out.push(0x80 | n.to_be_bytes()[1]),
        Ok(n) => {
            out.push(0xfe);
            out.extend(n.to_be_bytes());
        }
        Err(_) => {
            out.push(0xff);
            out.extend((body.len() as u64).to_be_bytes());
        }
    }
    out.extend([1, 2, 3, 4]);
    out.extend(body.iter().zip([1, 2, 3, 4].iter().cycle()).map(|(b, m)| b ^ m));
    out
}

fn frames() -> Vec<Vec<u8>> {
    let decks = lounge_wire::encode(&LoungeWire::Decks).expect("a message").into_bytes();
    let (a, b) = decks.split_at(decks.len() / 2);
    // Its length said the longest way, which a small fault makes more than any computer has room for.
    let mut long = vec![0x81, 0xff];
    long.extend((decks.len() as u64).to_be_bytes());
    long.extend(&frame(0x81, &decks)[2..]);
    vec![
        long,
        frame(0x81, &decks),
        [frame(0x81, &decks), frame(0x89, b"there?"), frame(0x81, &decks)].concat(),
        [frame(0x01, a), frame(0x89, b""), frame(0x80, b), frame(0x81, &decks)].concat(),
        [frame(0x8a, b"yes"), frame(0x82, &decks), frame(0x81, b"[]"), frame(0x81, &decks)].concat(),
        [frame(0x81, &[b' '; 300]), frame(0x81, &decks), frame(0x88, &[3, 232])].concat(),
    ]
}

/// The passcode shown as a browser shows it, for the cookie.
fn enters(at: SocketAddr) -> String {
    let body = format!("{{\"passcode\":\"{PASSCODE}\"}}");
    let asked = format!(
        "POST /api/enter HTTP/1.1\r\nHost: {at}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let said = String::from_utf8(said_to(at, asked.as_bytes())).expect("words");
    let set = said.lines().find_map(|l| l.strip_prefix("Set-Cookie: ")).unwrap_or_else(|| panic!("not let in: {said}"));
    set.split(';').next().expect("a cookie").to_string()
}

/// A browser's socket opened with `cookie`, and `words` said through it; what came back after the handshake.
fn through(at: SocketAddr, cookie: &str, words: &[u8]) -> Vec<u8> {
    let hello = format!(
        "GET /ws HTTP/1.1\r\nHost: {at}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nOrigin: http://{at}\r\nCookie: {cookie}\r\n\r\n"
    );
    let said = said_to(at, &[hello.as_bytes(), words].concat());
    assert!(said.starts_with(b"HTTP/1.1 101 "), "no socket: {}", shown(&said));
    said
}

/// A length and the words, as two apps at a table send them.
fn message(words: &[u8]) -> Vec<u8> {
    [&u32::try_from(words.len()).expect("short").to_be_bytes(), words].concat()
}

fn nothing_fell(name: &str, at: &str) {
    let fell = FELL.lock().unwrap_or_else(PoisonError::into_inner).join("\n");
    assert!(fell.is_empty(), "{name}: {fell}\n  {at}");
}

/// `tries` with damaged words made of `all`, for as long as `lasts` and at least `least` times.
fn knocks(name: &str, all: &[Vec<u8>], (seed, lasts, least): (i64, Duration, usize), tries: impl Fn(&[u8])) {
    let mut dice = Random::new(seed);
    let (began, mut times) = (Instant::now(), 0);
    while times < least || began.elapsed() < lasts {
        let mut s = all[below(&mut dice, all.len())].clone();
        for _ in 0..=below(&mut dice, 4) {
            s = spoilt(&s, all, &mut dice);
        }
        tries(&s);
        nothing_fell(name, &shown(&s));
        times += 1;
    }
    println!("{name}: {times} times, {:?}", began.elapsed());
}

fn all_of_them(how: (i64, Duration, usize)) {
    let here = std::thread::current().id();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |what| {
        if std::thread::current().id() == here {
            before(what);
        } else {
            FELL.lock().unwrap_or_else(PoisonError::into_inner).push(what.to_string());
        }
    }));

    let bounds = Bounds { head: 8_000, body: BODY, within: Duration::from_secs(5), at_once: 8 };
    let own = door::open(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), bounds, Plain, Keeps).expect("a door");
    let whole = own_requests();
    let answered = || {
        for (n, asked) in whole.iter().enumerate() {
            let said = said_to(own.at(), asked);
            assert_eq!(has(&said, SECRET.as_bytes()), n + 1 < whole.len(), "{n}: {}", shown(&said));
        }
    };
    answered();
    knocks("the app's own door", &whole, how, |s| {
        let said = said_to(own.at(), s);
        let answers = said.windows(9).filter(|w| *w == b"HTTP/1.1 ").count();
        let bids = usize::from(has(&said, b"100 Continue"));
        assert!(answers <= 1 + bids, "{answers} answers to {}", shown(s));
        assert!(!has(&said, SECRET.as_bytes()) || has(s, KEY.as_bytes()), "heard without the key: {}", shown(s));
    });
    answered();

    let house = Arc::new(House::default());
    let doorman = Doorman(Arc::clone(&house), lounge_auth::hash(PASSCODE, &[3; 16], 10));
    let holds = lounge_door::open(Box::new(doorman), "doors", 0, false).expect("the Lounge's door");
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, holds.port));
    let cookie = enters(at);
    let cards = format!("GET /cards.json HTTP/1.1\r\nHost: {at}\r\nCookie: {cookie}\r\nConnection: close\r\n\r\n");
    let let_in = || {
        let said = said_to(at, cards.as_bytes());
        assert!(said.starts_with(b"HTTP/1.1 200 "), "no cards: {}", shown(&said));
    };
    let_in();
    knocks("the Lounge's door, by a stranger", &lounge_requests(holds.port), how, |s| {
        let said = said_to(at, s);
        assert!(!has(&said, SECRET.as_bytes()), "a stranger heard more: {}", shown(s));
        // A stranger's socket is answered with why it ends, and nobody behind the door hears of it.
        assert_eq!(house.opened.load(Ordering::SeqCst), 0, "a stranger let in: {}", shown(s));
    });
    let_in();

    let frames = frames();
    let heard = |words: &[u8]| {
        let before = house.heard.load(Ordering::SeqCst);
        through(at, &cookie, words);
        house.heard.load(Ordering::SeqCst) - before
    };
    let each: Vec<usize> = frames.iter().map(|f| heard(f)).collect();
    assert_eq!(each, [1, 1, 2, 2, 1, 1], "what a whole message is heard as");
    knocks("a browser's socket", &frames, (how.0, how.1, how.2 / 4), |s| {
        // The door says its last words for a moment after each, on a thread of its own.
        std::thread::sleep(Duration::from_millis(8));
        heard(s);
    });
    assert_eq!(heard(&frames[2]), 2);
    drop(holds);

    let (came, comes) = channel();
    let guests = Box::new(move |guest: Result<(table::Socket, String), String>| {
        came.send(guest.expect("somebody").0).expect("the table is there");
    });
    let (_, port, _open) = table::open_at(Ipv4Addr::LOCALHOST, guests, None).expect("a table");
    let port = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    // What the table hears of `words`, to the end of the link.
    let link_hears = |words: &[u8]| {
        let mut guest = TcpStream::connect(port).expect("let in");
        let (tells, told) = channel();
        let link = table::talk(
            comes.recv_timeout(SOON).expect("it came"),
            Box::new(move |words| {
                let _ = tells.send(words);
            }),
        );
        let _link = link.expect("a link");
        guest.write_all(words).expect("written");
        guest.shutdown(Shutdown::Write).expect("the end");
        let mut heard = 0;
        while let Ok(words) = told.recv_timeout(SOON).expect("no end to it") {
            assert!(words.len() <= table::MAX, "a message of {}", words.len());
            heard += 1;
        }
        heard
    };
    let messages = vec![
        message(b"{\"t\":\"hello\"}"),
        [message("\u{e9}".as_bytes()), message(b"[1,2]")].concat(),
        message(&[b'x'; 2_000]),
    ];
    assert_eq!(messages.iter().map(|m| link_hears(m)).collect::<Vec<_>>(), [1, 2, 1]);
    knocks("a table on the network", &messages, (how.0, how.1, how.2 / 4), |s| {
        link_hears(s);
    });
    assert_eq!(link_hears(&messages[1]), 2);

    phone::knocked(how);
}

#[test]
fn damaged_requests_bring_no_door_down() {
    all_of_them((7, Duration::ZERO, 1_200));
}

#[test]
#[ignore = "as long as is asked: NEUE_DOORS, seconds a door"]
fn damaged_requests_for_as_long_as_is_asked() {
    let of = |name: &str| std::env::var(name).ok().and_then(|n| n.parse::<u32>().ok());
    let seed = of("NEUE_SEED").unwrap_or(1);
    all_of_them((i64::from(seed), Duration::from_secs(of("NEUE_DOORS").unwrap_or(60).into()), 1));
}
