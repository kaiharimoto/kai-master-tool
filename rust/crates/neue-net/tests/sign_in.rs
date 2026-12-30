//! Where a sign-in comes back to, on real sockets of this machine alone.
#![allow(clippy::disallowed_types)]

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

use neue_net::sign_in::{come_back_at, random};

const TIME: Duration = Duration::from_secs(20);

fn port() -> u16 {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port").local_addr().expect("an address").port()
}

fn ask(port: u16, target: &str) -> String {
    let mut said = String::new();
    for _ in 0..3_000 {
        if let Ok(mut browser) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)) {
            write!(browser, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").expect("asked");
            let _ = browser.read_to_string(&mut said);
            return said;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("nobody listens");
}

#[test]
fn the_browser_s_answer_is_handed_on_and_nothing_else_is_served() {
    let port = port();
    let waits = thread::spawn(move || come_back_at(port, TIME, ("<p>Back</p>", "a~b"), &|| false));
    for other in [
        "/",
        "/favicon.ico",
        "/?code=1",
        "/x?state=a~b&code=2",
        "",
        "/?state=x&code=1",
        "/?error=words&state=x",
        "/?state=a%7Ebc",
        "/?state=a~b&state=x&code=1",
    ] {
        assert!(ask(port, other).starts_with("HTTP/1.1 404"), "{other}");
    }
    // A server may write any of its letters by their numbers.
    let said = ask(port, "/?state=a%7Eb&code=c");
    assert!(said.starts_with("HTTP/1.1 200 OK") && said.ends_with("<p>Back</p>"), "{said}");
    assert_eq!(waits.join().expect("ended").as_deref(), Ok("state=a%7Eb&code=c"));
    assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err(), "it listens no more");
}

#[test]
fn it_ends_when_it_is_let_go_of_when_time_is_up_and_where_the_port_is_taken() {
    let said = |time, stop: bool| come_back_at(port(), time, ("", "s"), &|| stop).expect_err("ended");
    assert!(said(TIME, true).contains("let go"));
    assert!(said(Duration::from_millis(10), false).contains("within five minutes"));
    // A name both of this machine's own addresses answer to: both are taken.
    let taken = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let port = taken.local_addr().expect("an address").port();
    if let Ok(_six) = TcpListener::bind(("::1", port)) {
        assert!(come_back_at(port, TIME, ("", "s"), &|| false).expect_err("taken").contains(&port.to_string()));
    }
}

#[test]
fn what_a_sign_in_is_known_by_is_long_plain_and_never_the_same() {
    let (one, other) = (random(64).expect("some"), random(64).expect("some"));
    assert_eq!((one.len(), other.len()), (64, 64));
    assert_ne!(one, other);
    assert!(one.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~".contains(&b)), "{one}");
    assert_eq!(random(0).expect("none"), "");
}
