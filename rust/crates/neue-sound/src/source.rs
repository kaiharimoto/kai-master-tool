//! Where sound comes from: a microphone opened for one turn, whose sound comes down a channel from the device's own thread as
//! 16-bit samples at 16 kHz. A made-up one is a channel and nothing else.

use std::any::Any;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use crate::waits::Once;

/// What a microphone gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Sound {
    /// It is open.
    Open,
    /// Some samples, of any number.
    Samples(Vec<i16>),
    /// It could not be opened, or it is gone, and why.
    Gone(String),
}

/// A microphone being opened, or open. Dropped, it is shut.
pub struct Source {
    sound: Receiver<Sound>,
    holds: Option<Box<dyn Any + Send>>,
    shut: Once,
}

/// How long a device is given to shut.
const SHUTS: Duration = Duration::from_millis(100);

impl Source {
    /// A microphone whose sound comes by `sound`, open for as long as `holds` is kept. `shut` is done once it is shut.
    pub fn new(sound: Receiver<Sound>, holds: Box<dyn Any + Send>, shut: Once) -> Self {
        Source { sound, holds: Some(holds), shut }
    }

    /// A microphone that is only a channel: a made-up one.
    pub fn made_up(sound: Receiver<Sound>) -> Self {
        let shut = Once::default();
        shut.done();
        Source::new(sound, Box::new(()), shut)
    }

    /// The next of it, waited for `most` at the most.
    pub fn next(&self, most: Duration) -> Option<Sound> {
        match self.sound.recv_timeout(most) {
            Ok(sound) => Some(sound),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Sound::Gone("the microphone's thread ended".to_string())),
        }
    }

    /// Shut, and waited for a moment to be.
    pub fn shut(self) {
        self.shut_within(SHUTS);
    }

    /// Shut, and waited for `most` at the most to be.
    fn shut_within(mut self, most: Duration) {
        self.holds = None;
        self.shut.wait(most);
    }
}

/// The machine's microphones.
pub trait Microphones: Send + Sync {
    /// Whether there is one at all.
    fn any(&self) -> bool;

    /// The one in use, being opened. It is told by the [`Source`] when it is open, or why it is not: this returns at once.
    fn open(&self) -> Source;
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{TryRecvError, channel};
    use std::time::Instant;

    use super::*;

    #[test]
    fn a_microphone_is_let_go_of_and_waited_for_to_shut() {
        let (_sound, from) = channel();
        let (holds, held) = channel::<()>();
        let shut = Once::default();
        let done = shut.clone();
        let (runs, running) = channel();
        let device = std::thread::spawn(move || {
            let _ = runs.send(());
            let let_go = held.recv();
            std::thread::sleep(Duration::from_millis(40));
            done.done();
            let_go
        });
        let source = Source::new(from, Box::new(holds), shut.clone());
        assert_eq!(source.next(Duration::from_millis(1)), None);
        running.recv().expect("the device");
        // However long the machine takes over it: how long a device is given is asked below.
        source.shut_within(Duration::from_mins(1));
        assert!(shut.is_done());
        assert!(device.join().expect("the device").is_err(), "nothing is sent: it is only let go of");
        // One whose thread ended is said to be gone, and not listened to for ever.
        let (sound, from) = channel::<Sound>();
        drop(sound);
        let ended = Source::made_up(from).next(Duration::from_millis(1));
        assert_eq!(ended, Some(Sound::Gone("the microphone's thread ended".to_string())));
        // One that hangs is given a moment.
        let (_sound, from) = channel();
        let (holds, held) = channel::<()>();
        let begun = Instant::now();
        Source::new(from, Box::new(holds), Once::default()).shut();
        assert_eq!(SHUTS, Duration::from_millis(100), "how long a device is given");
        assert!(begun.elapsed() >= SHUTS, "{:?}", begun.elapsed());
        assert_eq!(held.try_recv(), Err(TryRecvError::Disconnected));
    }
}
