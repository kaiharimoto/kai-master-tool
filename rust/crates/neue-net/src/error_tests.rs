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
            let (mut came, mut said) = (0, Said::default());
            let took = &mut |_: u64, piece: &[u8]| {
                came += piece.len();
                Ok(())
            };
            let why = asked_by(&agent, MOST, &url, (None, None), &mut said, took).expect_err("an error");
            assert!(matches!(why, NetError::Status(code) if code == status), "{head}: {why}");
            assert_eq!((said.wait, came), (wait.map(Duration::from_secs), 0), "{head}");
        });
    }
}

/// A picture asked for again (B1580): the server is told when what is here last changed, and says when what it sends did.
#[test]
fn only_what_changed_since_is_sent() {
    const THEN: &str = "Thu, 01 Jan 2026 00:00:00 GMT";
    const LATER: &str = "Fri, 02 Jan 2026 00:00:00 GMT";
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let url = format!("http://{}/", server.local_addr().expect("its address"));
    let agent: Agent = Agent::config_builder().proxy(None).max_redirects(0).build().into();
    let answers = |head: &'static str, since: Option<&str>| {
        thread::scope(|scope| {
            let asked = scope.spawn(|| {
                let (mut to, _) = server.accept().expect("asked");
                let mut asked = vec![0; 4096];
                let length = to.read(&mut asked).expect("a request");
                write!(to, "HTTP/1.1 {head}\r\nConnection: close\r\n\r\n").expect("answered");
                String::from_utf8_lossy(&asked[..length]).to_lowercase()
            });
            let mut said = Said::default();
            let took = asked_by(&agent, MOST, &url, (None, since), &mut said, &mut |_, _| Ok(()));
            (took, said.modified, asked.join().expect("its request"))
        })
    };
    let (took, _, asked) = answers("304 Not Modified", Some(THEN));
    assert!(matches!(took, Err(NetError::Status(304))), "{took:?}");
    assert!(asked.contains(&format!("if-modified-since: {}", THEN.to_lowercase())), "{asked}");
    let (took, modified, asked) =
        answers("200 OK\r\nLast-Modified: Fri, 02 Jan 2026 00:00:00 GMT\r\nContent-Length: 0", None);
    assert!(matches!(took, Ok(200)) && !asked.contains("if-modified-since"), "{took:?}: {asked}");
    assert_eq!(modified.as_deref(), Some(LATER));
    assert!(matches!(newer("https://elsewhere.example/1.jpg", None), Err(NetError::Refused(_))));
}

/// B1853: half of the cards came, and the line stayed open with no more on it. The piece that does not come ends it, however much came before.
#[test]
fn a_line_that_goes_silent_in_the_middle_is_cut() {
    let server = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}/", server.local_addr().expect("its address"));
    let (over, ends) = std::sync::mpsc::channel::<()>();
    let gives = thread::spawn(move || {
        let (mut line, _) = server.accept().expect("asked");
        let _ = line.read(&mut [0; 4_096]);
        line.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 300\r\n\r\n").expect("its head");
        // Slower in all than one piece may be, and each in its time.
        for _ in 0..4 {
            line.write_all(&[b'x'; 50]).expect("a piece");
            thread::sleep(Duration::from_millis(150));
        }
        let _ = ends.recv();
    });
    let agent = agent_for(Duration::from_mins(5), Duration::from_millis(400), AutoHeaderValue::None);
    let (began, mut came) = (std::time::Instant::now(), 0);
    let took = asked_by(&agent, 1_000, &at, (None, None), &mut Said::default(), &mut |_, piece| {
        came += piece.len();
        Ok(())
    });
    assert!(matches!(took, Err(NetError::Failed(_))) && came == 200, "{took:?} after {came}");
    assert!(began.elapsed() < Duration::from_secs(20), "{:?}", began.elapsed());
    drop(over);
    gives.join().expect("over");
}
