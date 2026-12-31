//! Two apps' link over a real socket on this machine (`DuelLinkTest`, and what it leaves out): what one sends the other reads,
//! whole and in order; what is no message, or too long to be one, ends it; and nothing listens once a table is let go of.
#![allow(clippy::disallowed_types)]

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use neue_net::table::{self, MAX, Open, Says, Socket};
use socket2::SockRef;

const SOON: Duration = Duration::from_secs(20);

type Heard = Receiver<Result<String, String>>;

/// A table on this machine alone, and who comes to it.
fn open() -> (Open, Receiver<(Socket, String)>) {
    let (to, guests) = channel();
    let came = move |guest: Result<_, String>| {
        let _ = to.send(guest.expect("a guest"));
    };
    (table::open_at(Ipv4Addr::LOCALHOST, Box::new(came), None).expect("a table"), guests)
}

fn talk(socket: Socket) -> (Says, Heard) {
    let (to, heard) = channel();
    let told = move |message| {
        let _ = to.send(message);
    };
    (table::talk(socket, Box::new(told)).expect("a link"), heard)
}

/// A host's link and a guest's, and the table they met at.
fn two() -> ((Says, Heard), (Says, Heard), Open) {
    let (table, guests) = open();
    let guest = table::dial(&table.0, table.1).expect("found");
    let (host, from) = guests.recv_timeout(SOON).expect("a guest");
    assert_eq!(from, "127.0.0.1");
    (talk(host), talk(guest), table)
}

fn next(heard: &Heard) -> Result<String, String> {
    heard.recv_timeout(SOON).expect("something in time")
}

fn say(says: &Says, words: &str) {
    says(Some(words.to_string()));
}

/// A stranger's bare socket to a table, and the link the host makes of it.
fn stranger() -> (TcpStream, (Says, Heard), Open) {
    let (table, guests) = open();
    let socket = TcpStream::connect((Ipv4Addr::LOCALHOST, table.1)).expect("a socket");
    let (host, _) = guests.recv_timeout(SOON).expect("a guest");
    (socket, talk(host), table)
}

#[test]
fn messages_cross_a_socket_whole_and_in_order() {
    let ((host, host_hears), (guest, guest_hears), _table) = two();
    let long = "\u{e9} \u{2713} \u{2014} long text ".repeat(20_000);
    let sent = ["hello", &long, "bye"];
    for words in sent {
        say(&guest, words);
    }
    for words in sent {
        assert!(next(&host_hears).as_deref() == Ok(words), "whole, and in its turn");
    }
    say(&host, "no");
    assert_eq!(next(&guest_hears).as_deref(), Ok("no"));
    for n in 0..500 {
        say(&host, &n.to_string());
    }
    for n in 0..500 {
        assert_eq!(next(&guest_hears), Ok(n.to_string()));
    }
}

#[test]
fn what_was_said_last_is_heard_before_the_end() {
    let ((host, _), (_guest, guest_hears), _table) = two();
    let long = "x".repeat(3_000_000);
    say(&host, &long);
    say(&host, "goodbye");
    host(None);
    say(&host, "after it");
    assert_eq!(next(&guest_hears).map(|words| words.len()), Ok(long.len()));
    assert_eq!(next(&guest_hears).as_deref(), Ok("goodbye"));
    assert!(next(&guest_hears).is_err(), "and then the end");
    assert!(guest_hears.recv_timeout(SOON).is_err(), "which is the last of it");
}

#[test]
fn a_link_let_go_of_closes_and_hears_no_more() {
    let ((host, host_hears), (guest, guest_hears), _table) = two();
    drop(host);
    say(&guest, "too late");
    assert!(next(&guest_hears).is_err());
    assert!(host_hears.recv_timeout(SOON).is_err(), "not what came after it, nor its own end");
}

