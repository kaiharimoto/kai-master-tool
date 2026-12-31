//! A request's errors, against a server of the test's own.
#![allow(clippy::disallowed_types)]

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::thread;

use super::*;

/// An error is its status, with how long the server asks to be left alone beside it, and what it wrote is nobody's bytes.
#[test]
fn an_error_says_how_long_to_wait() {
    let server = TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}/a.jpg", server.local_addr().expect("an address"));
    let agent: Agent = Agent::config_builder().proxy(None).max_redirects(0).build().into();
    for (head, status, wait) in [
        ("429 Too Many Requests\r\nRetry-After: 41", 429, Some(41)),
        ("503 Busy\r\nretry-after: Thu, 01 Jan 2099 00:00:00 GMT", 503, Some(180)),
        ("429 Too Many Requests", 429, None),
        ("404 Not Found", 404, None),
    ] {
        thread::scope(|scope| {
            scope.spawn(|| {
                let (mut to, _) = server.accept().expect("asked");
                let mut asked = [0; 4096];
                let _ = to.read(&mut asked).expect("a request");
                write!(to, "HTTP/1.1 {head}\r\nContent-Length: 4\r\nConnection: close\r\n\r\npage").expect("answered");
            });
            let (mut came, mut waits) = (0, None);
            let took = &mut |_: u64, piece: &[u8]| {
                came += piece.len();
                Ok(())
            };
            let why = asked_by(&agent, MOST, &url, None, &mut waits, took).expect_err("an error");
            assert!(matches!(why, NetError::Status(code) if code == status), "{head}: {why}");
            assert_eq!((waits, came), (wait.map(Duration::from_secs), 0), "{head}");
        });
    }
}
