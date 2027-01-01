//! A phone's or a tablet's voice (`Voice.android.kt`): the system's own recogniser, the words live as they come, and its own
//! voice to read aloud. No model is downloaded, and the microphone is asked for the first time somebody speaks, never before.
//!
//! The system is asked by a number and answers by it ([`System`], [`SystemVoice::told`]), so what comes late, of a listening
//! already let go of, is nobody's.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::ai::voice::{command_clip, hints};

use crate::mic::Turn;
use crate::waits::LOOK_UP;
use crate::{Ask, Heard, NOTHING_SAID, Voice};

/// What the system tells of a listening, or of words read aloud.
#[derive(Debug, Clone, PartialEq)]
pub enum Told {
    /// A recogniser listens: the microphone was allowed. Told again where another takes over.
    Listens {
        /// It works on the device. The system's ordinary one may send what is said to its maker.
        own: bool,
    },
    /// The microphone was not allowed.
    Refused,
    /// How loud it is, in the system's decibels, about -2 to 10.
    Decibels(f32),
    /// The words so far.
    Partial(String),
    /// The person stopped speaking.
    EndOfSpeech,
    /// The words, or none.
    Words(String),
    /// It stopped, by one of `SpeechRecognizer`'s numbers.
    Error(i32),
    /// What was read aloud is read, or was not to be.
    Read,
}

/// What is asked of the system. Each returns at once.
pub trait System: Send + Sync {
    /// Whether it has a recogniser.
    fn recognises(&self) -> bool;
    /// Listen, as `number`: asking for the microphone first where it was not given. `hints` are the words likely to be said.
    fn listen(&self, number: u64, hints: &[&str], command: bool);
    /// Listening `number` is over, and what was said is still wanted.
    fn stop(&self, number: u64);
    /// Nothing of listening `number` is wanted: the microphone is let go of.
    fn let_go(&self, number: u64);
    /// Read `text` aloud at `rate`, as `number`, in place of whatever is being read.
    fn read(&self, number: u64, text: &str, rate: f32);
    /// Whatever is being read stops.
    fn hush(&self);
}

/// How many words the recogniser is handed.
const HINTS: usize = 100;
/// How long the recogniser is given for its words once it was stopped.
const ANSWERS: Duration = Duration::from_secs(10);

/// `Voice` on a phone.
pub struct SystemVoice<S> {
    system: S,
    numbers: AtomicU64,
    waiting: Mutex<Vec<(u64, Sender<Told>)>>,
    reading: Mutex<Reading>,
}

/// What is being read aloud.
#[derive(Default)]
struct Reading {
    /// The number of the last reading: one before it is over.
    last: u64,
    /// The app is ending.
    closed: bool,
}

/// Somebody waiting for what the system tells of one number; nobody once it is dropped.
struct Waits<'a> {
    number: u64,
    told: Receiver<Told>,
    of: &'a Mutex<Vec<(u64, Sender<Told>)>>,
}

impl Drop for Waits<'_> {
    fn drop(&mut self) {
        self.of.lock().unwrap_or_else(PoisonError::into_inner).retain(|(number, _)| *number != self.number);
    }
}

impl Waits<'_> {
    fn next(&self) -> Option<Told> {
        self.told.recv_timeout(LOOK_UP).ok()
    }
}

/// `onError`, in words.
fn error(number: i32) -> String {
    match number {
        // ERROR_NO_MATCH, ERROR_SPEECH_TIMEOUT
        7 | 6 => NOTHING_SAID.to_string(),
        // ERROR_INSUFFICIENT_PERMISSIONS
        9 => "The microphone was not allowed.".to_string(),
        // ERROR_NETWORK, ERROR_NETWORK_TIMEOUT
        2 | 1 => "Your phone's speech service needs the network, and could not reach it.".to_string(),
        // ERROR_LANGUAGE_NOT_SUPPORTED, ERROR_LANGUAGE_UNAVAILABLE
        12 | 13 => {
            "Your phone cannot hear your language yet. Add it in the phone's settings for voice typing.".to_string()
        }
        // ERROR_RECOGNIZER_BUSY
        8 => "Your phone's speech service is busy. Try again.".to_string(),
        // ERROR_AUDIO
        3 => "The microphone could not be used: a call or another app may have it. Try again once it is free."
            .to_string(),
        // ERROR_TOO_MANY_REQUESTS
        10 => "Your phone's speech service needs a moment. Wait a little, then try again.".to_string(),
        // Its number is in the log (`Hearing.java`).
        _ => "Your phone's speech service stopped. Try again.".to_string(),
    }
}

/// `onResults`: the words, or that there are none.
fn words(text: &str, command: bool) -> Heard {
    let nothing = if command { command_clip::is_nothing(text) } else { hints::is_nothing(text) };
    if nothing {
        Heard::Failed(NOTHING_SAID.to_string())
    } else {
        Heard::Final(if command { command_clip::unrepeat(text) } else { text.to_string() })
    }
}

impl<S: System> SystemVoice<S> {
    /// A voice that asks `system`.
    pub fn new(system: S) -> Self {
        SystemVoice { system, numbers: AtomicU64::new(0), waiting: Mutex::default(), reading: Mutex::default() }
    }

