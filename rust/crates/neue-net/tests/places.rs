//! A sync's requests on a real socket, to a made-up `WebDAV` server that keeps files as one does, and does wrong what it is
//! told to: refuses, stalls, cuts an answer short, says too much, sends a request on, answers twice.
#![allow(clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::sync::http::{Http, Request, Unreached};
use neue_core::sync::own_place::OwnPlace;
use neue_core::sync::sync::SyncStore;
use neue_core::sync::web_dav_store::WebDavStore;
use neue_net::places::{Carrier, HOPS};

const WORD: &str = "a made-up password";

/// What the server does with the next request that matches.
#[derive(Clone)]
enum Wrong {
    /// Answers with a status.
    Status(u16),
    /// Answers with a status and one header.
    Says(u16, String),
    /// Says nothing.
    Stall,
    /// Closes in the middle of the answer it promised.
    Cut,
    /// Sends the request on.
    To(String),
    /// Promises more than there ever is, and goes on sending.
    Endless,
    /// Sends so many pieces, a while apart, of the ten it promises; and then nothing.
    Slow(usize),
}

#[derive(Default)]
struct Kept {
    files: BTreeMap<String, Vec<u8>>,
    /// `method path`, whether the password came with it.
    asked: Vec<(String, bool)>,
    /// By `method path`'s beginning; taken as it is met, but for one that is to stay.
    wrong: Vec<(String, Wrong, bool)>,
}

struct Server {
    at: String,
    kept: Arc<Mutex<Kept>>,
}

impl Server {
    fn open() -> Self {
        let door = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = format!("http://{}", door.local_addr().expect("an address"));
        let kept = Arc::new(Mutex::new(Kept::default()));
        let held = Arc::clone(&kept);
        thread::spawn(move || {
            for visitor in door.incoming().flatten() {
                let kept = Arc::clone(&held);
                thread::spawn(move || {
                    let _ = answer(visitor, &kept);
                });
            }
        });
        Server { at, kept }
    }

    fn wrong(&self, of: &str, wrong: Wrong, stays: bool) {
        self.kept.lock().expect("kept").wrong.push((of.to_string(), wrong, stays));
    }

    fn asked(&self) -> Vec<(String, bool)> {
        std::mem::take(&mut self.kept.lock().expect("kept").asked)
    }

    fn carrier(&self) -> Carrier {
        Carrier::web_dav(&self.at).expect("on this computer").within(Duration::from_secs(20))
    }

    fn get(&self, path: &str) -> Request {
        let mut request = Request::new("GET", format!("{}{path}", self.at));
        request.headers.push(("Authorization", format!("Basic {WORD}")));
        request
    }
}

/// One request read and answered.
fn answer(visitor: TcpStream, kept: &Mutex<Kept>) -> std::io::Result<()> {
    let mut from = BufReader::new(visitor.try_clone()?);
    let mut to = visitor;
    let mut first = String::new();
    from.read_line(&mut first)?;
    let mut words = first.split(' ');
    let (method, path) = (words.next().unwrap_or("").to_string(), words.next().unwrap_or("").to_string());
    let (mut length, mut signed, mut kind) = (0usize, false, false);
    loop {
        let mut line = String::new();
        if from.read_line(&mut line)? <= 2 {
            break;
        }
        let line = line.to_ascii_lowercase();
        if let Some(n) = line.strip_prefix("content-length:") {
            length = neue_core::kotlin::trim(n).parse().unwrap_or(0);
        }
        signed |= line.starts_with("authorization:");
        kind |= line.starts_with("content-type:");
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body)?;
    let of = format!("{method} {path}");
    let wrong = {
        let mut kept = kept.lock().expect("kept");
        kept.asked.push((of.clone(), signed));
        let at = kept.wrong.iter().position(|(start, _, _)| of.starts_with(start));
        at.map(|at| if kept.wrong[at].2 { kept.wrong[at].1.clone() } else { kept.wrong.remove(at).1 })
    };
    let mut say = |status: u16, more: &str, body: &[u8]| {
        write!(to, "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n{more}\r\n", body.len())?;
        to.write_all(body)
    };
    match wrong {
        Some(Wrong::Status(status)) => return say(status, "", b"no"),
        Some(Wrong::Says(status, header)) => return say(status, &format!("{header}\r\n"), b"no"),
        Some(Wrong::To(next)) => return say(302, &format!("Location: {next}\r\n"), b""),
        Some(Wrong::Stall) => {
            thread::sleep(Duration::from_secs(30));
            return Ok(());
        }
        Some(Wrong::Cut) => return to.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 100\r\n\r\nhalf"),
        Some(Wrong::Slow(pieces)) => {
            to.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 50\r\n\r\n")?;
            for _ in 0..pieces {
                thread::sleep(Duration::from_millis(200));
                to.write_all(b"piece")?;
            }
            thread::sleep(Duration::from_secs(if pieces < 10 { 30 } else { 0 }));
            return Ok(());
        }
        Some(Wrong::Endless) => {
            to.write_all(b"HTTP/1.1 200 X\r\nContent-Length: 999999999999\r\n\r\n")?;
            let piece = vec![b'x'; 1 << 20];
            loop {
                to.write_all(&piece)?;
            }
        }
        None => {}
    }
    let mut kept = kept.lock().expect("kept");
    match method.as_str() {
        "MKCOL" => say(if kept.files.contains_key(&path) { 405 } else { 201 }, "", b""),
        "PUT" if !kind => say(415, "", b""),
        "PUT" => {
            kept.files.insert(path, body);
            say(201, "", b"")
        }
        "PROPFIND" => {
            let href = |of: &str| format!("<d:response><d:href>{of}</d:href></d:response>");
            let inside = kept.files.keys().filter(|name| name.starts_with(&path)).map(|name| href(name));
            let list = format!("<d:multistatus>{}{}</d:multistatus>", href(&path), inside.collect::<String>());
            say(207, "", list.as_bytes())
        }
        _ => match kept.files.get(&path) {
            Some(file) => say(200, "", file),
            None => say(404, "", b""),
        },
    }
}

