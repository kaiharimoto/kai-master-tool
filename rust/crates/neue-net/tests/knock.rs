//! *Test the address* against a door of this computer's, and against what is none.

#![allow(clippy::unwrap_used, clippy::disallowed_types)]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

use neue_core::duel::lounge::lounge_probe::{self, Asked, Came, Verdict};
use neue_net::knock::knock;
use neue_net::lounge_door::{self as door, Behind};
use neue_net::ws::Says;

struct Nobody;

impl Behind for Nobody {
    fn passcode(&self) -> Option<String> {
        None
    }
    fn page(&self, _: &str) -> Option<Arc<Vec<u8>>> {
        None
    }
    fn cards(&self) -> (u64, Arc<Vec<u8>>) {
        (0, Arc::default())
    }
    fn art(&self, _: bool, _: i32) -> Option<Vec<u8>> {
        None
    }
    fn opened(&self, _: u64, _: Says) {}
    fn heard(&self, _: u64, _: String) {}
    fn gone(&self, _: u64) {}
    fn now(&self) -> i64 {
        0
    }
}

/// What the check says of whatever answers at an address of this computer's.
fn asked(address: &str, door: &str) -> (Verdict, String) {
    let url = lounge_probe::url(address, "n0nce").unwrap();
    let answer = knock(&url);
    let came = match &answer {
        Ok((status, body)) => Came { status: Some(i32::from(*status)), body: Some(body), error: None },
        Err(why) => Came { status: None, body: None, error: Some(why) },
    };
    let probe = lounge_probe::read(&came, &Asked { nonce: "n0nce", door: Some(door), port: 1, address });
    (probe.verdict, probe.words)
}

/// A server that says one thing to the first who asks.
fn says(answer: &'static str) -> String {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    thread::spawn(move || {
        let (mut to, _) = listener.accept().unwrap();
        let _ = to.read(&mut [0; 2048]);
        let _ = to.write_all(answer.as_bytes());
    });
    format!("http://127.0.0.1:{port}")
}

#[test]
fn a_door_is_known_and_what_is_none_is_said() {
    let holds = door::open(Box::new(Nobody), "this-one", 0, false).unwrap();
    let here = format!("http://127.0.0.1:{}", holds.port);
    assert_eq!(asked(&here, "this-one").0, Verdict::Ok);
    let (verdict, words) = asked(&here, "that-one");
    assert!(verdict == Verdict::Fail && words.contains("Another computer's Lounge"), "{words}");
    let gone = {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port())
    };
    assert!(asked(&gone, "x").1.contains("refused the connection"), "{}", asked(&gone, "x").1);
    let away = says("HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/api/ping\r\nContent-Length: 0\r\n\r\n");
    assert!(asked(&away, "x").1.contains("sends visitors elsewhere (302)"));
    let none = says("HTTP/1.1 530 Nothing\r\nContent-Length: 4\r\n\r\n1033");
    assert!(asked(&none, "x").1.contains("the tunnel is not connected"));
}

#[test]
fn numbers_of_chance_are_others_each_time() {
    let some: std::collections::HashSet<u64> = (0..100).map(|_| door::chance()).collect();
    assert_eq!(some.len(), 100);
}
