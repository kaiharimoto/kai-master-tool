//! The Lounge's door over real sockets of this computer (`LoungeServerTest`'s half of it): the passcode, the cookie, the
//! socket's checks, and what a stranger may send.

#![allow(clippy::disallowed_types, clippy::unwrap_used)]

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Barrier, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::duel::lounge::lounge_auth;
use neue_core::duel::lounge::lounge_gate::{FAILURES, HEADER, WINDOW_MS};
use neue_core::duel::lounge::lounge_probe;
use neue_core::duel::lounge::lounge_wire::{self, LoungeWire, MAX_IN};
use neue_net::lounge_door::{self as door, Art, Behind, EACH, Holds, MOST};
use neue_net::ws::Says;
use quick::quick;

const RIGHT: &str = "a-quiet-night";

/// The app behind the door: what it was told, and an answer in kind to every message.
#[derive(Default)]
struct House {
    passcode: Mutex<Option<String>>,
    heard: AtomicUsize,
    here: Mutex<Vec<(u64, Says)>>,
    gone: AtomicUsize,
    clock: AtomicI64,
    /// How often its cards changed.
    cards: AtomicU64,
    /// Where the phone's remote answers; 0 while no phone may come.
    remote: AtomicU64,
    /// Where those who asked wait for each other, just before their passcodes are checked.
    together: Mutex<Option<Arc<Barrier>>>,
    /// Whom browsers' cookies named as they opened.
    came: Mutex<Vec<String>>,
}

struct Doorman(Arc<House>);

impl Behind for Doorman {
    fn passcode(&self) -> Option<String> {
        let together = self.0.together.lock().unwrap().clone();
        if let Some(all) = together {
            all.wait();
        }
        self.0.passcode.lock().unwrap().clone()
    }

    fn page(&self, path: &str) -> Option<Arc<Vec<u8>>> {
        match path {
            "index.html" => Some(Arc::new(b"<!doctype html><title>The Lounge</title>".to_vec())),
            "a b/x.wasm" => Some(Arc::new(vec![7; 40_000])),
            // A house that would hand out anything it was asked for by its way up.
            up if up.contains("..") => Some(Arc::new(b"a secret".to_vec())),
            _ => None,
        }
    }

    fn cards(&self) -> (u64, Arc<Vec<u8>>) {
        let of = self.0.cards.load(Ordering::SeqCst);
        (of, Arc::new(format!("[{of}]").into_bytes()))
    }

    fn art(&self, original: bool, id: i32) -> Art {
        match id {
            1001 if original => Art::Here(b"large".to_vec()),
            1001 => Art::Here(b"small".to_vec()),
            1003 => Art::Later(Duration::from_millis(41_200)),
            _ => Art::None,
        }
    }

    fn knows(&self, token: &str) -> bool {
        token == "ash0known1"
    }

    fn came(&self, guest: u64, token: &str) {
        assert!(self.0.here.lock().unwrap().iter().all(|(id, _)| *id != guest), "it is said first");
        self.0.came.lock().unwrap().push(token.into());
    }

    fn opened(&self, guest: u64, says: Says) {
        self.0.here.lock().unwrap().push((guest, says));
    }

    fn heard(&self, guest: u64, message: String) {
        self.0.heard.fetch_add(1, Ordering::SeqCst);
        let here = self.0.here.lock().unwrap();
        here.iter().find(|(id, _)| *id == guest).unwrap().1.say(&message);
    }

    fn gone(&self, guest: u64) {
        self.0.here.lock().unwrap().retain(|(id, _)| *id != guest);
        self.0.gone.fetch_add(1, Ordering::SeqCst);
    }

    fn remote(&self) -> Option<u16> {
        u16::try_from(self.0.remote.load(Ordering::SeqCst)).ok().filter(|port| *port > 0)
    }

    fn now(&self) -> i64 {
        1_700_000_000_000 + self.0.clock.load(Ordering::SeqCst)
    }
}

fn opened() -> (Arc<House>, Holds) {
    let house = Arc::new(House::default());
    set(&house, RIGHT);
    let holds = door::open(Box::new(Doorman(Arc::clone(&house))), "door-test", 0, false).unwrap();
    (house, holds)
}

fn set(house: &House, passcode: &str) {
    *house.passcode.lock().unwrap() = Some(lounge_auth::hash(passcode, &[3; 16], 1000));
}

fn call(port: u16) -> TcpStream {
    let to = TcpStream::connect(("127.0.0.1", port)).unwrap();
    to.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    to
}

struct Got {
    status: u16,
    head: String,
    body: Vec<u8>,
}

impl Got {
    fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().find_map(|l| l.split_once(": ").filter(|(n, _)| n.eq_ignore_ascii_case(name))).map(|(_, v)| v)
    }
}

fn head_of(from: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut byte = [0];
    while !head.ends_with(b"\r\n\r\n") {
        from.read_exact(&mut byte).unwrap();
        head.push(byte[0]);
    }
    String::from_utf8(head).unwrap()
}

fn read_one(from: &mut TcpStream) -> Got {
    let head = head_of(from);
    let mut got = Got { status: head[9..12].parse().unwrap(), head, body: Vec::new() };
    got.body = vec![0; got.header("Content-Length").map_or(0, |n| n.parse().unwrap())];
    from.read_exact(&mut got.body).unwrap();
    got
}

fn ask(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &str) -> Got {
    let mut to = call(port);
    let mut text = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n", body.len());
    for (name, value) in headers {
        text += &format!("{name}: {value}\r\n");
    }
    to.write_all((text + "\r\n" + body).as_bytes()).unwrap();
    read_one(&mut to)
}

fn get(port: u16, path: &str, headers: &[(&str, &str)]) -> Got {
    ask(port, "GET", path, headers, "")
}

fn enter(port: u16, code: &str, visitor: Option<&str>) -> Got {
    let from: Vec<(&str, &str)> = visitor.iter().map(|v| (HEADER, *v)).collect();
    ask(port, "POST", "/api/enter", &from, &format!("{{\"passcode\":\"{code}\"}}"))
}

