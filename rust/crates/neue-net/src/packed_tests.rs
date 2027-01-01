//! Answers that come packed (B1595), from a server of this device's.

#![allow(clippy::disallowed_types)] // Its own server's.

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc::{Receiver, channel};

use ureq::config::AutoHeaderValue;

use super::*;

/// A server that gives `body` to whoever asks, as `heads` say it is: where, and what it was asked.
fn gives(heads: &'static str, body: Vec<u8>) -> (String, Receiver<String>) {
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let at = format!("http://{}/pool", door.local_addr().expect("its address"));
    let (told, asked) = channel();
    std::thread::spawn(move || {
        for who in door.incoming() {
            let mut who = who.expect("somebody");
            let mut said = vec![0; 8192];
            let n = who.read(&mut said).unwrap_or(0);
            let _ = told.send(String::from_utf8_lossy(&said[..n]).to_lowercase());
            let _ = who.write_all(format!("HTTP/1.1 200 OK\r\n{heads}Connection: close\r\n\r\n").as_bytes());
            let _ = who.write_all(&body);
        }
    });
    (at, asked)
}

const PACKED: &str = "Content-Encoding: gzip\r\nContent-Type: application/json\r\n";

/// What is read at `url`, `most` bytes of it, and how much was handed on.
fn read(url: &str, most: u64, from: Option<u64>) -> (Result<Vec<u8>, NetError>, usize) {
    let mut all = Vec::new();
    let agent = agent_for(Duration::from_secs(20), SILENCE, AutoHeaderValue::Default);
    let came = asked_by(&agent, most, url, (from, None), &mut Said::default(), &mut |_, piece| {
        all.extend_from_slice(piece);
        Ok(())
    });
    let had = all.len();
    (came.map(|_| all), had)
}

#[test]
fn an_answer_is_asked_for_packed_and_read_as_it_was() {
    let words = "{\"data\":\"Three made-up lanterns.\"}\n".repeat(5_000).into_bytes();
    let packed = lounge_door::gzip(&words);
    assert!(packed.len() * 20 < words.len());
    let (at, asked) = gives(PACKED, packed.clone());
    assert!(matches!(read(&at, MOST, None).0, Ok(all) if all == words));
    assert!(asked.recv().expect("asked").contains("accept-encoding: gzip\r\n"));
    // Its bound is on what comes out: just as much is read whole, and a byte less is refused.
    assert!(read(&at, words.len() as u64, None).0.is_ok());
    let (came, had) = read(&at, words.len() as u64 - 1, None);
    assert!(came.is_err() && had < words.len());
    // One that is cut off, or is not what it says, is no answer.
    for wrong in [packed[..packed.len() / 2].to_vec(), packed[..packed.len() - 4].to_vec(), words.clone()] {
        assert!(matches!(read(&gives(PACKED, wrong).0, MOST, None).0, Err(NetError::Failed(_))));
    }
    // And one that comes as it is, though it might have been packed.
    assert!(matches!(read(&gives("", words.clone()).0, MOST, None).0, Ok(all) if all == words));
}

/// A small answer that unpacks to a mountain is given up at the bound, never held.
#[test]
fn a_mountain_is_refused() {
    let small = lounge_door::gzip(&vec![b' '; 64 * 1024 * 1024]);
    assert!(small.len() < 100 * 1024, "{}", small.len());
    let (came, had) = read(&gives(PACKED, small).0, 1024 * 1024, None);
    assert!(came.is_err() && had <= 1024 * 1024, "{had}");
}

/// A part of a file, a speech model and a model's words are asked for as they are.
#[test]
fn what_is_read_as_it_comes_is_not_asked_for_packed() {
    let (at, asked) = gives("", b"whole".to_vec());
    assert!(read(&at, MOST, Some(0)).0.is_ok());
    let speech = agent_for(Duration::from_secs(20), SILENCE, AutoHeaderValue::None);
    asked_by(&speech, MOST, &at, (None, None), &mut Said::default(), &mut |_, _| Ok(())).expect("read");
    let mut model = live::ask(live::Ask::new(live::Place::Model, &at), &live::Stop::new());
    assert_eq!(model.got(), live::Got::Head(live::Head { status: 200, ..live::Head::default() }));
    assert_eq!(model.rest(100).as_deref(), Ok("whole"));
    for who in ["a part", "speech", "a model"] {
        let said = asked.recv().expect("asked");
        assert!(!said.contains("accept-encoding"), "{who}: {said}");
    }
    // A model's answer that is packed though nobody asked is read all the same.
    let (at, _asked) = gives(PACKED, lounge_door::gzip(b"data: one\n\ndata: two\n"));
    let mut model = live::ask(live::Ask::new(live::Place::Model, &at), &live::Stop::new());
    assert!(matches!(model.got(), live::Got::Head(_)));
    assert_eq!(model.rest(100).as_deref(), Ok("data: one\n\ndata: two"));
}
