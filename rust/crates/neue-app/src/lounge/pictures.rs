//! The cards' pictures as the door asks their maker for them (LATER 47): one at a time, and while the maker does not answer nobody else waits
//! for it. Who is told *later* asks again by themselves.

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::sync::web_dav_store::WAIT_MOST_MS;
use neue_net::{Missed, NetError};

/// How long one waits for the picture that is asked for before theirs.
const TURN: Duration = Duration::from_secs(3);
/// How long the maker is left alone once it did not answer, or said that it is asked too fast, and not for how long: twice as long each
/// time after that until it answers.
const REST: Duration = Duration::from_secs(20);
/// The longest it is left alone, as long as a server that says it is.
const MOST: Duration = Duration::from_millis(WAIT_MOST_MS.unsigned_abs());
/// How often it is looked whether it is their turn.
const LOOK: Duration = Duration::from_millis(20);

/// What came of asking.
#[derive(Debug, PartialEq, Eq)]
pub enum Got {
    /// Its bytes.
    Here(Vec<u8>),
    /// The maker has none, or what it sent is no answer.
    None,
    /// It did not answer, was asked too fast, or is asked for another: it may be had in as long.
    Later(Duration),
}

/// The maker's own rest.
#[derive(Default)]
struct Rests {
    /// Until when it is not asked.
    until: Option<Instant>,
    /// How often in a row it did not answer.
    missed: u32,
}

/// The one line to the maker.
pub struct Turns {
    /// Taken while it is asked.
    rests: Mutex<Rests>,
    turn: Duration,
    rest: Duration,
}

impl Default for Turns {
    fn default() -> Self {
        Turns { rests: Mutex::default(), turn: TURN, rest: REST }
    }
}

impl Turns {
    fn turn(&self) -> Option<MutexGuard<'_, Rests>> {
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
    pub fn get(&self, kept: impl Fn() -> Option<Vec<u8>>, ask: impl FnOnce() -> Result<Vec<u8>, Missed>) -> Got {
        let Some(mut rests) = self.turn() else { return kept().map_or(Got::Later(self.turn), Got::Here) };
        if let Some(kept) = kept() {
            return Got::Here(kept);
        }
        let left = rests.until.map(|until| until.saturating_duration_since(Instant::now()));
        if let Some(left) = left.filter(|left| !left.is_zero()) {
            return Got::Later(left);
        }
        let got = match ask() {
            Ok(bytes) => Got::Here(bytes),
            Err(Missed { why, wait }) if why.on_the_way() || matches!(why, NetError::Status(408 | 429)) => {
                let grown = self.rest.saturating_mul(2_u32.saturating_pow(rests.missed));
                let wait = wait.filter(|wait| !wait.is_zero()).unwrap_or(grown).min(MOST);
                *rests = Rests { until: Some(Instant::now() + wait), missed: rests.missed.saturating_add(1) };
                return Got::Later(wait);
            }
            Err(_) => Got::None,
        };
        *rests = Rests::default();
        got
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

    fn fails(why: NetError) -> Result<Vec<u8>, Missed> {
        Err(why.into())
    }

    fn nobody() -> Result<Vec<u8>, Missed> {
        fails(NetError::Failed("nobody answered".into()))
    }

    #[test]
    fn a_maker_that_does_not_answer_is_left_alone_for_a_while() {
        let rest = Duration::from_millis(200);
        let line = Turns::of(Duration::from_secs(20), rest);
        assert_eq!(line.get(|| None, nobody), Got::Later(rest));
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
        assert!(matches!(again(), Got::Later(left) if left <= rest) && !asked.get(), "the rest are told so at once");
        assert_eq!(line.get(|| Some(vec![7]), nobody), Got::Here(vec![7]), "one that is kept is given all the same");
        thread::sleep(Duration::from_millis(250));
        assert_eq!((again(), asked.get()), (Got::Here(vec![1]), true));
        // One it has not is no reason to leave it alone.
        assert_eq!(line.get(|| None, || fails(NetError::Status(404))), Got::None);
        assert_eq!(line.get(|| None, || Ok(vec![2])), Got::Here(vec![2]));
    }

    /// Asked too fast, it is left alone for as long as it says; where it does not say, for longer each time until it answers (LATER 47).
    #[test]
    fn a_maker_that_is_asked_too_fast_says_when_or_is_left_alone_for_longer_each_time() {
        let long = Duration::from_secs(20);
        for status in [429, 408, 503] {
            let line = Turns::of(long, long);
            let says = |wait| move || Err(Missed { why: NetError::Status(status), wait: Some(wait) });
            assert_eq!(
                line.get(|| None, says(Duration::from_secs(41))),
                Got::Later(Duration::from_secs(41)),
                "{status}"
            );
            assert!(matches!(line.get(|| None, || Ok(vec![1])), Got::Later(left) if left > long), "{status}");
            assert_eq!(
                Turns::of(long, long).get(|| None, says(Duration::from_hours(3))),
                Got::Later(MOST),
                "no longer"
            );
            assert_eq!(Turns::of(long, long).get(|| None, says(Duration::ZERO)), Got::Later(long), "nor not at all");
        }
        let line = Turns::of(long, Duration::from_millis(5));
        let misses = || {
            let Got::Later(wait) = line.get(|| None, || fails(NetError::Status(429))) else { panic!("asked") };
            thread::sleep(wait + Duration::from_millis(2));
            wait.as_millis()
        };
        assert_eq!([misses(), misses(), misses(), misses()], [5, 10, 20, 40]);
        assert_eq!(line.get(|| None, || Ok(vec![1])), Got::Here(vec![1]));
        assert_eq!(misses(), 5, "an answer begins it anew");
        let line = Turns::of(long, long);
        line.rests.lock().expect("free").missed = 60;
        assert_eq!(line.get(|| None, nobody), Got::Later(MOST));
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
        assert_eq!(line.get(|| None, || Ok(vec![4])), Got::Later(Duration::from_millis(60)));
        assert!(since.elapsed() < Duration::from_secs(10));
        go.send(()).expect("let go");
        assert_eq!(hangs.join().expect("ended"), Got::Here(vec![3]));
    }
}
