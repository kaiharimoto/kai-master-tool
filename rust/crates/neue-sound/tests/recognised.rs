//! A phone's voice over a made-up system: one that asks for the microphone, answers late, answers for a listening already let go
//! of, or never answers.

#[path = "common/quick.rs"]
mod quick;

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_sound::mic::{Hold, Mic, Owner};
use neue_sound::recognised::{System, SystemVoice, Told};
use neue_sound::{Ask, Heard, NOTHING_SAID, Voice};
use quick::quick;

const AT_ONCE: Duration = Duration::from_millis(250);

/// What was asked of the system, in words.
#[derive(Clone, Default)]
struct Asked(Arc<Mutex<Vec<String>>>);

impl Asked {
    fn note(&self, what: String) {
        self.0.lock().expect("a list").push(what);
    }

    fn all(&self) -> Vec<String> {
        self.0.lock().expect("a list").clone()
    }
}

impl System for Asked {
    fn recognises(&self) -> bool {
        true
    }

    fn listen(&self, number: u64, hints: &[&str], command: bool) {
        self.note(format!("listen {number} for {hints:?}{}", if command { ", a command" } else { "" }));
    }

    fn stop(&self, number: u64) {
        self.note(format!("stop {number}"));
    }

    fn let_go(&self, number: u64) {
        self.note(format!("let go {number}"));
    }

    fn read(&self, number: u64, text: &str, rate: f32) {
        self.note(format!("read {number}: {text} at {rate}"));
    }

    fn hush(&self) {
        self.note("hush".to_string());
    }
}

struct Phone {
    voice: Arc<SystemVoice<Asked>>,
    asked: Asked,
    mic: Mic,
}

struct Listener {
    hold: Hold,
    heard: Arc<Mutex<Vec<Heard>>>,
    done: thread::JoinHandle<()>,
}

fn phone() -> Phone {
    let asked = Asked::default();
    Phone { voice: Arc::new(SystemVoice::new(asked.clone())), asked, mic: Mic::default() }
}

fn until(done: impl Fn() -> bool) {
    let begun = Instant::now();
    while !done() {
        assert!(begun.elapsed() < Duration::from_mins(1), "it never came");
        thread::sleep(Duration::from_millis(1));
    }
}

impl Phone {
    /// Somebody listening, and the system asked to.
    fn listen(&self, owner: Owner, hints: &str, command: bool) -> Listener {
        let before = self.asked.all().iter().filter(|what| what.starts_with("listen")).count();
        let (hold, turn) = self.mic.take(owner).expect("the microphone");
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (voice, to) = (Arc::clone(&self.voice), Arc::clone(&heard));
        let ask = Ask { model: VoiceModel::BaseEn, hints: hints.to_string(), command };
        let done = thread::spawn(move || voice.listen(&ask, turn, &mut |some| to.lock().expect("a list").push(some)));
        until(|| self.asked.all().iter().filter(|what| what.starts_with("listen")).count() > before);
        Listener { hold, heard, done }
    }

    /// What is heard of the first listening when the system tells `told`.
    fn hears(command: bool, told: &[Told]) -> Vec<Heard> {
        let phone = phone();
        let listener = phone.listen(Owner::Ai, "", command);
        for told in told {
            phone.voice.told(1, told.clone());
        }
        let heard = listener.end();
        assert_eq!(phone.asked.all(), [listening("", command), "let go 1".to_string()]);
        assert_eq!(phone.mic.owner(), None);
        heard
    }
}

fn listening(hints: &str, command: bool) -> String {
    let command = if command { ", a command" } else { "" };
    format!("listen 1 for [{hints}]{command}")
}

impl Listener {
    fn end(self) -> Vec<Heard> {
        self.done.join().expect("it ends");
        self.heard.lock().expect("a list").clone()
    }
}

fn failed(why: &str) -> Heard {
    Heard::Failed(why.to_string())
}