fn cookie(port: u16, code: &str) -> String {
    let got = enter(port, code, None);
    assert_eq!(got.status, 204);
    got.header("Set-Cookie").unwrap().split(';').next().unwrap().to_string()
}

/// A friend's browser, as far as its socket goes.
struct Friend(TcpStream);

impl Friend {
    fn new(port: u16, cookie: &str, origin: &str) -> Self {
        Self::at("/ws", port, cookie, origin)
    }

    fn at(path: &str, port: u16, cookie: &str, origin: &str) -> Self {
        let mut to = call(port);
        let asked = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: keep-alive, Upgrade\r\n\
             Sec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nOrigin: {origin}\r\n\
             Cookie: other=1; {cookie}\r\n\r\n"
        );
        to.write_all(asked.as_bytes()).unwrap();
        let head = head_of(&mut to);
        assert!(head.starts_with("HTTP/1.1 101 ") && head.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="), "{head}");
        Friend(to)
    }

    fn send(&mut self, first: u8, body: &[u8]) -> bool {
        let mut frame = vec![first];
        match u16::try_from(body.len()) {
            Ok(n) if n < 126 => frame.push(0x80 | n.to_be_bytes()[1]),
            Ok(n) => {
                frame.push(0xfe);
                frame.extend(n.to_be_bytes());
            }
            Err(_) => {
                frame.push(0xff);
                frame.extend(u64::try_from(body.len()).unwrap().to_be_bytes());
            }
        }
        frame.extend([1, 2, 3, 4]);
        frame.extend(body.iter().zip([1, 2, 3, 4].iter().cycle()).map(|(b, m)| b ^ m));
        self.0.write_all(&frame).is_ok()
    }

    /// The next frame's first byte and body; none at the connection's end.
    fn hear(&mut self) -> Option<(u8, Vec<u8>)> {
        let mut two = [0; 2];
        self.0.read_exact(&mut two).ok()?;
        let length = match two[1] {
            126 => {
                let mut n = [0; 2];
                self.0.read_exact(&mut n).ok()?;
                usize::from(u16::from_be_bytes(n))
            }
            127 => {
                let mut n = [0; 8];
                self.0.read_exact(&mut n).ok()?;
                usize::try_from(u64::from_be_bytes(n)).ok()?
            }
            n => usize::from(n),
        };
        let mut body = vec![0; length];
        self.0.read_exact(&mut body).ok()?;
        Some((two[0], body))
    }

    /// Why it was let go of: the goodbye's code, or 0 at an end with none.
    fn closed(&mut self) -> u16 {
        loop {
            match self.hear() {
                Some((0x88, body)) => return u16::from_be_bytes([body[0], body[1]]),
                Some(_) => {}
                None => return 0,
            }
        }
    }
}

fn decks() -> Vec<u8> {
    lounge_wire::encode(&LoungeWire::Decks).unwrap().into_bytes()
}

