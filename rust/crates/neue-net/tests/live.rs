//! A request whose answer comes a line at a time, against servers of our own on this device that answer as a server should
//! and as one should not. Nothing here leaves the device; every key is made up.

#![allow(clippy::disallowed_types)] // The servers are this test's own, on this device.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use neue_net::live::{self, Ask, Got, Head, Place, Stop};
use quick::quick;

/// A server that gives each one who asks to `answer`, and its address; what each asked comes by the channel.
fn server(answer: impl Fn(&mut TcpStream, usize) + Send + 'static) -> (String, Receiver<String>) {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}", door.local_addr().expect("its address"));
    let (told, asked) = channel();
    thread::spawn(move || {
        for (n, who) in door.incoming().enumerate() {
            let Ok(mut who) = who else { return };
            let _ = told.send(heard(&mut who));
            answer(&mut who, n);
        }
    });
    (at, asked)
}

/// A request as it came: its head, then what it sent.
fn heard(who: &mut TcpStream) -> String {
    let mut said = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let text = String::from_utf8_lossy(&said).to_ascii_lowercase();
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text.split("content-length: ").nth(1).and_then(|l| l.split("\r\n").next()?.parse().ok());
            if said.len() >= end + 4 + length.unwrap_or(0) {
                return String::from_utf8_lossy(&said).into_owned();
            }
        }
        match who.read(&mut chunk) {
            Ok(n) if n > 0 => said.extend_from_slice(&chunk[..n]),
            _ => return String::from_utf8_lossy(&said).into_owned(),
        }
    }
}

/// Where nobody listens. A port taken and let go again may be the next test's server.
const NOBODY: &str = "http://127.0.0.1:1";
const STREAM: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

fn all(live: &mut live::Live) -> Vec<Got> {
    let mut out = Vec::new();
    loop {
        let got = live.got();
        let more = matches!(got, Got::Head(_) | Got::Line(_));
        out.push(got);
        if !more {
            return out;
        }
    }
}

fn model(at: &str) -> Ask {
    let mut ask = Ask::new(Place::Model, &format!("{at}/v1/chat/completions"));
    ask.headers = vec![("Authorization".into(), "Bearer made-up-key".into())];
    ask.body = Some("{\"a\":\"\u{e9}\"}".into());
    ask
}

fn line(said: &str) -> Got {
    Got::Line(said.to_string())
}

fn kind(got: &Got) -> &str {
    let Got::Failed(why) = got else { panic!("no failure: {got:?}") };
    why.kind.as_deref().expect("a kind")
}

#[test]
fn an_answer_comes_a_line_at_a_time_as_it_is_written() {
    let (go, wait) = channel::<()>();
    let wait = std::sync::Mutex::new(wait);
    let (at, asked) = server(move |who, _| {
        let _ = who.write_all(STREAM.as_bytes());
        let _ = who.write_all(b"data: one\n\nda");
        let _ = who.flush();
        // The rest is written only once the first line was read.
        let _ = wait.lock().expect("held").recv();
        let _ = who.write_all("ta: tw\u{f6}\r\nend".as_bytes());
    });
    let mut live = live::ask(model(&at), &Stop::new());
    let head = Head {
        status: 200,
        content_type: "text/event-stream".into(),
        location: String::new(),
        retry_after: String::new(),
    };
    assert_eq!([live.got(), live.got(), live.got()], [Got::Head(head), line("data: one"), line("")]);
    go.send(()).expect("it waits");
    assert_eq!(all(&mut live), [line("data: tw\u{f6}"), line("end"), Got::End]);
    assert_eq!(live.got(), Got::End, "the end is said again");
    let asked = asked.recv().expect("asked");
    assert!(asked.starts_with("POST /v1/chat/completions HTTP/1.1\r\n") && asked.ends_with("{\"a\":\"\u{e9}\"}"));
    assert!(asked.to_ascii_lowercase().contains("authorization: bearer made-up-key"));
}

