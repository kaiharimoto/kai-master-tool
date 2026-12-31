//! The app's own HTTP server, on this device: what it is asked by those who ask as they should, and by those who ask for
//! too much, too slowly, in two ways at once, or not at all.
#![allow(clippy::disallowed_types)] // Whoever asks is this test.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_net::door::{self, Answer, Bounds, Door, Head, Plain, Secured, Secures, Serves, Speaks, There};
use quick::quick;

const SOON: Duration = Duration::from_secs(20);

/// What a request may be at most, where nobody says otherwise.
#[test]
fn the_doors_own_bounds() {
    let its = Bounds::default();
    let bytes = (its.head, its.body, its.at_once);
    assert_eq!((bytes, its.within), ((65_536, 16_777_216, 64), Duration::from_secs(30)));
}

/// Says back what it was asked; a word in the path has it do something else.
struct Echo {
    asked: Sender<(Head, Vec<u8>)>,
    go: Mutex<Receiver<()>>,
}

impl Serves for Echo {
    fn judge(&self, head: &Head) -> Option<Answer> {
        assert!(head.path != "/judge-breaks", "a judge's own fault");
        (head.header("x-key") != Some("made-up")).then(|| Answer::only(401))
    }

    fn answer(&self, head: &Head, body: Vec<u8>, there: &There) -> Answer {
        let _ = self.asked.send((head.clone(), body.clone()));
        assert!(head.path != "/breaks", "an answer's own fault");
        if head.path == "/waits" {
            let _ = self.go.lock().expect("one waits").recv_timeout(SOON);
        }
        if head.path == "/while-there" {
            let until = Instant::now() + SOON;
            while !there.gone() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            let _ = self.asked.send((Head { method: format!("gone {}", there.gone()), ..head.clone() }, body.clone()));
        }
        let headers = vec![("X-Said".into(), "yes".into()), ("X-Bad".into(), "a\r\nX-Worse: b".into())];
        let more = ["a\rb", "a\nb", "a\0b"].map(|bad| ("X-Bad".to_string(), bad.to_string()));
        let headers = headers.into_iter().chain(more).chain([(String::new(), "nameless".into())]).collect();
        Answer { status: 200, headers, body }
    }
}

struct Opened {
    door: Door,
    asked: Receiver<(Head, Vec<u8>)>,
    go: Sender<()>,
}

fn open(bounds: Bounds) -> Opened {
    let ((asks, asked), (go, goes)) = (channel(), channel());
    let echo = Echo { asked: asks, go: Mutex::new(goes) };
    let door = door::open(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)), bounds, Plain, echo).expect("a door");
    Opened { door, asked, go }
}

fn small() -> Bounds {
    Bounds { head: 2000, body: 1000, within: Duration::from_millis(700), at_once: 3 }
}

fn connect(door: &Door) -> TcpStream {
    let socket = TcpStream::connect(door.at()).expect("let in");
    socket.set_read_timeout(Some(SOON)).expect("a time");
    socket
}

fn rest(socket: &mut TcpStream) -> String {
    let mut said = Vec::new();
    let _ = socket.read_to_end(&mut said);
    String::from_utf8(said).expect("words")
}

fn ask(door: &Door, words: &[u8]) -> String {
    let mut socket = connect(door);
    // It may be answered, and let go of, before all of it is written.
    let _ = socket.write_all(words);
    rest(&mut socket)
}

fn status(said: &str) -> &str {
    said.split(' ').nth(1).unwrap_or("nothing")
}

const KEY: &str = "Host: x\r\nX-Key: made-up\r\n";

