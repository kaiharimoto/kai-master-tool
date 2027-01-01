//! A name with addresses that nobody answers at.

#![allow(clippy::disallowed_types)] // Its own server's.

use std::net::{Ipv4Addr, SocketAddr, TcpListener};
use std::time::{Duration, Instant};

use ureq::Agent;
use ureq::unversioned::resolver::{ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::NextTimeout;

use super::*;

const MINUTE: Duration = Duration::from_mins(1);

fn at(last: u8) -> SocketAddr {
    SocketAddr::from(([192, 0, 2, last], 443))
}

/// What an address does.
#[derive(Clone, Copy)]
enum Does {
    /// Answers after so many milliseconds.
    Answers(u64),
    SaysNothing,
    Refuses,
    /// It is stopped as this one is tried.
    Stopped,
}

/// What came of it, and each address that was tried with how long it was waited for.
type Tried = (Result<u8, Option<&'static str>>, Vec<(u8, u128)>);

fn tried(all_do: &[Does], within: Duration) -> Tried {
    let mut all = Vec::new();
    let to = (0..all_do.len()).map(|n| at(u8::try_from(n).expect("few"))).collect();
    let mut one = |to: SocketAddr, wait: Duration| {
        let SocketAddr::V4(four) = to else { panic!("{to}") };
        let n = four.ip().octets()[3];
        all.push((n, wait.as_millis()));
        match all_do[usize::from(n)] {
            Does::Answers(after) if Duration::from_millis(after) <= wait => Ok(n),
            Does::Refuses => Err("no"),
            Does::Stopped => Err("stopped"),
            _ => Err("late"),
        }
    };
    let came = first(to, Instant::now() + within, &mut one, &|why| match *why {
        "late" => Of::Late,
        "no" => Of::No,
        _ => Of::Neither,
    });
    (came, all)
}

#[test]
fn the_next_address_is_tried_after_a_quarter_of_a_second() {
    const NEVER: Does = Does::SaysNothing;
    assert_eq!(tried(&[NEVER, Does::Answers(20)], MINUTE), (Ok(1), vec![(0, 250), (1, 250)]));
    // One that is slow is reached the second time round, and what refused is not asked again.
    let slow = tried(&[NEVER, Does::Refuses, Does::Answers(600)], MINUTE);
    assert_eq!(slow, (Ok(2), vec![(0, 250), (1, 250), (2, 250), (0, 1000), (2, 1000)]));
    // The only one there is has all the time, and so has the one that is left.
    let (came, all) = tried(&[Does::Answers(9_000)], MINUTE);
    assert!(came == Ok(0) && all.len() == 1 && all[0].1 > 59_000, "{all:?}");
    let (came, all) = tried(&[Does::Refuses, Does::Answers(9_000)], MINUTE);
    assert!(came == Ok(1) && all[1..].iter().all(|(n, wait)| *n == 1 && *wait > 59_000), "{all:?}");
    let (came, all) = tried(&[Does::Refuses, Does::Refuses], MINUTE);
    assert!(came == Err(Some("no")) && all.len() == 2, "both said no, and that is the end: {all:?}");
    // One that is stopped asks no other address, whatever those would do.
    let stopped = tried(&[NEVER, Does::Stopped, Does::Answers(20)], MINUTE);
    assert_eq!(stopped, (Err(Some("stopped")), vec![(0, 250), (1, 250)]));
    assert_eq!(tried(&[], MINUTE).0, Err(None));
    assert_eq!(tried(&[NEVER], Duration::ZERO), (Err(None), vec![]));
}

/// Looks up what it is told.
#[derive(Debug)]
struct Says(Vec<SocketAddr>);

impl Resolver for Says {
    fn resolve(
        &self,
        _: &ureq::http::Uri,
        _: &ureq::config::Config,
        _: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let mut all = self.empty();
        self.0.iter().for_each(|one| all.push(*one));
        Ok(all)
    }
}

/// An address that swallows what is sent, as a dead way out does: its queue is full, so nobody who asks is answered. Kept while what is
/// given back is.
#[cfg(target_os = "linux")]
fn swallows() -> (SocketAddr, Vec<socket2::Socket>) {
    use socket2::{Domain, Socket, Type};
    let made = || Socket::new(Domain::IPV4, Type::STREAM, None).expect("a socket");
    let door = made();
    door.bind(&SocketAddr::from((Ipv4Addr::LOCALHOST, 0)).into()).expect("a port");
    door.listen(0).expect("it listens");
    let at = door.local_addr().expect("its address");
    let mut all = vec![door];
    for _ in 0..4 {
        let one = made();
        one.set_nonblocking(true).expect("it waits for nothing");
        let _ = one.connect(&at);
        all.push(one);
    }
    (at.as_socket().expect("an address"), all)
}

/// A server's answer over real sockets, though the addresses before its own say nothing, and what is said where nobody is there.
#[test]
fn a_request_goes_past_an_address_nobody_answers_at() {
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let there = door.local_addr().expect("its address");
    std::thread::spawn(move || {
        for who in door.incoming() {
            use std::io::{Read, Write};
            let mut who = who.expect("somebody");
            let _ = who.read(&mut [0; 4096]);
            let _ = who.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
        }
    });
    let ask = |all: Vec<SocketAddr>, within: Duration| {
        let config = Agent::config_builder().proxy(None).timeout_connect(Some(within)).build();
        let began = Instant::now();
        let came = Agent::with_parts(config, connector(), Says(all)).get("http://lantern.example/").call();
        (came.map(|mut answer| answer.body_mut().read_to_string().expect("words")), began.elapsed())
    };
    // Kept for documents alone (RFC 5737): nobody is there, on any network. Some answer at once that there is no way, which is as good.
    let (came, took) = ask(vec![at(1), at(2), there], MINUTE);
    assert_eq!(came.expect("it answers"), "ok");
    assert!(took < Duration::from_secs(5), "{took:?}");
    #[cfg(target_os = "linux")]
    {
        let ((one, _queue), (two, _another)) = (swallows(), swallows());
        let (came, took) = ask(vec![one, two, there], Duration::from_secs(30));
        assert_eq!(came.expect("it answers"), "ok");
        assert!((SOON * 2..Duration::from_secs(5)).contains(&took), "{took:?}");
        // Stopped as the first is waited for, it is over with the next that answers: it does not go round the silent ones to the end of the time.
        let config = Agent::config_builder().proxy(None).timeout_connect(Some(Duration::from_secs(20))).build();
        let agent = Agent::with_parts(config, connector(), Says(vec![one, two, there, there]));
        let (its, began) = (agent.clone(), Instant::now());
        let hand = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            its.shutdown();
        });
        assert!(agent.get("http://lantern.example/").call().is_err());
        hand.join().expect("stopped");
        assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
        // Where nobody answers at all, it is over when its time is.
        let (came, took) = ask(vec![one, two], Duration::from_secs(1));
        assert!(matches!(came, Err(ureq::Error::Timeout(_))) && took < Duration::from_secs(5), "{took:?}");
    }
    let gone = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port").local_addr().expect("its address");
    let (came, took) = ask(vec![gone], MINUTE);
    assert!(matches!(came, Err(ureq::Error::Io(_))) && took < Duration::from_secs(5), "{took:?}");
}