#[test]
fn the_words_come_live_and_then_whole() {
    let told = [
        Told::Listens { own: true },
        Told::Decibels(-2.0),
        Told::Decibels(4.0),
        Told::Decibels(99.0),
        Told::Partial(" ".into()),
        Told::Partial("side".into()),
        Told::EndOfSpeech,
        Told::EndOfSpeech,
        Told::Words("side in two, side in two".into()),
    ];
    let live =
        [Heard::Level(0.0), Heard::Level(0.15), Heard::Level(0.3), Heard::Partial("side".into()), Heard::Transcribing];
    for (command, words) in [(false, "side in two, side in two"), (true, "side in two")] {
        let heard = Phone::hears(command, &told);
        assert_eq!(heard[..5], live);
        assert_eq!(heard[5..], [Heard::Final(words.into())]);
    }
}

/// The system's ordinary recogniser may send what is said to its maker: that it listens is told as it begins, and as it takes over from
/// the device's own.
#[test]
fn that_the_ordinary_recogniser_listens_is_told() {
    let (own, ordinary) = (Told::Listens { own: true }, Told::Listens { own: false });
    let (words, last) = (Told::Words("draw".into()), Heard::Final("draw".into()));
    for (told, of_it) in [(vec![own.clone()], 0), (vec![ordinary.clone()], 1), (vec![own, ordinary], 1)] {
        let heard = Phone::hears(true, &[told, vec![words.clone()]].concat());
        assert_eq!(heard, [vec![Heard::Ordinary; of_it], vec![last.clone()]].concat());
    }
}

#[test]
fn why_there_are_no_words_is_said() {
    for (number, why) in [
        (7, NOTHING_SAID),
        (6, NOTHING_SAID),
        (9, "The microphone was not allowed."),
        (1, "Your phone's speech service needs the network, and could not reach it."),
        (2, "Your phone's speech service needs the network, and could not reach it."),
        (8, "Your phone's speech service is busy. Try again."),
        (3, "The microphone could not be used: a call or another app may have it. Try again once it is free."),
        (10, "Your phone's speech service needs a moment. Wait a little, then try again."),
        (4, "Your phone's speech service stopped. Try again."),
        (5, "Your phone's speech service stopped. Try again."),
        (11, "Your phone's speech service stopped. Try again."),
        (12, "Your phone cannot hear your language yet. Add it in the phone's settings for voice typing."),
        (13, "Your phone cannot hear your language yet. Add it in the phone's settings for voice typing."),
    ] {
        assert_eq!(Phone::hears(false, &[Told::Listens { own: true }, Told::Error(number)]), [failed(why)]);
    }
    let refused = "The microphone was not allowed. Allow it in the app's settings to speak ";
    assert_eq!(Phone::hears(false, &[Told::Refused]), [failed(&format!("{refused}to Ai."))]);
    assert_eq!(Phone::hears(true, &[Told::Refused]), [failed(&format!("{refused}commands."))]);
    for (command, words) in [(false, ""), (false, "(music)"), (true, "Bye."), (true, "...")] {
        assert_eq!(
            Phone::hears(command, &[Told::Listens { own: true }, Told::Words(words.into())]),
            [failed(NOTHING_SAID)]
        );
    }
    assert_eq!(
        Phone::hears(false, &[Told::Listens { own: true }, Told::Words("Bye.".into())]),
        [Heard::Final("Bye.".into())]
    );
}

#[test]
fn a_stop_is_told_to_the_recogniser_and_its_words_still_come() {
    let phone = phone();
    let many: Vec<String> = (0..120).map(|n| format!("Card {n}")).collect();
    let listener = phone.listen(Owner::Duel, &many.join(", "), true);
    phone.voice.told(1, Told::Listens { own: true });
    phone.voice.told(1, Told::Partial("draw".into()));
    until(|| !listener.heard.lock().expect("a list").is_empty());
    listener.hold.stop();
    until(|| phone.asked.all().len() == 2);
    phone.voice.told(1, Told::Words("draw".into()));
    assert_eq!(listener.end(), [Heard::Partial("draw".into()), Heard::Final("draw".into())]);
    let asked = phone.asked.all();
    assert!(asked[0].ends_with("\"Card 99\"], a command"), "a hundred names and no more: {}", asked[0]);
    assert_eq!(asked[1..], ["stop 1", "let go 1"]);
}

#[test]
fn a_key_let_go_before_the_microphone_was_allowed_says_nothing() {
    quick(AT_ONCE, let_go_before_it_was_allowed);
}