/// A message that comes a few bytes at a time, with longer between them than what waits takes between two looks, is whole.
#[test]
fn a_message_that_comes_slowly_is_heard_whole() {
    let (mut socket, (_host, heard), _table) = stranger();
    let words = "a table far away";
    let mut all = u32::try_from(words.len()).expect("short").to_be_bytes().to_vec();
    all.extend(words.as_bytes());
    for part in all.chunks(3) {
        thread::sleep(Duration::from_millis(300));
        socket.write_all(part).expect("written");
    }
    assert_eq!(next(&heard).as_deref(), Ok(words));
    assert!(heard.try_recv().is_err());
}

/// The other side says nothing and never goes: a link let go of ends here all the same, and leaves nobody waiting.
#[test]
fn a_link_let_go_of_ends_though_the_other_side_says_nothing() {
    let (_silent, (host, heard), _table) = stranger();
    drop(host);
    assert_eq!(heard.recv_timeout(SOON), Err(std::sync::mpsc::RecvTimeoutError::Disconnected));
}

#[test]
fn a_message_longer_than_the_wire_allows_ends_the_link() {
    let lengths = [i32::try_from(MAX).expect("a length") + 1, i32::MAX, 0, -1, i32::MIN];
    for n in lengths {
        let (mut socket, (_host, heard), _table) = stranger();
        socket.write_all(&n.to_be_bytes()).expect("written");
        assert_eq!(next(&heard), Err(format!("A message of {n} bytes")));
    }
}

#[test]
fn the_longest_there_may_be_is_heard() {
    let ((_host, heard), (guest, _), _table) = two();
    say(&guest, &"y".repeat(MAX));
    assert_eq!(next(&heard).map(|words| words.len()), Ok(MAX));
}

#[test]
fn bytes_that_are_no_words_are_heard_as_marks_and_a_message_cut_short_as_the_end() {
    let (mut socket, (_host, heard), _table) = stranger();
    socket.write_all(&[0, 0, 0, 3, b'a', 0xff, b'b']).expect("written");
    assert_eq!(next(&heard).as_deref(), Ok("a\u{fffd}b"));
    // A length in two pieces is one.
    socket.write_all(&[0, 0]).expect("written");
    std::thread::sleep(Duration::from_millis(30));
    socket.write_all(&[0, 1, b'c']).expect("written");
    assert_eq!(next(&heard).as_deref(), Ok("c"));
    socket.write_all(&[0, 0, 0, 9, b'd']).expect("written");
    drop(socket);
    assert!(next(&heard).is_err());
}

#[test]
fn a_message_goes_out_as_kotlins_does() {
    let (mut socket, (host, _), _table) = stranger();
    say(&host, "\u{e9}!");
    let mut bytes = [0; 7];
    socket.read_exact(&mut bytes).expect("read");
    assert_eq!(bytes, [0, 0, 0, 3, 0xc3, 0xa9, b'!'], "its length in bytes, the highest first");
}

