//! A server of our own on this device, for the tests of what reaches a model: it answers what it was given, and says what it
//! was asked.
#![allow(clippy::disallowed_types)] // The servers are the tests' own.
#![allow(dead_code)] // Not every file of tests uses all of it.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

/// A server that answers each who asks with the next of `answers`, a whole HTTP answer; what each asked comes by the
/// channel. After the last, it says nothing and holds on.
pub fn server<A: AsRef<[u8]> + Send + 'static>(answers: Vec<A>) -> (String, Receiver<String>) {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}", door.local_addr().expect("its address"));
    let (told, asked) = channel();
    thread::spawn(move || {
        let mut held = Vec::new();
        for (n, who) in door.incoming().enumerate() {
            let Ok(mut who) = who else { return };
            let _ = told.send(heard(&mut who));
            match answers.get(n).map(AsRef::as_ref) {
                // One that begins so is written and then held open.
                Some(answer) if answer.starts_with(b"hold:") => {
                    let _ = who.write_all(&answer[5..]);
                    held.push(who);
                }
                Some(answer) => drop(who.write_all(answer)),
                None => held.push(who),
            }
        }
    });
    (at, asked)
}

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

pub fn answer(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}