#[test]
fn a_place_on_a_server_is_met_written_and_read() {
    let server = Server::open();
    let carrier = server.carrier();
    let dav = WebDavStore::new(&carrier, &format!("{}/dav/", server.at), "rowan", WORD, "WebDAV");
    let place = OwnPlace::met(&dav).expect("nothing is there");
    let blob = format!("blobs/{}", "a".repeat(64));
    // Every byte arrives as it was sent, a size that is no round one too.
    let bytes: Vec<u8> = (0..300_001u32).map(|n| n.to_le_bytes()[0]).collect();
    place.write(&blob, &bytes).expect("written");
    place.write("devices/rs-one.json", b"{}").expect("written");
    assert_eq!(place.read(&blob).expect("read"), Some(bytes));
    assert_eq!(place.read("blobs/none").expect("read"), None);
    assert_eq!(dav.list("devices").expect("listed"), ["rs-one.json"]);
    assert!(server.asked().iter().all(|(_, signed)| *signed), "each is signed in");
}

#[test]
fn a_kotlin_apps_place_is_asked_what_is_in_it_and_nothing_else() {
    let server = Server::open();
    server.kept.lock().expect("kept").files.insert("/dav/NeueMasterTool/devices/d123.json".into(), b"{}".to_vec());
    let carrier = server.carrier();
    let dav = WebDavStore::new(&carrier, &format!("{}/dav", server.at), "rowan", WORD, "WebDAV");
    assert!(OwnPlace::met(&dav).err().expect("refused").to_string().starts_with("Neue already syncs here"));
    let asked: Vec<String> = server.asked().into_iter().map(|(of, _)| of).collect();
    assert_eq!(asked, ["PROPFIND /dav/NeueMasterTool/devices/"]);
}

#[test]
fn a_server_that_does_wrong_is_an_answer_in_words_that_hold_nothing_of_the_persons() {
    let server = Server::open();
    // One that says something is given the time it needs; one that never does, little.
    let (patient, brisk) = (server.carrier(), server.carrier().within(Duration::from_millis(700)));
    for (wrong, said) in [
        (Wrong::Status(401), "The server refused the sign-in."),
        (Wrong::Status(507), "The server is out of space."),
        (Wrong::Status(500), "The server could not read a file (500)."),
        (Wrong::Stall, "The server could not be reached."),
        (Wrong::Cut, "The server could not be reached."),
    ] {
        let carrier = if matches!(wrong, Wrong::Stall) { &brisk } else { &patient };
        let dav = WebDavStore::new(carrier, &format!("{}/dav", server.at), "rowan", WORD, "WebDAV");
        server.wrong("GET", wrong, false);
        let began = Instant::now();
        let why = dav.read("devices/rs-1.json").expect_err("wrong").to_string();
        assert!(why.starts_with(said), "{why}");
        assert!(began.elapsed() < Duration::from_secs(10), "it is not waited for");
        for theirs in [WORD, "rowan", "127.0.0.1", "rs-1"] {
            assert!(!why.contains(theirs), "{why}");
        }
    }
    let nobody = TcpListener::bind("127.0.0.1:0").expect("a port").local_addr().expect("an address");
    let carrier = Carrier::web_dav(&format!("http://{nobody}/")).expect("on this computer");
    assert_eq!(carrier.send(&Request::new("GET", format!("http://{nobody}/x"))), Err(Unreached));
}

#[test]
fn an_answer_is_read_to_its_bound_and_no_further() {
    let server = Server::open();
    server.wrong("GET /x", Wrong::Endless, false);
    assert_eq!(server.carrier().send(&server.get("/x")), Err(Unreached));
}

