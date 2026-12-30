//! A second start of the app, which asks the one that is open for its window (`SecondStart.kt`): the open one listens on this computer
//! alone, to whoever knows a word that only the person's own folder says, and all that can be asked of it is that. What the folder says
//! is the app's to write and to read; this only makes it ([`Ear::says`]) and takes it ([`ask`]).
#![allow(clippy::disallowed_types)]

use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const SHOWN: &str = "shown";
const CONNECT: Duration = Duration::from_millis(500);
/// How long whoever knocks has to say its word.
const HEAR: Duration = Duration::from_secs(2);
/// How long a start waits to be told: longer than the open app takes to bring its window up.
const ANSWER: Duration = Duration::from_secs(4);
/// The longest line that is read.
const MOST: usize = 200;
const AGAIN: Duration = Duration::from_millis(250);

/// The open app's window, as whoever listens for it may ask: from a thread of its own.
pub trait Shows: Send + 'static {
    /// Brings it up: false where it could not.
    fn show(&self) -> bool;
    /// The start that asked has been told, and is leaving.
    fn told(&self) {}
}

/// The open app's ear for a second start, until it is shut.
#[derive(Debug)]
pub struct Ear {
    port: u16,
    word: String,
    version: String,
    shut: Arc<AtomicBool>,
}

impl Ear {
    /// Listens for a second start of the app's `version`.
    ///
    /// # Errors
    ///
    /// There is no port, no word or no thread to have.
    pub fn open(version: &str, window: impl Shows) -> Result<Self, String> {
        let said = |why: io::Error| why.to_string();
        let ear = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(said)?;
        let port = ear.local_addr().map_err(said)?.port();
        let word = crate::sign_in::random(32)?;
        let shut = Arc::new(AtomicBool::new(false));
        let (knows, ends) = (format!("{word} {version}"), shut.clone());
        thread::Builder::new()
            .name("a second start's asking".into())
            .spawn(move || serve(&ear, &knows, &ends, &window))
            .map_err(said)?;
        Ok(Ear { port, word, version: version.to_string(), shut })
    }

    /// Where it is asked, by which word, and of which version: for a file only the person can read.
    #[must_use]
    pub fn says(&self) -> String {
        format!("{}\n{}\n{}\n", self.port, self.word, self.version)
    }

    /// The app is closing, and answers no start from here on.
    pub fn shut(self) {
        self.shut.store(true, Ordering::SeqCst);
        // It waits for whoever comes next: this.
        let _ = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)), CONNECT);
    }
}

fn serve(ear: &TcpListener, word: &str, shut: &AtomicBool, window: &impl Shows) {
    let over = || shut.load(Ordering::SeqCst);
    while !over() {
        match ear.accept() {
            Ok((asked, _)) if !over() => {
                let told = answered(&asked, word, &over, window).unwrap_or(false);
                drop(asked);
                if told {
                    window.told();
                }
            }
            Ok(_) => {}
            // With no file left to open it fails at once, each time.
            Err(_) => thread::sleep(AGAIN),
        }
    }
}

/// Whether it was a second start that knew the word, and was told that the window is up.
fn answered(mut asked: &TcpStream, word: &str, over: &impl Fn() -> bool, window: &impl Shows) -> io::Result<bool> {
    asked.set_read_timeout(Some(HEAR))?;
    if line(asked)? != word || over() || !window.show() || over() {
        return Ok(false);
    }
    asked.write_all(format!("{SHOWN}\n").as_bytes())?;
    Ok(true)
}

/// One line said, and no more read of it than one can be long, nor for longer than one takes to say.
fn line(mut from: &TcpStream) -> io::Result<String> {
    let (mut said, mut one) = (Vec::new(), [0]);
    let until = Instant::now() + ANSWER;
    while said.len() < MOST && Instant::now() < until && from.read(&mut one)? == 1 && one != *b"\n" {
        said.push(one[0]);
    }
    Ok(String::from_utf8_lossy(&said).into_owned())
}

/// Asks the app that said `said` of itself for its window: whether it came. A build of another version is not asked.
#[must_use]
pub fn ask(said: &str, version: &str) -> bool {
    let asked = || -> Option<bool> {
        let [port, word, theirs] = said.lines().collect::<Vec<_>>().try_into().ok()?;
        if theirs != version {
            return None;
        }
        let there = SocketAddr::from((Ipv4Addr::LOCALHOST, port.parse().ok()?));
        let mut to = TcpStream::connect_timeout(&there, CONNECT).ok()?;
        to.set_read_timeout(Some(ANSWER)).ok()?;
        to.write_all(format!("{word} {version}\n").as_bytes()).ok()?;
        Some(line(&to).ok()? == SHOWN)
    };
    asked().unwrap_or(false)
}
