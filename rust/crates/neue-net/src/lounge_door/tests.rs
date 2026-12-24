use std::io::Read;
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use super::{WRITE_TIME, send, time_for};

#[test]
fn an_answer_has_a_time_for_the_whole_of_it_however_slowly_it_is_read() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("a port");
    let mut reads = TcpStream::connect(listener.local_addr().expect("its port")).expect("the reader");
    let (to, _) = listener.accept().expect("the writer");
    // A little is taken all the while, so that no single write waits long.
    thread::spawn(move || {
        let mut some = vec![0; 64 * 1024];
        while reads.read(&mut some).is_ok_and(|n| n > 0) {
            thread::sleep(Duration::from_millis(50));
        }
    });
    let begun = Instant::now();
    let long = vec![0; 64 * 1024 * 1024];
    assert!(send(&to, &long, begun + Duration::from_millis(600)).is_err());
    assert!((600..1500).contains(&begun.elapsed().as_millis()), "{:?}", begun.elapsed());
    assert!(send(&to, b"x", begun).is_err(), "no time is left");
}

#[test]
fn a_long_body_has_longer() {
    assert_eq!(time_for(0), WRITE_TIME);
    assert_eq!(time_for(4 * 1024 * 1024), WRITE_TIME + Duration::from_secs(256));
}