#[test]
fn a_request_is_heard_whole_and_answered_once() {
    let one = open(Bounds::default());
    assert!(one.door.at().ip().is_loopback() && one.door.at().port() != 0);
    let said =
        ask(&one.door, format!("POST /a/b?c=d HTTP/1.1\r\n{KEY}Content-Length: 5\r\n\r\nh\u{e9}y!more").as_bytes());
    let (head, body) = said.split_once("\r\n\r\n").expect("an answer");
    assert_eq!(body, "h\u{e9}y!");
    let mut lines = head.split("\r\n");
    assert_eq!(lines.next(), Some("HTTP/1.1 200 OK"));
    // A header that would begin another is not said at all.
    assert_eq!(lines.collect::<Vec<_>>(), ["X-Said: yes", "Content-Length: 5", "Connection: close"]);
    let (asked, body) = one.asked.recv_timeout(SOON).expect("asked");
    assert_eq!((asked.method.as_str(), asked.path.as_str(), body.len()), ("POST", "/a/b", 5));
    assert_eq!(
        (asked.header("HOST"), asked.header("content-LENGTH"), asked.header("no")),
        (Some("x"), Some("5"), None)
    );
    assert_eq!(asked.query.as_deref(), Some("c=d"));
    assert!(!format!("{asked:?}").contains("made-up"), "a header's value is not said");
    assert!(!format!("{asked:?}").contains("c=d"), "nor is a query");
    for (at, path, query) in [("/a", "/a", None), ("/a?", "/a", Some("")), ("/a?b%20?c", "/a", Some("b%20?c"))] {
        let _ = ask(&one.door, format!("GET {at} HTTP/1.1\r\n{KEY}\r\n").as_bytes());
        let (asked, _) = one.asked.recv_timeout(SOON).expect("asked");
        assert_eq!((asked.path.as_str(), asked.query.as_deref()), (path, query));
    }

    // A letter at a time is the same.
    let mut socket = connect(&one.door);
    for letter in format!("POST / HTTP/1.1\r\n{KEY}Transfer-Encoding: chunked\r\n\r\n3;x=y\r\nabc\r\n0A\r\n0123456789\r\n0\r\nT: r\r\n\r\n").bytes() {
        socket.write_all(&[letter]).expect("written");
    }
    assert!(rest(&mut socket).ends_with("\r\n\r\nabc0123456789"));

    // In pieces that end in the middle of it, with more behind it than there should be; and the first of two headers.
    let mut socket = connect(&one.door);
    for piece in [&format!("POST / HTTP/1.1\r\n{KEY}X-Key: other\r\nContent-Length: 5\r\n\r\nab"), "cd", "e and more"] {
        socket.write_all(piece.as_bytes()).expect("written");
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(rest(&mut socket).ends_with("\r\n\r\nabcde"));

    // Nothing with it, and one of the older kind.
    assert!(
        ask(&one.door, format!("GET / HTTP/1.0\r\n{KEY}\r\n").as_bytes())
            .ends_with("Content-Length: 0\r\nConnection: close\r\n\r\n")
    );
    // Which knows of no word before the answer.
    let older = format!("POST / HTTP/1.0\r\n{KEY}Expect: 100-continue\r\nContent-Length: 2\r\n\r\nok");
    assert_eq!(status(&ask(&one.door, older.as_bytes())), "200");
    // One that asks first whether it may is told so, and only once it has been judged.
    let mut socket = connect(&one.door);
    socket
        .write_all(format!("POST / HTTP/1.1\r\n{KEY}Expect: 100-continue\r\nContent-Length: 2\r\n\r\n").as_bytes())
        .expect("asked");
    let mut first = [0; 25];
    socket.read_exact(&mut first).expect("told");
    assert_eq!(&first, b"HTTP/1.1 100 Continue\r\n\r\n");
    socket.write_all(b"ok").expect("sent");
    assert!(rest(&mut socket).ends_with("\r\n\r\nok"));
    let refused = ask(&one.door, b"POST / HTTP/1.1\r\nExpect: 100-continue\r\nContent-Length: 2\r\n\r\n");
    assert_eq!(status(&refused), "401");
}

#[test]
fn whoever_may_not_come_in_is_told_before_a_word_of_theirs_is_read() {
    let one = open(Bounds::default());
    // Its body never comes, and it is answered all the same.
    quick(Duration::from_secs(5), || {
        let began = Instant::now();
        let mut socket = connect(&one.door);
        socket.write_all(b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 9000000\r\n\r\nsome").expect("asked");
        assert_eq!(status(&rest(&mut socket)), "401");
        began.elapsed()
    });
    // One that sends it all hears its answer too.
    let mut big = b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 700000\r\n\r\n".to_vec();
    big.resize(big.len() + 700_000, b'x');
    assert_eq!(status(&ask(&one.door, &big)), "401");
    assert!(one.asked.try_recv().is_err());
}

#[test]
fn what_is_no_request_is_refused() {
    let one = open(Bounds::default());
    let post = |headers: &str, body: &str| {
        let said = ask(&one.door, format!("POST / HTTP/1.1\r\n{KEY}{headers}\r\n{body}").as_bytes());
        status(&said).to_string()
    };
    for (headers, body, want) in [
        ("Content-Length: 3\r\nContent-Length: 3\r\n", "abc", "400"),
        ("Content-Length: 3\r\nTransfer-Encoding: chunked\r\n", "0\r\n\r\n", "400"),
        ("Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n", "0\r\n\r\n", "400"),
        ("Transfer-Encoding: gzip, chunked\r\n", "0\r\n\r\n", "501"),
        ("Content-Length: +3\r\n", "abc", "400"),
        ("Content-Length: -1\r\n", "", "400"),
        ("Content-Length: \r\n", "", "400"),
        ("Content-Length : 3\r\n", "abc", "400"),
        ("X: a\r\n b\r\n", "", "400"),
        ("Content-Length: 99999999999999999999999\r\n", "abc", "413"),
        ("Transfer-Encoding: chunked\r\n", "x\r\n", "400"),
        ("Transfer-Encoding: chunked\r\n", "\r\n\r\n", "400"),
        ("Transfer-Encoding: chunked\r\n", "-1\r\n\r\n", "400"),
        ("Transfer-Encoding: chunked\r\n", &format!("1;{}\r\na\r\n0\r\n\r\n", "x".repeat(2000)), "400"),
        ("Transfer-Encoding: chunked\r\n", &format!("0\r\n{}\r\n", "A: b\r\n".repeat(70)), "431"),
        ("Transfer-Encoding: chunked\r\n", "2\r\nabc\r\n0\r\n\r\n", "400"),
        ("Transfer-Encoding: chunked\r\n", "ffffffffffffffffffff\r\n", "413"),
        ("Transfer-Encoding: chunked\r\n", "3\r\nabc\r\n0\r\n\r\n", "200"),
    ] {
        assert_eq!(post(headers, body), want, "{headers:?} {body:?}");
    }
    for not in ["\u{16}\u{3}\u{1}\u{2}", "GET\r\n\r\n", "hello there\r\n\r\n", "GET / HTTP/1.1\r\nHo"] {
        let mut socket = connect(&one.door);
        socket.write_all(not.as_bytes()).expect("said");
        socket.shutdown(std::net::Shutdown::Write).expect("no more");
        assert_eq!(status(&rest(&mut socket)), "400", "{not:?}");
    }
    // One that breaks whoever answers is told so, and the next is answered.
    for path in ["/breaks", "/judge-breaks"] {
        assert_eq!(status(&ask(&one.door, format!("GET {path} HTTP/1.1\r\n{KEY}\r\n").as_bytes())), "500");
    }
    assert_eq!(post("", ""), "200");
}

#[test]
fn a_request_has_a_size_and_a_time() {
    let one = open(small());
    let post = |n: usize| format!("POST / HTTP/1.1\r\n{KEY}Content-Length: {n}\r\n\r\n{}", "x".repeat(n));
    assert_eq!(status(&ask(&one.door, post(1000).as_bytes())), "200");
    assert_eq!(status(&ask(&one.door, post(1001).as_bytes())), "413");
    let chunks = |n: usize| {
        format!(
            "POST / HTTP/1.1\r\n{KEY}Transfer-Encoding: chunked\r\n\r\n1f4\r\n{}\r\n{n:x}\r\n{}\r\n0\r\n\r\n",
            "x".repeat(500),
            "x".repeat(n)
        )
    };
    assert_eq!(status(&ask(&one.door, chunks(500).as_bytes())), "200");
    assert_eq!(status(&ask(&one.door, chunks(501).as_bytes())), "413");
    let long = |n: usize| format!("GET / HTTP/1.1\r\n{KEY}X: {}\r\n\r\n", "x".repeat(n));
    assert_eq!(status(&ask(&one.door, long(1900).as_bytes())), "200");
    assert_eq!(status(&ask(&one.door, long(3000).as_bytes())), "431");
    let many = "A: b\r\n".repeat(70);
    assert_eq!(status(&ask(&one.door, format!("GET / HTTP/1.1\r\n{KEY}{many}\r\n").as_bytes())), "431");

    // One that says nothing more, wherever it stops; and one that never quite stops.
    for begun in ["", "POST / HT", "POST / HTTP/1.1\r\nHost: x\r\nX-Key: made-up\r\nContent-Length: 5\r\n\r\nab"] {
        quick(Duration::from_secs(5), || {
            let began = Instant::now();
            assert_eq!(status(&ask(&one.door, begun.as_bytes())), "408", "{begun:?}");
            let took = began.elapsed();
            assert!(took.as_millis() >= 600, "{begun:?}");
            took
        });
    }
    quick(Duration::from_secs(5), || {
        let mut socket = connect(&one.door);
        let began = Instant::now();
        let mut slow = socket.try_clone().expect("both ways");
        let dripping = std::thread::spawn(move || {
            while slow.write_all(b"X").is_ok() && began.elapsed() < SOON {
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        assert_eq!(status(&rest(&mut socket)), "408");
        let took = began.elapsed();
        drop(socket);
        dripping.join().expect("gone");
        took
    });
}

#[test]
fn only_so_many_are_heard_at_once_and_none_waits_for_another() {
    let one = open(small());
    let waits = format!("GET /waits HTTP/1.1\r\n{KEY}\r\n");
    let mut held: Vec<TcpStream> = (0..2).map(|_| connect(&one.door)).collect();
    for socket in &mut held {
        socket.write_all(waits.as_bytes()).expect("asked");
        one.asked.recv_timeout(SOON).expect("heard");
    }
    // An answer may take longer than a request may; others are answered meanwhile.
    std::thread::sleep(Duration::from_millis(900));
    let quick = format!("GET / HTTP/1.1\r\n{KEY}\r\n");
    assert_eq!(status(&ask(&one.door, quick.as_bytes())), "200");
    one.asked.recv_timeout(SOON).expect("heard");
    // The place of one just answered is free as soon as it is let go of, which may be a moment after its answer.
    let until = Instant::now() + Duration::from_millis(400);
    let third = loop {
        let mut third = connect(&one.door);
        third.write_all(waits.as_bytes()).expect("asked");
        // Heard, or refused, however long either takes.
        third.set_read_timeout(Some(Duration::from_millis(5))).expect("a limit");
        let (since, mut refused) = (Instant::now(), false);
        let heard = loop {
            if one.asked.try_recv().is_ok() {
                break true;
            }
            if refused {
                break false;
            }
            assert!(since.elapsed() < SOON, "neither heard nor refused");
            // Looked at once more after a refusal, which is of this one alone.
            refused = third.peek(&mut [0]).is_ok();
        };
        if heard {
            third.set_read_timeout(Some(SOON)).expect("a limit");
            break third;
        }
        assert!(Instant::now() < until, "its place is held after its answer");
    };
    let mut over = connect(&one.door);
    assert_eq!(status(&rest(&mut over)), "503");
    for _ in 0..3 {
        one.go.send(()).expect("go on");
    }
    held.push(third);
    for socket in &mut held {
        assert_eq!(status(&rest(socket)), "200");
    }
    // Their places are free again.
    let until = Instant::now() + SOON;
    while status(&ask(&one.door, quick.as_bytes())) != "200" {
        assert!(Instant::now() < until);
    }
}

/// Callers who say nothing, or are not known, never keep out one who is.
#[test]
fn a_silent_caller_gives_its_place_to_whoever_comes() {
    quick(Duration::from_secs(5), || {
        // Long enough that no silence ends by itself here.
        let one = open(Bounds { within: SOON, ..small() });
        let waits = format!("GET /waits HTTP/1.1\r\n{KEY}\r\n");
        let mut known = connect(&one.door);
        known.write_all(waits.as_bytes()).expect("asked");
        one.asked.recv_timeout(SOON).expect("heard");
        let mut silent: Vec<TcpStream> = (0..2).map(|_| connect(&one.door)).collect();
        silent[1].write_all(b"POST / HTTP/1.1\r\nX-Key: ma").expect("begun");
        std::thread::sleep(Duration::from_millis(100));
        let began = Instant::now();
        for _ in 0..4 {
            assert_eq!(status(&ask(&one.door, format!("GET / HTTP/1.1\r\n{KEY}\r\n").as_bytes())), "200");
        }
        let took = began.elapsed();
        assert!(rest(&mut silent[0]).is_empty(), "the one there longest is let go of");
        one.go.send(()).expect("go on");
        assert_eq!(status(&rest(&mut known)), "200", "one that was let in stays");
        took
    });
}

#[test]
fn shut_it_lets_go_of_everybody_and_nobody_comes_in() {
    quick(Duration::from_secs(1), shut_with_two_at_it);
}

/// How long everybody was let go of after.
fn shut_with_two_at_it() -> Duration {
    let one = open(Bounds::default());
    let at = one.door.at();
    let mut waits = connect(&one.door);
    waits.write_all(format!("GET /waits HTTP/1.1\r\n{KEY}\r\n").as_bytes()).expect("asked");
    one.asked.recv_timeout(SOON).expect("heard");
    let mut silent = connect(&one.door);
    std::thread::sleep(Duration::from_millis(100));
    let began = Instant::now();
    drop(one.door);
    assert!(rest(&mut waits).is_empty() && rest(&mut silent).is_empty());
    let took = began.elapsed();
    let until = Instant::now() + SOON;
    while let Ok(mut socket) = TcpStream::connect(at) {
        let _ = socket.write_all(format!("GET / HTTP/1.1\r\n{KEY}\r\n").as_bytes());
        assert!(rest(&mut socket).is_empty(), "nobody is answered any more");
        assert!(Instant::now() < until);
    }
    took
}

/// What is spoken over a connection is whoever opened the door's to say: here, letters turned round.
struct Turned(Arc<AtomicUsize>);

struct Turn(TcpStream);

impl Read for Turn {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(into)?;
        into[..n].iter_mut().for_each(|b| *b = !*b);
        Ok(n)
    }
}

impl Write for Turn {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        self.0.write(&from.iter().map(|b| !b).collect::<Vec<_>>())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Speaks for Turn {
    fn within(&self, left: Duration) -> io::Result<()> {
        self.0.within(left)
    }
}

impl Secures for Turned {
    fn secure(&self, socket: TcpStream) -> io::Result<Secured> {
        if self.0.fetch_add(1, Ordering::SeqCst) == 1 {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(Secured { speaks: Box::new(Turn(socket)), peer: Some(b"who".to_vec()) })
    }
}

#[test]
fn a_connection_is_spoken_over_as_it_is_secured() {
    let ((asks, asked), (_go, goes)) = (channel(), channel());
    let echo = Echo { asked: asks, go: Mutex::new(goes) };
    let here = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
    let door = door::open(here, small(), Turned(Arc::default()), echo).expect("a door");
    let ask = || {
        let mut turn = Turn(connect(&door));
        turn.write_all(format!("GET / HTTP/1.1\r\n{KEY}\r\n").as_bytes()).expect("asked");
        let mut said = Vec::new();
        let _ = turn.read_to_end(&mut said);
        String::from_utf8(said).expect("words")
    };
    assert_eq!(status(&ask()), "200");
    assert_eq!(asked.recv_timeout(SOON).expect("asked").0.peer.as_deref(), Some(&b"who"[..]));
    assert!(ask().is_empty(), "one that is not who it should be hears nothing");
    // Its time runs through what it is spoken over.
    quick(Duration::from_secs(5), || {
        let began = Instant::now();
        let mut said = Vec::new();
        let _ = Turn(connect(&door)).read_to_end(&mut said);
        assert_eq!(status(&String::from_utf8(said).expect("words")), "408");
        began.elapsed()
    });
}

/// Whoever asked and went is known to have gone while their answer is made; one who waits is there.
#[test]
fn one_who_goes_while_their_answer_is_made_is_known_to_be_gone() {
    let opened = open(small());
    let mut socket = connect(&opened.door);
    socket.write_all(b"GET /while-there HTTP/1.1\r\nX-Key: made-up\r\n\r\n").expect("asked");
    opened.asked.recv_timeout(SOON).expect("asked");
    assert!(opened.asked.recv_timeout(Duration::from_millis(300)).is_err(), "still there");
    drop(socket);
    let (said, _) = opened.asked.recv_timeout(Duration::from_secs(5)).expect("known");
    assert_eq!(said.method, "gone true");
}