fn soon(what: &str, is: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_mins(1);
    while !is() {
        assert!(Instant::now() < until, "{what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn own(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

#[test]
fn the_passcode_lets_in_and_guesses_wait() {
    let (house, holds) = opened();
    let port = holds.port;
    let wrong = enter(port, "not-it", None);
    assert_eq!((wrong.status, wrong.header("Set-Cookie")), (403, None));
    let got = enter(port, RIGHT, None);
    let set = got.header("Set-Cookie").unwrap();
    assert!(
        set.starts_with("lounge=") && set.contains("; HttpOnly; SameSite=Strict; ") && !set.contains("Secure"),
        "{set}"
    );
    assert!(set.contains(&format!("; Max-Age={}", neue_core::duel::lounge::lounge_gate::MAX_AGE_MS / 1000)), "{set}");
    // Through the tunnel the cookie goes back over https alone.
    let body = format!("{{\"passcode\":\"{RIGHT}\"}}");
    let through = ask(port, "POST", "/api/enter", &[("CF-Visitor", "{\"scheme\":\"https\"}")], &body);
    assert!(through.header("Set-Cookie").unwrap().ends_with("; Secure"));
    let through = ask(port, "POST", "/api/enter", &[("X-Forwarded-Proto", "https")], &body);
    assert!(through.header("Set-Cookie").unwrap().ends_with("; Secure"));
    // A right one clears the count; then six wrong ones make the address wait, even for the right one.
    for n in 0..6 {
        enter(port, &format!("wrong-{n}"), None);
    }
    assert_eq!(enter(port, RIGHT, None).status, 429);
    // Without a passcode set there is nothing to guess.
    *house.passcode.lock().unwrap() = None;
    house.clock.store(WINDOW_MS * 10, Ordering::SeqCst);
    assert_eq!(enter(port, "", None).status, 503);
}

/// What a friend is known by is guessed by nobody, and is no other's.
#[test]
fn every_visit_has_a_word_of_its_own() {
    let (_house, holds) = opened();
    let words = [cookie(holds.port, RIGHT), cookie(holds.port, RIGHT)];
    let plain = words.each_ref().map(|word| word.trim_start_matches("lounge=").to_string());
    assert!(plain[0] != plain[1] && plain[0].len() >= 40, "{plain:?}");
    let kinds = |word: &str| word.chars().collect::<std::collections::BTreeSet<_>>().len();
    assert!(plain.iter().all(|word| kinds(word) > 6), "{plain:?}");
}

#[test]
fn a_right_passcode_lets_go_of_the_wrong_ones_before_it() {
    let (_house, holds) = opened();
    for _ in 0..3 {
        for n in 0..5 {
            assert_eq!(enter(holds.port, &format!("wrong-{n}"), None).status, 403);
        }
        assert_eq!(enter(holds.port, RIGHT, None).status, 204);
    }
}

/// Only where it was asked to be is it there for the rest of the network.
#[cfg(target_os = "linux")]
#[test]
fn a_door_for_this_computer_is_at_its_own_address_alone() {
    for lan in [false, true] {
        let house = Arc::new(House::default());
        let holds = door::open(Box::new(Doorman(house)), "door-test", 0, lan).unwrap();
        assert_eq!(TcpStream::connect(("127.0.0.2", holds.port)).is_ok(), lan);
    }
}

/// It answers on the network too from the moment that is wanted: whoever is in it stays, and both are shut with it (B1721).
#[cfg(target_os = "linux")]
#[test]
fn a_door_that_is_open_is_opened_to_the_network_as_well() {
    let (_house, holds) = opened();
    let port = holds.port;
    let here = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let taken = std::net::TcpListener::bind(("127.0.0.2", port)).unwrap();
    assert!(holds.answers_at([127, 0, 0, 2].into()).is_err(), "another program's");
    drop(taken);
    holds.answers_at([127, 0, 0, 2].into()).unwrap();
    holds.answers_at([127, 0, 0, 2].into()).unwrap();
    assert!(TcpStream::connect(("127.0.0.2", port)).is_ok());
    assert_eq!(enter(port, RIGHT, None).status, 204);
    // Carried to another network, the computer has another address, and nobody holds the one it had: nobody can knock there to wake whoever
    // waited at it.
    holds.answers_at([127, 0, 0, 3].into()).unwrap();
    assert!(TcpStream::connect(("127.0.0.3", port)).is_ok() && TcpStream::connect(("127.0.0.2", port)).is_err());
    drop(std::net::TcpListener::bind(("127.0.0.2", port)).expect("it is free at once"));
    drop(here);
    drop(holds);
    drop(std::net::TcpListener::bind(("127.0.0.3", port)).expect("and this one as the door is shut"));
}

#[test]
fn a_fresh_address_for_every_guess_buys_no_fresh_guesses() {
    let (_house, holds) = opened();
    let most = FAILURES;
    let codes: Vec<u16> = (0..most + 10)
        .map(|n| enter(holds.port, &format!("wrong-{n}"), Some(&format!("203.0.113.{}", n + 1))).status)
        .collect();
    assert!(codes[..most].iter().all(|c| *c == 403) && codes[most..].iter().all(|c| *c == 429), "{codes:?}");
    let right = enter(holds.port, RIGHT, Some("198.51.100.9"));
    let waits: i64 = right.header("Retry-After").unwrap().parse().unwrap();
    assert!(right.status == 429 && (1..=WINDOW_MS / 1000).contains(&waits), "{waits}");
}

#[test]
fn no_more_is_read_of_a_passcode_than_one_could_be() {
    let (_house, holds) = opened();
    let port = holds.port;
    let body = format!("{{\"passcode\":\"{RIGHT}\"}}");
    let long = |n: usize| ask(port, "POST", "/api/enter", &[], &format!("{body:<n$}")).status;
    assert_eq!([long(1024), long(1025)], [204, 413]);
    // One said to be a gigabyte is answered when a line of it has come.
    let mut to = call(port);
    let head = format!("POST /api/enter HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n", 1024 * 1024 * 1024);
    to.write_all((head + &" ".repeat(1025)).as_bytes()).unwrap();
    assert_eq!(read_one(&mut to).status, 413);
    // One of no stated length, or of a length that is none, is not read.
    for header in ["Transfer-Encoding: chunked", "Content-Length: -1", "Content-Length: 99999999999999999999999"] {
        let mut to = call(port);
        to.write_all(format!("POST /api/enter HTTP/1.1\r\n{header}\r\n\r\n").as_bytes()).unwrap();
        assert_eq!(read_one(&mut to).status, 400, "{header}");
    }
    assert_eq!(enter(port, RIGHT, None).status, 204, "none of it was counted as a guess");
}

#[test]
fn nothing_is_told_before_the_passcode() {
    let (house, holds) = opened();
    let port = holds.port;
    for path in ["/cards.json", "/art/s/1001.jpg", "/art/f/1001.jpg", "/art/f/7.jpg", "/api/me"] {
        let got = get(port, path, &[("Cookie", "lounge=0000")]);
        assert_eq!((got.status, got.body.len()), (401, 0), "{path}");
    }
    let mine = cookie(port, RIGHT);
    let mine = [("Cookie", mine.as_str())];
    assert_eq!(get(port, "/api/me", &mine).status, 204);
    assert_eq!(get(port, "/art/s/1001.jpg", &mine).body, b"small");
    assert_eq!(get(port, "/art/f/1001.jpg", &mine).body, b"large");
    // Not now is another thing than never: a page asks for that one again (LATER 47).
    let later = get(port, "/art/s/1003.jpg", &mine);
    assert_eq!((later.status, later.header("Retry-After")), (503, Some("42")));
    for path in ["/art/s/1002.jpg", "/art/s/-1.jpg", "/art/s/x.jpg", "/art/s/1001.png", "/art/1001.jpg", "/art/"] {
        assert_eq!(get(port, path, &mine).status, 404, "{path}");
    }
    let cards = get(port, "/cards.json", &mine);
    assert_eq!(
        (cards.status, cards.header("Content-Encoding"), unpacked(&cards.body)),
        (200, Some("gzip"), b"[0]".to_vec())
    );
    // Unchanged, they are not sent again; and never told of to who is not let in.
    let tag = cards.header("ETag").expect("a tag");
    let again = get(port, "/cards.json", &[mine[0], ("If-None-Match", tag)]);
    assert_eq!((again.status, again.body.len()), (304, 0));
    // A tunnel may say the tag weakly, or among others; one that only looks like it is another.
    let asked = [("W/", 304), ("\"x\", W/", 304), ("X/", 200)].map(|(before, is)| (format!("{before}{tag}"), is));
    for (asks, status) in asked.into_iter().chain([("*".to_string(), 304)]) {
        assert_eq!(get(port, "/cards.json", &[mine[0], ("If-None-Match", &asks)]).status, status, "{asks}");
    }
    assert_eq!(get(port, "/cards.json", &[("If-None-Match", tag)]).status, 401);
    // Packed once for what they are, and anew when they change.
    house.cards.store(7, Ordering::SeqCst);
    assert_eq!(unpacked(&get(port, "/cards.json", &[mine[0], ("If-None-Match", tag)]).body), b"[7]");
}

/// What a browser makes of a packed body, its header and its two sums read too.
fn unpacked(gzip: &[u8]) -> Vec<u8> {
    let (body, sums) = gzip[10..].split_at(gzip.len() - 18);
    let bytes = miniz_oxide::inflate::decompress_to_vec(body).unwrap();
    assert_eq!(&sums[4..], u32::try_from(bytes.len()).unwrap().to_le_bytes());
    bytes
}

#[test]
fn a_packed_bodys_sum_is_the_standards() {
    let packed = door::gzip(b"123456789");
    assert_eq!(packed[packed.len() - 8..][..4], 0xcbf4_3926_u32.to_le_bytes());
}

#[test]
fn the_page_is_sent_packed_once_and_unchanged_after() {
    let (_house, holds) = opened();
    let port = holds.port;
    assert!(get(port, "/", &[]).body.ends_with(b"<title>The Lounge</title>"));
    let packed = get(port, "/a%20b/x.wasm", &[("Accept-Encoding", "gzip, br")]);
    assert_eq!(packed.header("Content-Type"), Some("application/wasm"));
    assert!(packed.body.len() < 1000 && unpacked(&packed.body) == vec![7; 40_000]);
    let again = get(port, "/a%20b/x.wasm", &[("If-None-Match", packed.header("ETag").unwrap())]);
    assert_eq!((again.status, again.header("ETag")), (304, packed.header("ETag")));
    for path in ["/../secret", "/a/%2e%2e/index.html", "/a/..%5cindex.html", "//index.html", "/nothing"] {
        assert_eq!(get(port, path, &[]).status, 404, "{path}");
    }
    // One connection carries one after another.
    let mut to = call(port);
    for _ in 0..3 {
        to.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!(read_one(&mut to).status, 200);
    }
}

#[test]
fn the_address_is_tested_by_a_nonce_and_not_without_end() {
    let (_house, holds) = opened();
    let codes: Vec<u16> = (0..21).map(|_| get(holds.port, "/api/ping?n=abc", &[]).status).collect();
    assert!(codes[..20].iter().all(|c| *c == 200) && codes[20] == 429, "{codes:?}");
    let other = get(holds.port, "/api/ping?n=abc", &[(HEADER, "203.0.113.5")]);
    assert_eq!(String::from_utf8(other.body).unwrap(), lounge_probe::answer("abc", "door-test"));
}

#[test]
fn a_socket_without_the_cookie_or_from_another_site_is_turned_away() {
    let (house, holds) = opened();
    let port = holds.port;
    let mine = cookie(port, RIGHT);
    for (cookie, origin) in [
        ("x=1", own(port)),
        (&mine, "https://evil.example".to_string()),
        (&mine, "null".to_string()),
        (&mine, format!("http://127.0.0.1.evil.example:{port}")),
        (&mine, format!("http://127.0.0.1@evil.example:{port}")),
    ] {
        assert_eq!(Friend::new(port, cookie, &origin).closed(), 1008, "{origin}");
    }
    assert!(house.here.lock().unwrap().is_empty());
}

/// The page of an app before this one knows no other word than the door's own: let go of without one, it said that the connection
/// had closed, however often it was told to join again.
#[test]
fn a_page_of_before_that_is_not_known_is_told_to_reload() {
    let (_house, holds) = opened();
    let port = holds.port;
    let mut before = Friend::new(port, "x=1", &own(port));
    let (_, words) = before.hear().expect("a word first");
    let words = lounge_wire::decode(std::str::from_utf8(&words).unwrap()).expect("a message");
    let LoungeWire::Rejected(why) = words else { panic!("{words:?}") };
    assert!(why.reason.contains("Reload") && before.closed() == 1008, "{}", why.reason);
    // One that asks for the passcode itself is told by the code alone, and so is another site's, which is told nothing.
    let (code, _) = Friend::at("/ws?asks", port, "x=1", &own(port)).hear().expect("the goodbye");
    let (other, _) = Friend::new(port, "x=1", "https://evil.example").hear().expect("the goodbye");
    assert_eq!((code, other), (0x88, 0x88));
}

#[test]
fn a_message_goes_in_and_its_answer_comes_back_whole_or_in_pieces() {
    let (house, holds) = opened();
    let mine = cookie(holds.port, RIGHT);
    let mut ash = Friend::new(holds.port, &mine, &own(holds.port));
    let wire = decks();
    ash.send(0x81, &wire);
    assert_eq!(ash.hear(), Some((0x81, wire.clone())));
    // In two frames, with a sign of life asked between them.
    ash.send(0x01, &wire[..4]);
    ash.send(0x89, b"here?");
    ash.send(0x80, &wire[4..]);
    assert_eq!(ash.hear(), Some((0x8a, b"here?".to_vec())));
    assert_eq!(ash.hear(), Some((0x81, wire)));
    ash.send(0x88, &1000_u16.to_be_bytes());
    assert_eq!(ash.closed(), 1000);
    soon("it was said to be gone", || house.gone.load(Ordering::SeqCst) == 1);
}

/// A phone at the door, with what it says beside its asking.
fn phone(port: u16, more: &str) -> Friend {
    let mut to = call(port);
    let asked = format!(
        "GET /remote HTTP/1.1\r\nHost: x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n{more}\r\n"
    );
    to.write_all(asked.as_bytes()).unwrap();
    assert!(head_of(&mut to).starts_with("HTTP/1.1 101 "));
    Friend(to)
}

#[test]
fn a_phone_is_carried_to_the_desk_while_it_may_come_and_never_a_page() {
    let (house, holds) = opened();
    let port = holds.port;
    assert_eq!(phone(port, "").closed(), 1008, "no phone may come");
    // A made-up remote that says everything back.
    let desk = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    house.remote.store(u64::from(desk.local_addr().unwrap().port()), Ordering::SeqCst);
    let came = Arc::new(AtomicUsize::new(0));
    let counts = Arc::clone(&came);
    thread::spawn(move || {
        for mut one in desk.incoming().flatten() {
            counts.fetch_add(1, Ordering::SeqCst);
            thread::spawn(move || std::io::copy(&mut one.try_clone().unwrap(), &mut one));
        }
    });
    assert_eq!(phone(port, "Origin: https://duel.example\r\n").closed(), 1008, "a page is no phone");
    assert_eq!(came.load(Ordering::SeqCst), 0, "and nothing of it reached the desk");
    let mut mine = phone(port, "");
    mine.send(0x82, b"\x16\x03\x01 not read here");
    assert_eq!(mine.hear(), Some((0x82, b"\x16\x03\x01 not read here".to_vec())));
    // A crowd of strangers lets no phone go, and one address has two at once.
    let crowd: Vec<TcpStream> = (0..MOST + 8).map(|_| call(port)).collect();
    let mut second = phone(port, "");
    // It is told that it may talk before it is counted: heard by the desk, it has been.
    second.send(0x82, b"through");
    assert_eq!(second.hear(), Some((0x82, b"through".to_vec())));
    assert_eq!(phone(port, "").closed(), 1013);
    for one in [&mut mine, &mut second] {
        one.send(0x82, b"still here");
        assert_eq!(one.hear(), Some((0x82, b"still here".to_vec())));
    }
    drop(crowd);
    drop(second);
    soon("its place is given back", || {
        let mut one = phone(port, &format!("{HEADER}: 198.51.100.7\r\n"));
        one.send(0x82, b"x") && one.hear() == Some((0x82, b"x".to_vec()))
    });
    drop(holds);
    assert_ne!(mine.hear().map(|(first, _)| first), Some(0x82), "the door shut ends it");
}

#[test]
fn a_new_passcode_is_asked_of_everyone() {
    let (house, holds) = opened();
    let port = holds.port;
    let old = cookie(port, RIGHT);
    let mut ash = Friend::new(port, &old, &own(port));
    ash.send(0x81, &decks());
    ash.hear().unwrap();
    set(&house, "another-night");
    assert_eq!(get(port, "/api/me", &[("Cookie", &old)]).status, 401);
    ash.send(0x81, &decks());
    ash.closed();
    assert_eq!(house.heard.load(Ordering::SeqCst), 1, "nothing more was heard of it");
    assert_eq!(get(port, "/api/me", &[("Cookie", &cookie(port, "another-night"))]).status, 204);
}

#[test]
fn a_flood_is_let_go_of_and_the_socket_is_not() {
    let (house, holds) = opened();
    let mine = cookie(holds.port, RIGHT);
    let mut ash = Friend::new(holds.port, &mine, &own(holds.port));
    for _ in 0..2000 {
        assert!(ash.send(0x81, &decks()));
    }
    ash.send(0x81, b"no message");
    ash.send(0x82, &[0xff, 0xfe]);
    ash.send(0x89, b"still here");
    while ash.hear().unwrap() != (0x8a, b"still here".to_vec()) {}
    let heard = house.heard.load(Ordering::SeqCst);
    assert!((40..200).contains(&heard), "{heard}");
    thread::sleep(Duration::from_millis(200));
    ash.send(0x81, &decks());
    assert_eq!(ash.hear().unwrap().0, 0x81, "and is heard again once it slows down");
}

#[test]
fn a_message_that_goes_deep_ends_nothing() {
    let (house, holds) = opened();
    let mine = cookie(holds.port, RIGHT);
    let mut ash = Friend::new(holds.port, &mine, &own(holds.port));
    for deep in ["[", "{\"t\":", "{\"t\":\"table\",\"wire\":{\"t\":\"intent\",\"actions\":["] {
        ash.send(0x81, deep.repeat(200_000 / deep.len()).as_bytes());
        let closed = deep.repeat(4000) + "1" + &"]".repeat(4000);
        ash.send(0x81, closed.as_bytes());
    }
    let body = "[".repeat(1000);
    assert_eq!(ask(holds.port, "POST", "/api/enter", &[], &body).status, 403);
    ash.send(0x81, &decks());
    assert_eq!(ash.hear().unwrap().0, 0x81);
    assert_eq!(house.heard.load(Ordering::SeqCst), 1);
}

#[test]
fn what_is_too_long_or_no_frame_ends_the_socket() {
    let (house, holds) = opened();
    let mine = cookie(holds.port, RIGHT);
    let friend = || Friend::new(holds.port, &mine, &own(holds.port));
    let long = vec![b' '; MAX_IN + 1];
    let mut whole = friend();
    whole.send(0x81, &long);
    let mut pieces = friend();
    pieces.send(0x01, &long[..MAX_IN]);
    pieces.send(0x80, b"  ");
    // Said to be as long as a frame can be said to be; never made room for.
    let mut said = friend();
    said.0.write_all(&[0x81, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0]).unwrap();
    let mut bare = friend();
    bare.0.write_all(&[0x81, 1, b'x']).unwrap();
    let mut half = friend();
    half.send(0x80, b" ");
    let mut inside = friend();
    inside.send(0x01, b"{");
    inside.send(0x81, &decks());
    let mut parted = friend();
    parted.send(0x09, b"he");
    let mut packed = friend();
    packed.send(0xc1, b"x");
    for mut one in [whole, pieces, said, bare, half, inside, parted, packed] {
        assert_eq!(one.closed(), 1000, "told at once, and not waited out");
    }
    soon("all eight are gone", || house.gone.load(Ordering::SeqCst) == 8);
    assert_eq!(house.heard.load(Ordering::SeqCst), 0);
}

#[test]
fn no_request_of_a_strangers_stops_the_door() {
    let (_house, holds) = opened();
    let port = holds.port;
    let long = format!("GET / HTTP/1.1\r\nX: {}\r\n\r\n", "x".repeat(20_000));
    let odd: [&[u8]; 8] = [
        b"\r\n\r\n",
        b"\xff\xfe\r\n\r\n",
        b"GET\r\n\r\n",
        b"GET / HTTP/2\r\n\r\n",
        b"GET http://x/ HTTP/1.1\r\n\r\n",
        b"GET / HTTP/1.1\r\nno header\r\n\r\n",
        b"\x16\x03\x01\x02\x00\x01\x00\x01",
        long.as_bytes(),
    ];
    for sent in odd {
        let mut to = call(port);
        let _ = to.write_all(sent);
        let _ = to.shutdown(std::net::Shutdown::Write);
        let mut out = Vec::new();
        match to.read_to_end(&mut out) {
            Ok(_) => assert!(out.is_empty(), "{sent:?}"),
            Err(why) => assert_eq!(why.kind(), ErrorKind::ConnectionReset),
        }
    }
    assert_eq!(ask(port, "DELETE", "/", &[], "").status, 405);
    assert_eq!(get(port, "/ws", &[]).status, 400);
    assert_eq!(get(port, "/", &[]).status, 200);
}

/// Whether a connection was ended by the door.
fn ended(from: &mut TcpStream) -> bool {
    from.set_read_timeout(Some(Duration::from_millis(1500))).unwrap();
    match from.read(&mut [0]) {
        Ok(n) => n == 0,
        Err(why) => !matches!(why.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
    }
}

#[test]
fn a_crowd_of_strangers_shuts_nobody_out() {
    let (_house, holds) = opened();
    let port = holds.port;
    let mine = cookie(port, RIGHT);
    let mut ash = Friend::new(port, &mine, &own(port));
    ash.send(0x81, &decks());
    ash.hear().unwrap();
    let mut crowd: Vec<TcpStream> = (0..MOST + 8).map(|_| call(port)).collect();
    assert_eq!(get(port, "/api/me", &[("Cookie", &mine)]).status, 204, "the door is full of strangers, and opens");
    assert_eq!(get(port, "/", &[]).status, 200);
    assert!(ended(&mut crowd[0]) && !ended(&mut crowd[MOST + 7]), "the one there longest went first");
    ash.send(0x81, &decks());
    assert_eq!(ash.hear().unwrap().0, 0x81, "and nobody who showed the passcode");
}

/// Run by the test under it, in a process of its own that may have few files open.
#[test]
#[ignore = "needs a process with few files"]
fn a_crowd_leaves_the_app_its_files() {
    assert_eq!(neue_net::handles::most(), Some(256));
    let (_house, holds) = opened();
    let port = holds.port;
    // The callers' own ends are in this process too, so fewer than the door would be offered.
    let mut crowd = Vec::new();
    for _ in 0..80 {
        crowd.push(call(port));
        assert_eq!(get(port, "/api/me", &[]).status, 401, "after {} came", crowd.len());
    }
    // Whoever went for the last who came is let go of a moment after they are answered.
    let since = Instant::now();
    let opens = || loop {
        match std::fs::File::open("Cargo.toml") {
            Ok(file) => break file,
            Err(why) => assert!(since.elapsed() < Duration::from_secs(5), "a file is opened still: {why}"),
        }
        thread::sleep(Duration::from_millis(5));
    };
    let files: Vec<_> = (0..40).map(|_| opens()).collect();
    assert_eq!(files.len(), 40);
    assert!(ended(&mut crowd[0]) && !ended(&mut crowd[79]));
    neue_net::handles::ask_for_more();
    assert!(neue_net::handles::most().is_none_or(|n| n > 256), "the app may ask for more");
}

#[cfg(unix)]
#[test]
fn a_door_holds_no_more_than_its_part_of_the_apps_files() {
    let me = std::env::current_exe().unwrap();
    let mut sh = std::process::Command::new("sh");
    sh.args(["-c", "ulimit -Sn 256 && exec \"$0\" --exact a_crowd_leaves_the_app_its_files --ignored --nocapture"]);
    let ran = sh.arg(me).output().unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).into_owned() + &String::from_utf8_lossy(&ran.stderr);
    assert!(ran.status.success() && said.contains("1 passed"), "{said}");
}

#[test]
fn one_address_has_so_many_places_and_no_more() {
    let (_house, holds) = opened();
    let port = holds.port;
    let mine = cookie(port, RIGHT);
    // A passcode's body that never comes: the request is there, and is a stranger's.
    let waits = |from: &str| {
        let mut to = call(port);
        let head = format!("POST /api/enter HTTP/1.1\r\n{HEADER}: {from}\r\nContent-Length: 9\r\n\r\n");
        to.write_all(head.as_bytes()).unwrap();
        thread::sleep(Duration::from_millis(5));
        to
    };
    // One there before them all, which has asked for nothing yet.
    let mut first = call(port);
    let mut other = waits("198.51.100.4");
    let mut strangers: Vec<TcpStream> = (0..=EACH).map(|_| waits("203.0.113.5")).collect();
    assert!(ended(&mut strangers[0]) && !ended(&mut strangers[1]) && !ended(&mut other));
    let asks = format!("GET / HTTP/1.1\r\n{HEADER}: 203.0.113.5\r\n\r\n");
    first.write_all(asks.as_bytes()).unwrap();
    assert_eq!(read_one(&mut first).status, 200, "whoever asks now is not the one let go of");
    // Those let in are counted by themselves, and one too many is told to wait.
    let from = [("Cookie", mine.as_str()), (HEADER, "203.0.113.5")];
    assert_eq!(get(port, "/api/me", &from).status, 204);
    let friends: Vec<Friend> = (0..EACH).map(|_| Friend::new(port, &mine, &own(port))).collect();
    let late = get(port, "/api/me", &[("Cookie", &mine)]);
    assert_eq!((late.status, late.header("Retry-After")), (429, Some("5")));
    assert_eq!(get(port, "/api/me", &from).status, 204, "another address is not theirs");
    drop(friends);
    soon("there is room again", || get(port, "/api/me", &[("Cookie", &mine)]).status == 204);
}

#[test]
fn a_friends_kept_connection_is_nobodys_between_requests() {
    let (_house, holds) = opened();
    let mine = cookie(holds.port, RIGHT);
    // As the tunnel does: one connection after another kept open, each having carried a friend's request.
    let mut kept: Vec<TcpStream> = (0..EACH + 4)
        .map(|_| {
            let mut to = call(holds.port);
            to.write_all(format!("GET /api/me HTTP/1.1\r\nCookie: {mine}\r\n\r\n").as_bytes()).unwrap();
            assert_eq!(read_one(&mut to).status, 204);
            to
        })
        .collect();
    let crowd: Vec<TcpStream> = (0..MOST).map(|_| call(holds.port)).collect();
    assert_eq!(get(holds.port, "/", &[]).status, 200);
    assert!(ended(&mut kept[0]), "one that waits for its next is let go of for a new one");
    drop(crowd);
}

#[test]
fn a_socket_turned_away_has_one_time_for_all_it_sends() {
    quick(Duration::from_secs(4), || {
        let (_house, holds) = opened();
        let begun = Instant::now();
        let mut stranger = Friend::new(holds.port, "x=1", &own(holds.port));
        assert_eq!(stranger.closed(), 1008);
        // A byte now and then buys no more time.
        while stranger.0.write_all(&[0]).is_ok() && begun.elapsed() < Duration::from_secs(4) {
            thread::sleep(Duration::from_millis(300));
        }
        begun.elapsed()
    });
}

#[test]
fn every_answer_says_what_a_browser_may_not_do_with_it() {
    let (_house, holds) = opened();
    for path in ["/", "/nothing", "/api/me"] {
        let got = get(holds.port, path, &[]);
        let said = ["X-Content-Type-Options", "X-Frame-Options", "Referrer-Policy"].map(|name| got.header(name));
        assert_eq!(said, [Some("nosniff"), Some("DENY"), Some("no-referrer")], "{path}");
    }
}

#[test]
fn a_connection_ends_with_a_body_that_was_not_read() {
    let (_house, holds) = opened();
    let hidden = "GET /api/ping?n=hidden HTTP/1.1\r\nHost: x\r\n\r\n";
    let long = format!("{}{hidden}", " ".repeat(1025));
    for (first, body) in [("GET / ", hidden), ("DELETE / ", hidden), ("POST /api/enter ", &long)] {
        let mut to = call(holds.port);
        let head = format!("{first}HTTP/1.1\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        to.write_all(head.as_bytes()).unwrap();
        let got = read_one(&mut to);
        assert_eq!(got.header("Connection"), Some("close"), "{first}");
        let mut rest = Vec::new();
        let _ = to.read_to_end(&mut rest);
        assert!(rest.is_empty(), "{first}: a request inside a body was answered");
    }
}

#[test]
fn only_so_many_passcodes_wait_to_be_checked() {
    let (house, holds) = opened();
    // They come to the check at one moment, however slowly the machine lets each in, so it need not be long to have them wait.
    *house.passcode.lock().unwrap() = Some(lounge_auth::hash(RIGHT, &[3; 16], 100_000));
    *house.together.lock().unwrap() = Some(Arc::new(Barrier::new(24)));
    let port = holds.port;
    let tries: Vec<_> =
        (0..24).map(|n| thread::spawn(move || enter(port, RIGHT, Some(&format!("203.0.113.{n}"))))).collect();
    let got: Vec<Got> = tries.into_iter().map(|t| t.join().unwrap()).collect();
    *house.together.lock().unwrap() = None;
    let busy = got.iter().filter(|g| g.status == 429 && g.header("Retry-After") == Some("5")).count();
    let right = got.iter().filter(|g| g.status == 204).count();
    assert_eq!(busy + right, 24);
    assert!(busy >= 6 && right >= 10, "{busy} were told it is busy, {right} came in");
    assert_eq!(enter(port, RIGHT, None).status, 204, "the turns are given back");
}

#[test]
fn a_word_for_an_old_passcode_is_not_said() {
    let (house, holds) = opened();
    let mine = cookie(holds.port, RIGHT);
    let mut ash = Friend::new(holds.port, &mine, &own(holds.port));
    soon("it is here", || house.here.lock().unwrap().len() == 1);
    let says = house.here.lock().unwrap()[0].1.clone();
    says.say("while it stands");
    assert_eq!(ash.hear(), Some((0x81, b"while it stands".to_vec())));
    set(&house, "another-night");
    says.say("a table that is not for them any more");
    assert_eq!(ash.hear().map(|(first, _)| first), Some(0x88), "the goodbye, and nothing before it");
}

#[test]
fn a_browser_that_keeps_up_may_be_told_without_end() {
    let (house, holds) = opened();
    let mine = cookie(holds.port, RIGHT);
    let mut ash = Friend::new(holds.port, &mine, &own(holds.port));
    soon("it is here", || house.here.lock().unwrap().len() == 1);
    let says = house.here.lock().unwrap()[0].1.clone();
    let long = "x".repeat(1024 * 1024);
    for n in 0..40 {
        says.say(&long);
        assert_eq!(ash.hear().map(|(_, body)| body.len()), Some(long.len()), "{n}");
    }
}

#[test]
fn a_browser_that_reads_nothing_is_let_go_of() {
    let (house, holds) = opened();
    let mine = cookie(holds.port, RIGHT);
    let mut ash = Friend::new(holds.port, &mine, &own(holds.port));
    ash.send(0x81, &decks());
    soon("it is here", || house.here.lock().unwrap().len() == 1);
    let says = house.here.lock().unwrap()[0].1.clone();
    let long = LoungeWire::Refused(lounge_wire::Refused { reason: "x".repeat(1024 * 1024) });
    for _ in 0..40 {
        says.say(&lounge_wire::encode(&long).unwrap());
    }
    soon("its socket ended", || house.gone.load(Ordering::SeqCst) == 1);
}

#[test]
fn the_door_shut_lets_everyone_go_and_its_port_with_it() {
    let (house, holds) = opened();
    let port = holds.port;
    let mine = cookie(port, RIGHT);
    let mut ash = Friend::new(port, &mine, &own(port));
    ash.send(0x81, &decks());
    ash.hear().unwrap();
    let twice = door::open(Box::new(Doorman(Arc::clone(&house))), "x", port, false);
    assert!(twice.is_err(), "the port is in use, and it is said");
    drop(holds);
    assert_eq!(ash.closed(), 1000);
    soon("the port is free", || door::open(Box::new(Doorman(Arc::clone(&house))), "x", port, false).is_ok());
}

/// The system's own list of its sockets says which of them it asks after: `tr` is 02 while it waits to ask.
#[cfg(target_os = "linux")]
#[test]
fn a_friend_who_goes_without_a_goodbye_is_asked_after_by_the_system() {
    let (_house, door) = opened();
    let _friend = Friend::new(door.port, &cookie(door.port, RIGHT), &own(door.port));
    let mine = format!(":{:04X}", door.port);
    soon("the door's end of it is asked after", || {
        let sockets = std::fs::read_to_string("/proc/net/tcp").unwrap();
        sockets.lines().skip(1).any(|line| {
            let told: Vec<&str> = line.split_ascii_whitespace().collect();
            told[1].ends_with(&mine) && told[3] == "01" && told[5].starts_with("02:")
        })
    });
}

/// Safari takes away what a page's script kept (B1474), so the door gives the page's token back as a cookie: to this page alone, in a
/// browser that gave the passcode, and only what is written as a token is.
#[test]
fn a_friends_token_is_kept_as_a_cookie_and_names_them_as_they_open() {
    let (house, holds) = opened();
    let port = holds.port;
    let (session, page) = (cookie(port, RIGHT), format!("http://127.0.0.1:{port}"));
    let keep = |body: &str, headers: &[(&str, &str)]| ask(port, "POST", "/api/keep", headers, body);
    let own = [("Cookie", session.as_str()), ("Origin", &page), ("Content-Type", "application/json")];
    let token = r#"{"token":"ash0known1"}"#;
    let got = keep(token, &own);
    assert_eq!(got.status, 204);
    let line = "lounge_me=ash0known1; Path=/; HttpOnly; SameSite=Strict; Max-Age=7776000";
    assert_eq!(got.header("Set-Cookie"), Some(line));
    // Through the tunnel, by the name no other site of the domain may give one.
    let secure = [own[0], own[1], own[2], ("X-Forwarded-Proto", "https")];
    assert_eq!(keep(token, &secure).header("Set-Cookie"), Some(&*format!("__Host-{line}; Secure")));

    // Not without the passcode, from another page, or as anything but JSON.
    for (at, other, status) in [
        (0, ("Cookie", "lounge=guessed"), 401),
        (1, ("Origin", "https://elsewhere.example"), 403),
        (1, ("X-Nothing", "none"), 403),
        (2, ("Content-Type", "text/plain"), 403),
    ] {
        let mut headers = own;
        headers[at] = other;
        let got = keep(token, &headers);
        assert_eq!((got.status, got.header("Set-Cookie")), (status, None), "{other:?}");
    }
    // Nothing that would write a line of its own into the answer, nor a body too long to be one.
    let long = format!(r#"{{"token":"{}"}}"#, "a".repeat(27));
    let longer = format!(r#"{{"token":"{}"}}"#, "a".repeat(400));
    for body in [
        r#"{"token":"a\r\nX: 1"}"#,
        r#"{"token":"a; Domain=x"}"#,
        r#"{"token":"A1"}"#,
        r#"{"token":""}"#,
        "{}",
        "",
        &long,
        &longer,
    ] {
        let got = keep(body, &own);
        assert_eq!((got.status, got.header("Set-Cookie")), (400, None), "{body}");
    }
    assert_eq!(get(port, "/api/keep", &[]).status, 404);

    // Whether the host knows them, and never who; to one who gave the passcode alone.
    let me = |cookies: &str, more: &[(&str, &str)]| {
        let headers: Vec<(&str, &str)> = [("Cookie", cookies)].into_iter().chain(more.iter().copied()).collect();
        let got = get(port, "/api/me", &headers);
        assert!(!got.head.contains("ash0known1"));
        (got.status, got.header("X-Lounge-Known").map(str::to_string))
    };
    let known = || Some("1".to_string());
    assert_eq!(me(&format!("{session}; lounge_me=ash0known1"), &[]), (204, known()));
    assert_eq!(me(&format!("{session}; lounge_me=letgoof"), &[]), (204, None));
    assert_eq!(me(&session, &[]), (204, None));
    assert_eq!(me("lounge_me=ash0known1", &[]), (401, None));
    let there = [("X-Forwarded-Proto", "https")];
    assert_eq!(me(&format!("{session}; __Host-lounge_me=ash0known1"), &there), (204, known()));
    assert_eq!(me(&format!("{session}; lounge_me=ash0known1"), &there), (204, None), "set by whoever it may be");

    // As the socket opens, before anything is said on it.
    let mut friend = Friend::new(port, &format!("{session}; lounge_me=ash0known1"), &page);
    assert!(friend.send(0x81, &decks()));
    friend.hear().unwrap();
    let mut other = Friend::new(port, &format!("{session}; lounge_me=Not!One"), &page);
    assert!(other.send(0x81, &decks()));
    other.hear().unwrap();
    assert_eq!(*house.came.lock().unwrap(), ["ash0known1"]);
}