fn let_go_before_it_was_allowed() -> Duration {
    let phone = phone();
    let listener = phone.listen(Owner::Duel, "", true);
    let stopped = Instant::now();
    listener.hold.stop();
    assert_eq!(listener.end(), [failed(NOTHING_SAID)]);
    let took = stopped.elapsed();
    assert_eq!(phone.asked.all()[1..], ["let go 1"]);
    took
}

#[test]
fn what_is_let_go_of_hears_nothing_and_what_comes_late_is_nobody_s() {
    let phone = phone();
    let ai = phone.listen(Owner::Ai, "", false);
    phone.voice.told(1, Told::Listens { own: true });
    let duel = phone.listen(Owner::Duel, "", true);
    assert_eq!(ai.hold.taken_by(), Some(Owner::Duel));
    // The first one's words come after all, and the second's.
    phone.voice.told(1, Told::Words("the first".into()));
    phone.voice.told(2, Told::Listens { own: true });
    phone.voice.told(2, Told::Words("the second".into()));
    assert_eq!((ai.end(), duel.end()), (vec![], vec![Heard::Final("the second".into())]));
    // Shut before it was opened again: two never listen at once.
    let asked = phone.asked.all();
    assert_eq!(asked[1..], ["let go 1", "listen 2 for [], a command", "let go 2"]);
}

#[test]
fn a_recogniser_that_never_answers_is_given_up_on() {
    let phone = phone();
    let listener = phone.listen(Owner::Ai, "", false);
    phone.voice.told(1, Told::Listens { own: true });
    let begun = Instant::now();
    until(|| listener.hold.active());
    thread::sleep(Duration::from_millis(50));
    listener.hold.stop();
    assert_eq!(listener.end(), [failed("Your phone's speech service did not answer. Try again.")]);
    assert!((10..14).contains(&begun.elapsed().as_secs()));
}

#[test]
fn words_are_read_until_the_system_says_so_or_nobody_wants_them() {
    let phone = phone();
    let read = |text: &'static str, wanted: Arc<Mutex<bool>>| {
        let voice = Arc::clone(&phone.voice);
        thread::spawn(move || {
            voice.speak(text, 1.25, &|| *wanted.lock().expect("a flag"));
        })
    };
    let yes = || Arc::new(Mutex::new(true));
    let first = read("one", yes());
    until(|| phone.asked.all().len() == 1);
    let wanted = yes();
    let second = read("two", Arc::clone(&wanted));
    first.join().expect("another took its place");
    until(|| phone.asked.all().len() == 2);
    *wanted.lock().expect("a flag") = false;
    second.join().expect("nobody wants it");
    let third = read("three", yes());
    until(|| phone.asked.all().len() == 4);
    phone.voice.told(3, Told::Read);
    third.join().expect("read");
    phone.voice.close();
    phone.voice.speak("four", 1.0, &|| true);
    let expected = ["read 1: one at 1.25", "read 2: two at 1.25", "hush", "read 3: three at 1.25", "hush"];
    assert_eq!(phone.asked.all(), expected);
    assert!(!phone.voice.uses_models() && !phone.voice.needs_model(VoiceModel::Base) && phone.voice.can_speak());
}

/// Let go of while it waited for the one before: the microphone is not opened, nor the person asked for it.
#[test]
fn one_let_go_of_as_it_waits_asks_the_system_nothing() {
    let phone = phone();
    let (before, held) = phone.mic.take(Owner::Ai).expect("free");
    let (wants, turn) = phone.mic.take(Owner::Duel).expect("taken");
    let voice = Arc::clone(&phone.voice);
    let ask = Ask { model: VoiceModel::BaseEn, hints: String::new(), command: true };
    let heard = Arc::new(Mutex::new(Vec::new()));
    let to = Arc::clone(&heard);
    let listens = thread::spawn(move || voice.listen(&ask, turn, &mut |some| to.lock().expect("a list").push(some)));
    drop(wants);
    listens.join().expect("over");
    assert!(phone.asked.all().is_empty() && heard.lock().expect("a list").is_empty());
    drop((before, held));
}

#[test]
fn what_nobody_wants_is_not_read_and_a_stop_is_told_to_the_system() {
    let phone = phone();
    phone.voice.speak("one", 1.0, &|| false);
    assert!(phone.asked.all().is_empty());
    phone.voice.stop_speaking();
    assert_eq!(phone.asked.all(), ["hush"]);
}
