//! What a phone's recogniser and voice are asked, and what they tell (`Voice.android.kt`): the words `Hearing.java` reads and
//! the numbers it answers by. The listening itself is decided in [`neue_sound::recognised`].
//!
//! A listening runs on a thread of its own, and only the app's thread may ask Java: what is asked waits here for it, and it is
//! woken.

use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use neue_sound::recognised::{System, SystemVoice, Told};

/// `NeueActivity.ask`'s numbers for it, after [`crate::asks`]' own.
pub mod what {
    /// Listen: a number and `command` or `words`; then the words likely to be said, a line each.
    pub const LISTEN: i32 = 20;
    /// The listening of a number is over, and what was said is still wanted.
    pub const STOP: i32 = 21;
    /// Nothing of the listening of a number is wanted.
    pub const LET_GO: i32 = 22;
    /// Read aloud: a number and a pace; then the words.
    pub const READ: i32 = 23;
    /// Whatever is being read stops.
    pub const HUSH: i32 = 24;
}

/// Something asked of Java.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// Its number.
    pub what: i32,
    /// Its first words.
    pub first: String,
    /// Its second.
    pub second: String,
}

/// `Rust.heard(number, kind, value, words)`, read; none for a kind there is not.
pub fn told(kind: i32, value: f32, words: String) -> Option<Told> {
    Some(match kind {
        // Anything but a plain yes is the ordinary one, of which the page says more.
        0 => Told::Listens { own: value > 0.5 },
        1 => Told::Refused,
        2 => Told::Decibels(value),
        3 => Told::Partial(words),
        4 => Told::EndOfSpeech,
        5 => Told::Words(words),
        6 => Told::Error(value as i32),
        7 => Told::Read,
        _ => return None,
    })
}

/// The phone's system, as it is asked: what waits for the app's thread, and what wakes it.
#[derive(Default)]
pub struct Phone {
    recognises: OnceLock<bool>,
    asked: Mutex<Vec<Asked>>,
    wake: OnceLock<fn()>,
}

impl Phone {
    fn ask(&self, what: i32, first: String, second: String) {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner).push(Asked { what, first, second });
        if let Some(wake) = self.wake.get() {
            wake();
        }
    }

    /// The app's thread is woken by `wake` from now on. The first stays.
    pub fn woken_by(&self, wake: fn()) {
        let _ = self.wake.set(wake);
    }

    /// `Rust.recognises(there)`: whether the phone has a recogniser. The first word stays.
    pub fn has(&self, recogniser: bool) {
        let _ = self.recognises.set(recogniser);
    }

    /// What waits to be asked, taken by the app's thread in the order it was asked.
    pub fn take(&self) -> Vec<Asked> {
        std::mem::take(&mut *self.asked.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The phone, shared by the voice that asks and the thread that hands it on.
#[derive(Clone, Default)]
pub struct Shared(pub Arc<Phone>);

impl System for Shared {
    fn recognises(&self) -> bool {
        self.0.recognises.get().copied().unwrap_or(false)
    }

    fn listen(&self, number: u64, hints: &[&str], command: bool) {
        let how = if command { "command" } else { "words" };
        self.0.ask(what::LISTEN, format!("{number} {how}"), hints.join("\n"));
    }

    fn stop(&self, number: u64) {
        self.0.ask(what::STOP, number.to_string(), String::new());
    }

    fn let_go(&self, number: u64) {
        self.0.ask(what::LET_GO, number.to_string(), String::new());
    }

    fn read(&self, number: u64, text: &str, rate: f32) {
        self.0.ask(what::READ, format!("{number} {rate}"), text.to_string());
    }

    fn hush(&self) {
        self.0.ask(what::HUSH, String::new(), String::new());
    }
}

/// The phone and its voice, once a process: Java answers them whichever activity is on show.
pub fn phone() -> &'static (Shared, Arc<SystemVoice<Shared>>) {
    static PHONE: OnceLock<(Shared, Arc<SystemVoice<Shared>>)> = OnceLock::new();
    PHONE.get_or_init(|| {
        let shared = Shared::default();
        (shared.clone(), Arc::new(SystemVoice::new(shared)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_waits_for_the_app_s_thread_in_its_order() {
        let phone = Shared::default();
        assert!(!phone.recognises());
        phone.0.has(true);
        phone.0.has(false);
        assert!(phone.recognises());
        phone.listen(7, &["Paper Lantern & Moth", "end turn"], true);
        phone.listen(8, &[], false);
        phone.stop(7);
        phone.let_go(7);
        phone.read(9, "two\nlines", 1.25);
        phone.hush();
        let asked: Vec<_> = phone.0.take().into_iter().map(|a| (a.what, a.first, a.second)).collect();
        let expected = [
            (20, "7 command", "Paper Lantern & Moth\nend turn"),
            (20, "8 words", ""),
            (21, "7", ""),
            (22, "7", ""),
            (23, "9 1.25", "two\nlines"),
            (24, "", ""),
        ];
        assert_eq!(asked, expected.map(|(what, first, second)| (what, first.to_string(), second.to_string())));
        assert!(phone.0.take().is_empty());
    }

    #[test]
    fn what_java_tells_is_read_by_its_number() {
        let words = || "some".to_string();
        let all: Vec<_> = (0..8).map(|kind| told(kind, 7.0, words())).collect();
        let expected = [
            Told::Listens { own: true },
            Told::Refused,
            Told::Decibels(7.0),
            Told::Partial(words()),
            Told::EndOfSpeech,
            Told::Words(words()),
            Told::Error(7),
            Told::Read,
        ];
        assert_eq!(all, expected.map(Some));
        // Where Java does not say that it is the device's own, it is not.
        assert_eq!(told(0, 0.0, String::new()), Some(Told::Listens { own: false }));
        assert_eq!((told(8, 0.0, words()), told(-1, 0.0, words())), (None, None));
    }

    /// The numbers and names Java has are these ones: nothing else would say when one of them moved.
    #[test]
    fn java_has_the_same_numbers() {
        let read = |name: &str| {
            let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/apk/src/main/java/rs/neue/preview/");
            std::fs::read_to_string(format!("{folder}{name}")).expect("the Java layer")
        };
        let (activity, hearing) = (read("NeueActivity.java"), read("Hearing.java"));
        for (name, number) in [
            ("LISTEN", what::LISTEN),
            ("STOP_LISTENING", what::STOP),
            ("LET_GO", what::LET_GO),
            ("READ", what::READ),
            ("HUSH", what::HUSH),
        ] {
            assert!(activity.contains(&format!("static final int {name} = {number};")), "{name}");
        }
        let kinds = ["LISTENS", "REFUSED", "DECIBELS", "PARTIAL", "END_OF_SPEECH", "WORDS", "ERROR", "DONE_READING"];
        for (number, name) in kinds.iter().enumerate() {
            assert!(hearing.contains(&format!("private static final int {name} = {number};")), "{name}");
        }
    }
}