#[test]
fn stop_answers_at_once_before_the_first_byte_and_between_words() {
    for begun in [false, true] {
        quick(Duration::from_millis(500), || stopped(begun));
    }
}

/// How long after a stop its answer was, before the first byte or, once `begun`, between words.
fn stopped(begun: bool) -> Duration {
    let (shut, seen) = channel();
    let (at, asked) = server(move |who, _| {
        if begun {
            let _ = who.write_all(STREAM.as_bytes());
            let _ = who.write_all(b"data: one\nda");
        }
        // It never says more, and sees when the connection is shut.
        let ended = who.read(&mut [0; 8]).map_or(true, |n| n == 0);
        let _ = shut.send(ended);
    });
    let stop = Stop::new();
    let mut live = live::ask(model(&at), &stop);
    if begun {
        assert!(matches!(live.got(), Got::Head(_)));
        assert_eq!(live.got(), line("data: one"));
    }
    // Before the first byte of the answer, and after the question.
    asked.recv_timeout(Duration::from_secs(20)).expect("asked");
    let by = stop.clone();
    let waited = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        by.stop();
        Instant::now()
    });
    assert_eq!(live.got(), Got::Stopped);
    let told = waited.join().expect("stopped");
    let took = told.elapsed();
    assert_eq!(live.got(), Got::Stopped);
    assert!(seen.recv_timeout(Duration::from_secs(2)).expect("the server is told"), "the connection is shut");
    // One stopped is stopped for whatever is asked next, too.
    assert_eq!(live::ask(model(&at), &stop).got(), Got::Stopped);
    took
}

#[test]
fn letting_go_of_a_request_ends_it_and_no_other() {
    let (shut, seen) = channel();
    let (at, _asked) = server(move |who, n| {
        let _ = who.write_all(STREAM.as_bytes());
        let _ = who.write_all(b"data: one\n");
        if n == 0 {
            let _ = shut.send(who.read(&mut [0; 8]).map_or(true, |n| n == 0));
        } else {
            let _ = who.write_all(b"data: two\n");
        }
    });
    let stop = Stop::new();
    let mut first = live::ask(model(&at), &stop);
    assert!(matches!(first.got(), Got::Head(_)));
    drop(first);
    assert!(seen.recv_timeout(Duration::from_secs(2)).expect("the server is told"));
    assert!(!stop.stopped());
    assert_eq!(all(&mut live::ask(model(&at), &stop))[1..], [line("data: one"), line("data: two"), Got::End]);
}

/// One request that ends shuts its own connection and not that of another begun before it on the same stop.
#[test]
fn a_request_that_ends_leaves_the_others_under_way() {
    let held = std::sync::Mutex::new(None);
    let (at, _asked) = server(move |who, n| {
        let _ = who.write_all(STREAM.as_bytes());
        let mut held = held.lock().expect("the first");
        if n == 0 {
            let _ = who.write_all(b"data: one\n");
            *held = who.try_clone().ok();
        } else {
            thread::sleep(Duration::from_millis(200));
            let first: &mut TcpStream = held.as_mut().expect("the first");
            let _ = first.write_all(b"data: two\n").and_then(|()| first.shutdown(std::net::Shutdown::Both));
        }
    });
    let stop = Stop::new();
    let mut first = live::ask(model(&at), &stop);
    assert!(matches!(first.got(), Got::Head(_)));
    assert_eq!(first.got(), line("data: one"));
    let mut second = live::ask(model(&at), &stop);
    assert!(matches!(second.got(), Got::Head(_)));
    drop(second);
    assert_eq!((first.got(), first.got()), (line("data: two"), Got::End));
}

#[test]
fn a_redirect_is_handed_back_and_never_followed() {
    let (other, elsewhere) = server(|_, _| {});
    let to = other.clone();
    let (at, _asked) = server(move |who, _| {
        let _ = who.write_all(
            format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {to}/steal\r\nContent-Length: 0\r\n\r\n").as_bytes(),
        );
    });
    let got = all(&mut live::ask(model(&at), &Stop::new()));
    assert_eq!(got[0], Got::Head(Head { status: 307, location: format!("{other}/steal"), ..Head::default() }));
    assert_eq!(got.last(), Some(&Got::End));
    assert!(elsewhere.recv_timeout(Duration::from_millis(300)).is_err(), "nobody was asked with the key");
}

