//! A made-up desk for a phone on this computer's emulator to be paired with (`approves.py`): the app's own remote server, with one question
//! waiting, and nothing behind it. What the phone sends is judged as a desk judges it, and only written down.
//!
//!     cargo run -p neue-android --example desk -- <code.bmp>
//!
//! Its pairing code, good for ten minutes and one phone, is drawn into <code.bmp>, for the phone to read as a picture. The emulator knows this
//! computer as 10.0.2.2, and the server listens on this computer alone. A line a thing on standard output, until its input ends:
//!
//!     ready
//!     paired
//!     yes <n>: <the words the phone's prompt has to show, in one line>
//!     other: <what else was asked of it>
//!     log: <the server's own word>

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::ai::remote::remote_devices::RemoteDevice;
use neue_core::ai::remote::remote_feed::{self, Question, RemoteFeed};
use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_net::identity::Identity;
use neue_net::remote_server::{Desk, RemoteServer};
use neue_pages::qr::QrMatrix;

/// This computer, as an emulator on it calls it.
const HERE: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 2, 2));
/// What Ai is called on the phone, in the prompt's words.
const NAME: &str = "Ai";
/// Pixels a module of the code, and the white modules round it.
const MODULE: usize = 8;
const QUIET: usize = 4;

#[derive(Default)]
struct MadeUp {
    phones: Mutex<Vec<RemoteDevice>>,
    /// How many questions were answered with a yes.
    answered: AtomicUsize,
}

impl MadeUp {
    /// The question that waits now: another after each yes, so that no yes is good for two.
    fn question(&self) -> Question {
        let n = self.answered.load(Ordering::SeqCst) + 1;
        let title = format!("Count the made-up lanterns of row {n}");
        let mut asked = Question {
            conversation: "made-up".into(),
            id: format!("q{n}"),
            who: "t1, a scout".into(),
            title,
            detail: "Nothing is counted.".into(),
            print: String::new(),
            too_long: false,
        };
        asked.print = remote_messages::print_question(&asked);
        asked
    }
}

struct Shared(Arc<MadeUp>);

impl Desk for Shared {
    fn devices(&self) -> Vec<RemoteDevice> {
        self.0.phones.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn save(&self, devices: &[RemoteDevice]) -> Result<(), String> {
        *self.0.phones.lock().unwrap_or_else(PoisonError::into_inner) = devices.to_vec();
        Ok(())
    }

    fn profiles(&self) -> Vec<String> {
        Vec::new()
    }

    fn apply(&self, _: &RemoteDevice, message: &RemoteMessage) -> Result<String, String> {
        let waits = self.0.question();
        let RemoteMessage::Answer(answer) = message else {
            println!("other: {message:?}");
            return Err("A made-up desk takes a yes, and nothing else.".into());
        };
        if answer.reply != remote_messages::YES || answer.question != waits.id || answer.print != waits.print {
            println!("other: {message:?}");
            return Err("That question is no longer waiting.".into());
        }
        let words = remote_messages::words(message, NAME, &waits.title).unwrap_or_default();
        let n = self.0.answered.fetch_add(1, Ordering::SeqCst) + 1;
        println!("yes {n}: {}", words.replace('\n', " "));
        Ok("Taken.".into())
    }

    fn log(&self, line: &str) {
        println!("log: {line}");
    }

    fn paired(&self, _: &RemoteDevice) {
        println!("paired");
    }

    fn feed(&self) -> String {
        let feed = RemoteFeed { questions: vec![self.0.question()], ..RemoteFeed::default() };
        remote_feed::encode(&feed).unwrap_or_default()
    }

    fn now(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
    }
}

/// `code` as a picture Android reads, 24 bits a pixel and its last row first.
fn bitmap(code: &QrMatrix) -> Vec<u8> {
    let side = (code.size + QUIET * 2) * MODULE;
    let row = (side * 3).next_multiple_of(4);
    let whole = |n: usize| u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes();
    let mut out = b"BM".to_vec();
    for part in [whole(54 + row * side), whole(0), whole(54), whole(40), whole(side), whole(side)] {
        out.extend(part);
    }
    out.extend([1, 0, 24, 0]);
    for part in [whole(0), whole(row * side), whole(2_835), whole(2_835), whole(0), whole(0)] {
        out.extend(part);
    }
    for y in (0..side).rev() {
        let from = out.len();
        for x in 0..side {
            let at = |n: usize| (n / MODULE).checked_sub(QUIET).filter(|n| *n < code.size);
            let dark = at(x).zip(at(y)).is_some_and(|(x, y)| code.dark(x, y));
            out.extend([if dark { 0 } else { 255 }; 3]);
        }
        out.resize(from + row, 0);
    }
    out
}

fn main() -> Result<(), String> {
    let picture = std::env::args().nth(1).ok_or("desk <code.bmp>")?;
    let desk = Shared(Arc::default());
    let who = Identity::make("a made-up desk", desk.now())?;
    let server = RemoteServer::new(Arc::new(who), Box::new(desk));
    server.start(IpAddr::V4(Ipv4Addr::LOCALHOST), 0)?;
    let code = QrMatrix::of(&server.open_window(HERE)?).ok_or("the code does not fit")?;
    std::fs::write(&picture, bitmap(&code)).map_err(|why| format!("{picture}: {why}"))?;
    println!("ready");
    // It stands for as long as whoever began it does.
    let _ = std::io::stdin().read_to_end(&mut Vec::new());
    server.close();
    Ok(())
}
