//! A made-up browser that speaks the protocol: late, wrong, silent, closed, and one that says too much.
#![allow(clippy::unwrap_used)]

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::course::web_surface::Fault;
use serde_json::{Value, json};

use super::{DevTools, Stops, frame, read_frame};
use crate::ws::accepts;

const SOON: Duration = Duration::from_millis(600);

/// A frame as a server writes it: the first byte as it is given, and never masked.
fn told(first: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![first];
    match u16::try_from(body.len()) {
        Ok(n) if n < 126 => out.push(n as u8),
        Ok(n) => {
            out.push(126);
            out.extend(n.to_be_bytes());
        }
        Err(_) => {
            out.push(127);
            out.extend((body.len() as u64).to_be_bytes());
        }
    }
    out.extend(body);
    out
}

fn text(v: &Value) -> Vec<u8> {
    told(0x81, v.to_string().as_bytes())
}

/// The head of what asks for the socket, answered as `answer` has it for the key.
fn meets(stream: &mut TcpStream, answer: impl Fn(&str) -> String) -> String {
    let mut from = BufReader::new(stream.try_clone().unwrap());
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        assert!(from.read_line(&mut head).unwrap() > 0);
    }
    let key = head.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).unwrap();
    stream.write_all(answer(key).as_bytes()).unwrap();
    head
}

/// A browser that does `does` with each command it is sent, and with its socket; its port.
fn browser(does: impl Fn(&Value, &mut TcpStream) -> bool + Send + 'static) -> u16 {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        meets(&mut stream, accepts);
        let mut from = BufReader::new(stream.try_clone().unwrap());
        // A client's frames are masked, which this side's own reader refuses: read by hand.
        while let Some((kind, body)) = heard(&mut from) {
            if kind != 1 {
                continue;
            }
            let command = serde_json::from_slice(&body).unwrap();
            if !does(&command, &mut stream) {
                return;
            }
        }
    });
    port
}

fn heard(from: &mut impl std::io::Read) -> Option<(u8, Vec<u8>)> {
    let mut head = [0; 2];
    from.read_exact(&mut head).ok()?;
    assert_eq!((head[0] & 0x80, head[1] & 0x80), (0x80, 0x80), "whole, and masked");
    let mut long = [0; 8];
    let of = match head[1] & 0x7f {
        126 => 2,
        127 => 8,
        n => {
            long[7] = n;
            0
        }
    };
    if of > 0 {
        from.read_exact(&mut long[8 - of..]).ok()?;
    }
    let mut mask = [0; 4];
    from.read_exact(&mut mask).ok()?;
    let mut body = vec![0; u64::from_be_bytes(long) as usize];
    from.read_exact(&mut body).ok()?;
    body.iter_mut().zip(mask.iter().cycle()).for_each(|(b, m)| *b ^= m);
    Some((head[0] & 0x0f, body))
}

fn never() -> Stops {
    Arc::new(|| false)
}

fn reached(port: u16) -> DevTools {
    DevTools::open(port, "/devtools/browser/made-up", never()).unwrap()
}

fn asks(tools: &DevTools, method: &str) -> Result<Value, String> {
    tools.send(method, &json!({}), Some("page"), SOON).map_err(|fault| match fault {
        Fault::Said(why) => why,
        Fault::Stopped => "stopped".into(),
    })
}

#[test]
fn a_command_is_answered_by_its_own_answer_whatever_comes_between() {
    let port = browser(|command, stream| {
        let id = command["id"].as_i64().unwrap();
        assert_eq!(command["sessionId"], "page");
        let answer = json!({ "id": id, "result": { "of": command["method"] } }).to_string();
        let (first, rest) = answer.as_bytes().split_at(9);
        // Another's answer, an event, a ping in the middle of an answer in three parts, and what is no answer at all.
        stream.write_all(&text(&json!({ "id": 9_000, "result": {} }))).unwrap();
        stream.write_all(&text(&json!({ "method": "Page.loaded", "params": { "n": id } }))).unwrap();
        stream.write_all(&told(0x81, b"not json")).unwrap();
        stream.write_all(&text(&json!({ "id": "7", "result": {} }))).unwrap();
        stream.write_all(&told(0x01, first)).unwrap();
        stream.write_all(&told(0x89, b"there?")).unwrap();
        stream.write_all(&told(0x00, &rest[..4])).unwrap();
        stream.write_all(&told(0x80, &rest[4..])).unwrap();
        true
    });
    let tools = reached(port);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    tools.listen(Some(Box::new(move |method, says| kept.lock().unwrap().push(format!("{method} {}", says["n"])))));
    assert_eq!(asks(&tools, "One").unwrap()["of"], "One");
    assert_eq!(asks(&tools, "Two").unwrap()["of"], "Two");
    tools.listen(None);
    asks(&tools, "Three").unwrap();
    assert_eq!(*seen.lock().unwrap(), ["Page.loaded 1", "Page.loaded 2"], "heard while somebody listens");
}