    /// The system tells something of `number`. From any thread; it never waits.
    pub fn told(&self, number: u64, told: Told) {
        let waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, to)) = waiting.iter().find(|(of, _)| *of == number) {
            let _ = to.send(told);
        }
    }

    fn waits(&self) -> Waits<'_> {
        let number = self.numbers.fetch_add(1, Ordering::SeqCst) + 1;
        let (to, told) = channel();
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner).push((number, to));
        Waits { number, told, of: &self.waiting }
    }

    fn reading(&self) -> std::sync::MutexGuard<'_, Reading> {
        self.reading.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The last thing heard; none when nobody wants it any more.
    fn heard(&self, ask: &Ask, turn: &Turn, waits: &Waits<'_>, hears: &mut dyn FnMut(Heard)) -> Option<Heard> {
        let failed = |why: &str| Some(Heard::Failed(why.to_string()));
        let mut listens = false;
        let mut transcribing = false;
        let mut stopped_at: Option<Instant> = None;
        loop {
            let asked = turn.asked();
            if asked.gone() {
                return None;
            }
            if asked.stopped() && stopped_at.is_none() {
                // Let go of while the microphone was asked for: nothing was said.
                if !listens {
                    return failed(NOTHING_SAID);
                }
                stopped_at = Some(Instant::now());
                self.system.stop(waits.number);
            }
            if stopped_at.is_some_and(|at| at.elapsed() >= ANSWERS) {
                return failed("Your phone's speech service did not answer. Try again.");
            }
            let Some(told) = waits.next() else { continue };
            match told {
                Told::Listens { own } => {
                    listens = true;
                    if !own {
                        hears(Heard::Ordinary);
                    }
                }
                Told::Refused => {
                    let to = if ask.command { "commands." } else { "to Ai." };
                    return Some(Heard::Failed(format!(
                        "The microphone was not allowed. Allow it in the app's settings to speak {to}"
                    )));
                }
                // Brought to the desk's 0 to 1.
                Told::Decibels(db) => hears(Heard::Level(((db + 2.0) / 12.0).clamp(0.0, 1.0) * 0.3)),
                Told::Partial(text) if neue_core::kotlin::is_blank(&text) => {}
                Told::Partial(text) => hears(Heard::Partial(text)),
                Told::EndOfSpeech => {
                    if !transcribing {
                        transcribing = true;
                        hears(Heard::Transcribing);
                    }
                }
                Told::Words(text) => return Some(words(&text, ask.command)),
                Told::Error(number) => return Some(Heard::Failed(error(number))),
                Told::Read => {}
            }
        }
    }
}

impl<S: System> Voice for SystemVoice<S> {
    fn can_listen(&self) -> bool {
        self.system.recognises()
    }

    fn uses_models(&self) -> bool {
        false
    }

    fn needs_model(&self, _: VoiceModel) -> bool {
        false
    }

    fn download(&self, _: VoiceModel, _: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        Ok(())
    }

    fn listen(&self, ask: &Ask, mut turn: Turn, hears: &mut dyn FnMut(Heard)) {
        turn.wait();
        if turn.asked().gone() {
            return;
        }
        let waits = self.waits();
        let likely: Vec<&str> =
            if neue_core::kotlin::is_blank(&ask.hints) { vec![] } else { ask.hints.split(", ").take(HINTS).collect() };
        self.system.listen(waits.number, &likely, ask.command);
        let last = self.heard(ask, &turn, &waits, hears);
        // However it ended: a recogniser that was not stopped listens on.
        self.system.let_go(waits.number);
        turn.shut();
        if let Some(last) = last
            && !turn.asked().gone()
        {
            hears(last);
        }
    }

    fn prewarm(&self, _: VoiceModel) {}

    fn can_speak(&self) -> bool {
        true
    }

    fn speak(&self, text: &str, rate: f32, wanted: &dyn Fn() -> bool) {
        let waits = self.waits();
        {
            let mut reading = self.reading();
            if reading.closed || !wanted() {
                return;
            }
            reading.last = waits.number;
            self.system.read(waits.number, text, rate);
        }
        while waits.next() != Some(Told::Read) {
            let reading = self.reading();
            if reading.last != waits.number {
                return;
            }
            if !wanted() {
                return self.system.hush();
            }
        }
    }

    fn stop_speaking(&self) {
        self.system.hush();
    }

    fn close(&self) {
        self.reading().closed = true;
        self.system.hush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mute;

    impl System for Mute {
        fn recognises(&self) -> bool {
            false
        }
        fn listen(&self, _: u64, _: &[&str], _: bool) {}
        fn stop(&self, _: u64) {}
        fn let_go(&self, _: u64) {}
        fn read(&self, _: u64, _: &str, _: f32) {}
        fn hush(&self) {}
    }

    #[test]
    fn nobody_is_kept_who_no_longer_waits() {
        let voice = SystemVoice::new(Mute);
        let waiting = || voice.waiting.lock().expect("a list").iter().map(|(number, _)| *number).collect::<Vec<_>>();
        let (first, second) = (voice.waits(), voice.waits());
        assert_eq!(waiting(), [1, 2]);
        drop(first);
        assert_eq!(waiting(), [2]);
        drop(second);
        voice.speak("x", 1.0, &|| false);
        assert!(waiting().is_empty());
    }
}