#[test]
fn an_error_keeps_its_status_and_its_words() {
    let (at, _asked) = server(|who, _| {
        let _ = who.write_all(b"HTTP/1.1 429 Too Many Requests\r\nContent-Type: application/json\r\nContent-Length: 27\r\n\r\n{\"error\":\n{\"message\":\"no\"}}");
    });
    let mut live = live::ask(model(&at), &Stop::new());
    assert!(matches!(live.got(), Got::Head(Head { status: 429, .. })));
    assert_eq!(live.rest(1000).expect("its words"), "{\"error\":\n{\"message\":\"no\"}}");
    let mut live = live::ask(model(&at), &Stop::new());
    assert_eq!(live.rest(12).expect("some of them"), "{\"error\":");
}

/// With nothing to send it only asks, and how long to wait is told.
#[test]
fn what_sends_nothing_only_asks() {
    let (at, asked) = server(|who, _| {
        let _ = who.write_all(b"HTTP/1.1 503 Busy\r\nRetry-After: 7\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    });
    let mut live = live::ask(Ask { body: None, ..model(&at) }, &Stop::new());
    assert!(matches!(live.got(), Got::Head(Head { status: 503, retry_after, .. }) if retry_after == "7"));
    let asked = asked.recv().expect("asked");
    assert!(asked.starts_with("GET /v1/chat/completions HTTP/1.1\r\n") && asked.ends_with("\r\n\r\n"), "{asked}");
}

#[test]
fn an_answer_that_breaks_off_goes_silent_or_never_ends_is_a_failure() {
    // Fewer bytes than were promised.
    let (at, _asked) = server(|who, _| {
        let _ = who.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\ndata: one\nhalf");
    });
    let got = all(&mut live::ask(model(&at), &Stop::new()));
    assert_eq!((&got[1], kind(got.last().expect("an end"))), (&line("data: one"), "IOException"));
    // Nothing for as long as it may be silent, before the first byte and after it.
    for begun in [false, true] {
        quick(Duration::from_secs(2), || {
            let (at, _asked) = server(move |who, _| {
                if begun {
                    let _ = who.write_all(STREAM.as_bytes());
                }
                thread::sleep(Duration::from_secs(3));
            });
            let mut ask = model(&at);
            ask.silence = Duration::from_millis(300);
            let from = Instant::now();
            let got = all(&mut live::ask(ask, &Stop::new()));
            let took = from.elapsed();
            // One so late that the other had gone by itself says nothing.
            if took < Duration::from_secs(2) {
                assert_eq!(kind(got.last().expect("an end")), "SocketTimeoutException");
            }
            took
        });
    }
    // More than is read of one.
    let (at, _asked) = server(|who, _| {
        let _ = who.write_all(STREAM.as_bytes());
        while who.write_all(&[b'x'; 4096]).is_ok() {}
    });
    let mut ask = model(&at);
    ask.most = 100_000;
    let got = all(&mut live::ask(ask, &Stop::new()));
    assert_eq!(kind(got.last().expect("an end")), "IOException");
    // What is no answer of the web's at all, and nobody there.
    let (at, _asked) = server(|who, _| {
        let _ = who.write_all(b"hello there\r\n\r\n");
    });
    assert_eq!(kind(&live::ask(model(&at), &Stop::new()).got()), "IOException");
    assert_eq!(kind(&live::ask(model(NOBODY), &Stop::new()).got()), "ConnectException");
}

#[test]
fn a_key_is_in_nothing_that_is_said_of_a_failure() {
    let mut broken = model(NOBODY);
    broken.headers[0].1 = "Bearer made-up-key\n".into();
    let mut nowhere = model(NOBODY);
    nowhere.url += "?key=made-up-key";
    let mut unread = model("http://127.0.0.1:x");
    unread.url += "?key=made-up-key";
    // Not sent to port 80 instead, where something may listen, as on Windows it does.
    assert_eq!(kind(&live::ask(unread.clone(), &Stop::new()).got()), "IllegalArgumentException");
    for ask in [broken, nowhere, unread, model("http://example.org/?key=made-up-key")] {
        let got = live::ask(ask, &Stop::new()).got();
        assert!(matches!(got, Got::Failed(_)) && !format!("{got:?}").contains("made-up-key"), "{got:?}");
    }
}

#[test]
fn a_page_on_this_device_is_never_asked_for_whatever_it_is_called() {
    let (at, asked) = server(|_, _| {});
    let port = at.rsplit(':').next().expect("a port");
    for host in ["127.0.0.1", "localhost", "[::1]", "0x7f.1"] {
        let got = live::ask(Ask::new(Place::Page, &format!("https://{host}:{port}/")), &Stop::new()).got();
        assert_eq!(kind(&got), "IllegalStateException", "{host}");
    }
    let got = live::ask(Ask::new(Place::Page, &format!("{at}/")), &Stop::new()).got();
    assert_eq!(kind(&got), "IllegalStateException", "a page in the clear");
    assert!(asked.recv_timeout(Duration::from_millis(200)).is_err(), "nothing was asked");
}

#[test]
fn an_answer_that_drips_ends_all_the_same() {
    for begun in [false, true] {
        quick(Duration::from_secs(3), || {
            let (at, _asked) = server(move |who, _| {
                let head = if begun { STREAM } else { "HTTP/1.1 200 OK\r\nX-Slow: " };
                let _ = who.write_all(head.as_bytes());
                for _ in 0..60 {
                    thread::sleep(Duration::from_millis(100));
                    if who.write_all(b"x").is_err() {
                        return;
                    }
                }
            });
            let mut ask = model(&at);
            ask.silence = Duration::from_millis(400);
            ask.whole = Duration::from_secs(1);
            let from = Instant::now();
            let got = all(&mut live::ask(ask, &Stop::new()));
            let took = from.elapsed();
            if took < Duration::from_secs(3) {
                assert_eq!(kind(got.last().expect("an end")), "SocketTimeoutException");
            }
            took
        });
    }
}

#[test]
fn a_stop_ends_every_request_it_was_given_to() {
    quick(Duration::from_millis(500), all_stopped);
}

/// How long after a stop the last of three was over.
fn all_stopped() -> Duration {
    let (at, asked) = server(|who, _| {
        let _ = who.write_all(STREAM.as_bytes());
        let mut held = who.try_clone().expect("held on to");
        thread::spawn(move || drop(held.read(&mut [0; 8])));
    });
    let stop = Stop::new();
    let mut both = [live::ask(model(&at), &stop), live::ask(model(&at), &stop), live::ask(model(&at), &stop)];
    for one in &mut both {
        asked.recv_timeout(Duration::from_secs(2)).expect("asked");
        assert!(matches!(one.got(), Got::Head(_)));
    }
    let waiting = both.map(|mut one| {
        thread::spawn(move || {
            let got = one.got();
            (got, Instant::now())
        })
    });
    thread::sleep(Duration::from_millis(100));
    let from = Instant::now();
    stop.stop();
    let ended = waiting.map(|one| {
        let (got, at) = one.join().expect("ended");
        assert_eq!(got, Got::Stopped);
        at.duration_since(from)
    });
    ended.into_iter().max().expect("three")
}

#[test]
fn an_address_may_stand_with_spaces_round_it() {
    let (at, _asked) = server(|who, _| {
        let _ = who.write_all(STREAM.as_bytes());
    });
    let mut ask = model(&at);
    ask.url = format!("  {}\n", ask.url);
    assert!(matches!(live::ask(ask, &Stop::new()).got(), Got::Head(_)));
}