#[test]
fn nothing_listens_once_the_table_is_let_go_of() {
    let (table, guests) = open();
    let port = table.1;
    drop(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("it listens"));
    guests.recv_timeout(SOON).expect("a guest");
    drop(table);
    let begun = Instant::now();
    while TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok() {
        assert!(begun.elapsed() < SOON, "it listens still");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(guests.recv_timeout(SOON).is_err(), "its own last knock is no guest");
}

#[test]
fn a_table_that_is_not_there_is_not_found() {
    let (table, _guests) = open();
    let port = table.1;
    drop(table);
    let begun = Instant::now();
    while table::dial("127.0.0.1", port).is_ok() {
        assert!(begun.elapsed() < SOON, "it is found still");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(table::dial("example.org", port).is_err(), "a code names an address, and no name is ever looked up");
    assert!(table::talk(Box::new("no socket"), Box::new(|_| {})).is_err());
}

#[test]
fn this_devices_address_is_one_somebody_else_could_write_to() {
    if let Some(at) = table::lan_address() {
        assert!(!at.is_loopback() && !at.is_unspecified(), "{at}");
    }
}

#[test]
fn both_ends_ask_the_system_whether_the_other_is_there() {
    let (table, guests) = open();
    let guest = table::dial(&table.0, table.1).expect("found");
    let (host, _) = guests.recv_timeout(SOON).expect("a guest");
    for end in [&host, &guest] {
        let end = SockRef::from(end.downcast_ref::<TcpStream>().expect("the system's own"));
        assert!(end.keepalive().expect("told"));
        assert_eq!(end.tcp_keepalive_retries().expect("told"), 3);
        // Windows does not say the other two.
        #[cfg(unix)]
        {
            assert_eq!(end.tcp_keepalive_time().expect("told"), Duration::from_secs(10));
            assert_eq!(end.tcp_keepalive_interval().expect("told"), Duration::from_secs(5));
        }
        #[cfg(target_os = "linux")]
        assert_eq!(end.tcp_user_timeout().expect("told"), Some(Duration::from_secs(25)), "and an answer no longer");
    }
}

/// A lid shut: from one moment on every packet of the link is dropped, and neither end hears of it. Run in a network of its
/// own, which takes `unshare`, `python3` and `nft`:
/// `unshare -rn cargo test -p neue-net --test table -- --ignored a_line_gone --exact --nocapture`.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "about two minutes, in a network namespace of its own"]
fn a_line_gone_without_a_goodbye_is_told_of_within_half_a_minute() {
    use std::process::Command;
    use std::thread::sleep;

    let run = |program: &str, args: &[&str]| {
        let done = Command::new(program).args(args).status().expect("a program this test needs");
        assert!(done.success(), "{program} {args:?}");
    };
    let nft = |rule: &str| run("nft", &[rule]);
    let links = std::fs::read_to_string("/proc/net/dev").expect("the network").lines().skip(2).count();
    assert_eq!(links, 1, "only in a network of its own, where nothing but this test loses its packets");
    let up = "import socket, fcntl, struct\n\
              fcntl.ioctl(socket.socket(), 0x8914, struct.pack('16sh14x', b'lo', 1))";
    run("python3", &["-c", up]);
    nft("add table inet lid");
    nft("add chain inet lid shut { type filter hook input priority 0; }");

    // Nothing said since; a move of the host's on its way as the lid shuts; and a move said long after.
    for said_after in [None, Some(Duration::ZERO), Some(Duration::from_secs(8))] {
        let ((host, host_hears), (guest, guest_hears), table) = two();
        say(&guest, "here");
        assert_eq!(next(&host_hears).as_deref(), Ok("here"));
        // Quiet and well for longer than it takes to call a line dead: nobody is told anything.
        let quiet = Duration::from_secs(if said_after.is_none() { 40 } else { 1 });
        sleep(quiet);
        assert!(host_hears.try_recv().is_err() && guest_hears.try_recv().is_err(), "a quiet line is no dead one");
        say(&host, "still");
        assert_eq!(next(&guest_hears).as_deref(), Ok("still"));

        let shut = Instant::now();
        nft(&format!("add rule inet lid shut tcp dport {} drop", table.1));
        nft(&format!("add rule inet lid shut tcp sport {} drop", table.1));
        if let Some(after) = said_after {
            sleep(after);
            say(&host, "a move");
        }
        let half = Duration::from_secs(30);
        let host_end = host_hears.recv_timeout(half);
        let told = shut.elapsed();
        assert!(matches!(host_end, Ok(Err(_))), "the host is told: {host_end:?} after {told:?}");
        let guest_end = guest_hears.recv_timeout(half.saturating_sub(shut.elapsed()));
        assert!(matches!(guest_end, Ok(Err(_))), "and the guest: {guest_end:?}");
        println!("said after {said_after:?}: the host was told after {told:?}, {host_end:?}");
        nft("flush chain inet lid shut");
    }
}
