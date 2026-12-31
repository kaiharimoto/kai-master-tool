//! The cards' pictures as the door asks their maker for them (LATER 47): one at a time, and while the maker does not answer nobody else waits
//! for it. Who is told *later* asks again by themselves.

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use neue_net::NetError;

/// How long one waits for the picture that is asked for before theirs.
const TURN: Duration = Duration::from_secs(3);
/// How long the maker is left alone once it did not answer, or said that it is asked too fast.
const REST: Duration = Duration::from_secs(20);
/// How often it is looked whether it is their turn.
const LOOK: Duration = Duration::from_millis(20);

/// What came of asking.
#[derive(Debug, PartialEq, Eq)]
pub enum Got {
    /// Its bytes.
    Here(Vec<u8>),
    /// The maker has none, or what it sent is no answer.
    None,
    /// It did not answer, was asked too fast, or is asked for another.
    Later,
}

/// The one line to the maker.
pub struct Turns {
    /// Until when it is not asked; taken while it is.
    rests: Mutex<Option<Instant>>,
    turn: Duration,
    rest: Duration,
}

impl Default for Turns {
    fn default() -> Self {
        Turns { rests: Mutex::default(), turn: TURN, rest: REST }
    }
}

impl Turns {
    fn turn(&self) -> Option<MutexGuard<'_, Option<Instant>>> {
        let since = Instant::now();
        loop {
            match self.rests.try_lock() {
                Ok(held) => return Some(held),
                Err(TryLockError::Poisoned(held)) => return Some(held.into_inner()),
                Err(TryLockError::WouldBlock) if since.elapsed() >= self.turn => return None,
                Err(TryLockError::WouldBlock) => thread::sleep(LOOK),
            }
        }
    }

    /// `ask`ed in its turn. `kept` looks first whether whoever was before it had the same.
    pub fn get(&self, kept: impl Fn() -> Option<Vec<u8>>, ask: impl FnOnce() -> Result<Vec<u8>, NetError>) -> Got {
        let Some(mut rests) = self.turn() else { return kept().map_or(Got::Later, Got::Here) };
        if let Some(kept) = kept() {
            return Got::Here(kept);
        }
        if rests.is_some_and(|until| Instant::now() < until) {
            return Got::Later;
        }
        *rests = None;
        match ask() {
            Ok(bytes) => Got::Here(bytes),
            Err(why) if why.on_the_way() || matches!(why, NetError::Status(408 | 429)) => {
                *rests = Some(Instant::now() + self.rest);
                Got::Later
            }
            Err(_) => Got::None,
        }
    }

    /// A line whose waits are a test's.
    #[cfg(test)]
    fn of(turn: Duration, rest: Duration) -> Self {
        Turns { rests: Mutex::default(), turn, rest }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;
    use std::sync::mpsc::channel;

    use super::*;

    fn nobody() -> Result<Vec<u8>, NetError> {
        Err(NetError::Failed("nobody answered".into()))
    }

    #[test]
    fn a_maker_that_does_not_answer_is_left_alone_for_a_while() {
        let line = Turns::of(Duration::from_secs(20), Duration::from_millis(200));
        assert_eq!(line.get(|| None, nobody), Got::Later);
        let asked = Cell::new(false);
        let again = || {
            line.get(
                || None,
                || {
                    asked.set(true);
                    Ok(vec![1])
                },
            )
        };
        assert_eq!((again(), asked.get()), (Got::Later, false), "the rest are told so at once");
        assert_eq!(line.get(|| Some(vec![7]), nobody), Got::Here(vec![7]), "one that is kept is given all the same");
        thread::sleep(Duration::from_millis(250));
        assert_eq!((again(), asked.get()), (Got::Here(vec![1]), true));
        // One that is asked too fast, or that gave up waiting, has it another time.
        for later in [429, 408] {
            let line = Turns::of(Duration::from_secs(20), Duration::from_secs(20));
            assert_eq!(line.get(|| None, || Err(NetError::Status(later))), Got::Later, "{later}");
            assert_eq!(line.get(|| None, || Ok(vec![1])), Got::Later, "{later}: and is left alone");
        }
        // One it has not is no reason to leave it alone.
        assert_eq!(line.get(|| None, || Err(NetError::Status(404))), Got::None);
        assert_eq!(line.get(|| None, || Ok(vec![2])), Got::Here(vec![2]));
    }

    #[test]
    fn nobody_waits_long_behind_one_that_hangs() {
        let line = Arc::new(Turns::of(Duration::from_millis(60), Duration::from_secs(20)));
        let ((asked, hears), (go, waits)) = (channel(), channel::<()>());
        let theirs = line.clone();
        let hangs = thread::spawn(move || {
            theirs.get(
                || None,
                || {
                    asked.send(()).expect("told");
                    let _ = waits.recv_timeout(Duration::from_secs(20));
                    Ok(vec![3])
                },
            )
        });
        hears.recv().expect("asked");
        let since = Instant::now();
        assert_eq!(line.get(|| None, || Ok(vec![4])), Got::Later);
        assert!(since.elapsed() < Duration::from_secs(10));
        go.send(()).expect("let go");
        assert_eq!(hangs.join().expect("ended"), Got::Here(vec![3]));
    }
}