#[test]
fn a_silence_is_a_fault_after_a_time_and_a_late_answer_is_nobodys() {
    let port = browser(|command, stream| {
        let id = command["id"].as_i64().unwrap();
        if command["method"] == "Late" {
            thread::sleep(SOON * 2);
        }
        if command["method"] != "Silent" {
            stream.write_all(&text(&json!({ "id": id, "result": { "n": id } }))).unwrap();
        }
        true
    });
    let tools = reached(port);
    assert_eq!(asks(&tools, "Silent").unwrap_err(), "The browser did not answer (Silent) in 0 seconds.");
    assert!(asks(&tools, "Late").is_err());
    thread::sleep(SOON * 2);
    assert_eq!(asks(&tools, "After").unwrap()["n"], 3, "its own, not the late one's");
    assert!(!tools.closed() && tools.inbox.waiting.lock().unwrap().is_empty(), "nothing waits for ever");
}

#[test]
fn an_error_is_said_with_what_was_asked() {
    let port = browser(|command, stream| {
        let id = &command["id"];
        let error = if command["method"] == "Odd" { json!("odd") } else { json!({ "message": "No such page" }) };
        stream.write_all(&text(&json!({ "id": id, "error": error }))).unwrap();
        true
    });
    let tools = reached(port);
    assert_eq!(asks(&tools, "Page.navigate").unwrap_err(), "Page.navigate: No such page");
    assert_eq!(asks(&tools, "Odd").unwrap_err(), "Odd: \"odd\"");
}

#[test]
fn a_browser_that_closes_ends_every_wait_at_once() {
    for ends in ["close", "gone", "masked", "odd", "much"] {
        let port = browser(move |_, stream| {
            let last = match ends {
                "close" => told(0x88, &[]),
                "gone" => Vec::new(),
                "masked" => frame(1, b"{}"),
                "odd" => told(0x82, b"bytes"),
                // More than is read, promised and never sent.
                _ => [vec![0x81, 127], u64::MAX.to_be_bytes().to_vec()].concat(),
            };
            stream.write_all(&last).unwrap();
            false
        });
        let tools = reached(port);
        let begun = Instant::now();
        let long = tools.send("Asks", &json!({}), None, Duration::from_mins(1));
        assert!(matches!(long, Err(Fault::Said(_))), "{ends}: {long:?}");
        assert!(begun.elapsed() < Duration::from_secs(5), "{ends}");
        assert!(tools.closed(), "{ends}");
        assert_eq!(asks(&tools, "Again").unwrap_err(), "The browser was closed.");
    }
}

#[test]
fn what_is_no_browser_is_not_spoken_to() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    let answers: [fn(&str) -> String; 4] = [
        |_| "HTTP/1.1 200 OK\r\n\r\n".into(),
        |_| accepts("bm90IHlvdXIga2V5"),
        |key| accepts(key).replace("101", "403"),
        |_| format!("HTTP/1.1 101 Yes\r\nX: {}\r\n\r\n", "x".repeat(40_000)),
    ];
    let (tells, heads) = channel();
    let serving = thread::spawn(move || {
        for answer in answers {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = tells.send(meets(&mut stream, answer));
        }
    });
    for _ in 0..answers.len() {
        assert!(DevTools::open(port, "/devtools/x", never()).is_err());
    }
    serving.join().unwrap();
    let head = heads.recv().unwrap();
    assert!(head.starts_with("GET /devtools/x HTTP/1.1\r\nHost: 127.0.0.1:") && !head.contains("Origin"), "{head}");
    for path in ["", "devtools", "/a b", "/a\r\nX: y", "http://elsewhere/"] {
        assert!(DevTools::open(port, path, never()).is_err(), "{path}: nothing is even asked");
    }
}

#[test]
fn a_stop_ends_a_wait_and_the_next_command_is_not_waited_for_either() {
    let port = browser(|_, _| true);
    let stops = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&stops);
    let tools = DevTools::open(port, "/x", Arc::new(move || asked.load(Ordering::SeqCst))).unwrap();
    let stopping = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        stops.store(true, Ordering::SeqCst);
    });
    let begun = Instant::now();
    assert_eq!(tools.send("Asks", &json!({}), None, Duration::from_mins(1)), Err(Fault::Stopped));
    assert_eq!(tools.send("Asks", &json!({}), None, Duration::from_mins(1)), Err(Fault::Stopped));
    assert!(begun.elapsed() < Duration::from_secs(5));
    stopping.join().unwrap();
}

#[test]
fn a_frame_is_as_long_as_it_says_and_no_longer() {
    for long in [0, 125, 126, 65_535, 65_536, 200_000] {
        let body = vec![7; long];
        let (last, kind, read) = read_frame(&mut told(0x81, &body).as_slice(), long).unwrap();
        assert!(last && kind == 1 && read == body, "{long}");
        let (kind, sent) = heard(&mut frame(1, &body).as_slice()).unwrap();
        assert!(kind == 1 && sent == body, "{long}, as it is sent");
        if long > 0 {
            assert!(read_frame(&mut told(0x81, &body).as_slice(), long - 1).is_err(), "{long} in less room");
            assert!(read_frame(&mut told(0x81, &body)[..long].as_ref(), long).is_err(), "{long} cut off");
        }
    }
}