#[test]
fn a_file_asked_for_is_followed_and_the_password_goes_nowhere_else() {
    let (server, other) = (Server::open(), Server::open());
    let carrier = server.carrier();
    server.kept.lock().expect("kept").files.insert("/there".into(), b"moved".to_vec());
    other.kept.lock().expect("kept").files.insert("/there".into(), b"not theirs".to_vec());
    for to in ["/there".to_string(), format!("{}/there", server.at)] {
        server.wrong("GET /x", Wrong::To(to), false);
        assert_eq!(carrier.send(&server.get("/x")).expect("followed").body, b"moved");
    }
    assert!(server.asked().iter().all(|(_, signed)| *signed), "the same server knows who asks");
    // To another host in the clear: not at all.
    server.wrong("GET /x", Wrong::To(format!("{}/there", other.at)), false);
    assert_eq!(carrier.send(&server.get("/x")), Err(Unreached));
    assert!(other.asked().is_empty());
    // Nor to one on the internet, which is said: the store reads where it was sent.
    server.wrong("GET /x", Wrong::To("http://cloud.example/there".into()), false);
    let kept = carrier.send(&server.get("/x")).expect("answered");
    assert_eq!((kept.status, kept.on.as_deref()), (302, Some("http://cloud.example/there")));
    // Round and round, and only so often.
    server.asked();
    server.wrong("GET /round", Wrong::To("/round".into()), true);
    assert_eq!(carrier.send(&server.get("/round")), Err(Unreached));
    assert_eq!(server.asked().len(), HOPS + 1);
    // What is written is never sent on: the answer is the store's to read.
    server.wrong("PUT /x", Wrong::To("/there".into()), false);
    let put = Request::new("PUT", format!("{}/x", server.at)).with("text/plain", b"new".to_vec());
    assert_eq!(carrier.send(&put).expect("answered").status, 302);
    assert_eq!(server.kept.lock().expect("kept").files["/there"], b"moved");
}

/// Every way a server has of sending a request for a file on; and how long a busy one asked to be left alone.
#[test]
fn a_file_is_followed_by_whatever_status_and_a_busy_server_says_how_long() {
    let server = Server::open();
    server.kept.lock().expect("kept").files.insert("/there".into(), b"whole".to_vec());
    let there = format!("Location: {}/there", server.at);
    for status in [301, 302, 303, 307, 308] {
        server.wrong("GET /here", Wrong::Says(status, there.clone()), false);
        let got = server.carrier().send(&server.get("/here")).expect("answered");
        assert_eq!((got.status, got.body.as_slice()), (200, &b"whole"[..]), "{status}");
    }
    // Where to look is no word to go there, where nobody was sent on.
    server.wrong("GET /here", Wrong::Says(410, there), false);
    assert_eq!(server.carrier().send(&server.get("/here")).expect("answered").status, 410);
    server.wrong("GET /here", Wrong::Says(429, "Retry-After: 12".into()), false);
    let busy = server.carrier().send(&server.get("/here")).expect("answered");
    assert_eq!((busy.status, busy.retry_after.as_deref()), (429, Some("12")));
}

/// As long as something comes it goes on, however long the whole takes; one in which nothing does is ended (B1909).
#[test]
fn a_slow_answer_is_waited_for_and_a_silent_one_is_not() {
    let server = Server::open();
    let carrier = || Carrier::web_dav(&server.at).expect("on this computer").silent(Duration::from_millis(900));
    server.wrong("GET /x", Wrong::Slow(10), false);
    let began = Instant::now();
    assert_eq!(carrier().send(&server.get("/x")).expect("whole").body, b"piece".repeat(10));
    assert!(began.elapsed() > Duration::from_millis(1_800), "longer than it may say nothing");
    server.wrong("GET /x", Wrong::Slow(3), false);
    let began = Instant::now();
    assert_eq!(carrier().send(&server.get("/x")), Err(Unreached));
    assert!(began.elapsed() > Duration::from_millis(1_400) && began.elapsed() < Duration::from_secs(10));
}

/// What is sent over a slow line goes on too. The system takes no more of it than goes in a while: with megabytes of it taken at once, the last of it
/// would be on its way while nothing seems to go.
#[test]
fn a_slow_line_up_is_waited_for() {
    const BODY: usize = 1_500_000;
    let door = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None).expect("a socket");
    door.set_recv_buffer_size(16 * 1024).expect("a small one");
    door.bind(&std::net::SocketAddr::from(([127, 0, 0, 1], 0)).into()).expect("a port");
    door.listen(1).expect("open");
    let door = TcpListener::from(door);
    let at = format!("http://{}", door.local_addr().expect("an address"));
    let reads = thread::spawn(move || {
        let (mut from, _) = door.accept().expect("came");
        let (mut piece, mut all) = (vec![0; 32 * 1024], 0);
        while all < BODY {
            thread::sleep(Duration::from_millis(40));
            all += from.read(&mut piece).expect("read");
        }
        from.write_all(b"HTTP/1.1 201 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").expect("said");
    });
    let carrier = Carrier::web_dav(&at).expect("on this computer").silent(Duration::from_millis(1_200));
    let began = Instant::now();
    let put = Request::new("PUT", format!("{at}/x")).with("application/octet-stream", vec![1; BODY]);
    assert_eq!(carrier.send(&put).expect("it went").status, 201);
    assert!(began.elapsed() > Duration::from_millis(1_800), "{:?}", began.elapsed());
    reads.join().expect("read");
}
