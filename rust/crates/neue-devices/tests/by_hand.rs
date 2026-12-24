//! What a machine with ears and a model tries, run by hand (`VoiceProbeTest`, `VoiceCommandProbeTest`): neither a recording of
//! anybody nor a speech model is in the repository, and CI has no microphone.
//!
//! ```bash
//! NEUE_WHISPER_MODEL=ggml-base.en.bin NEUE_WHISPER_WAV=<a 16 kHz mono recording, or a folder of them> \
//!   cargo test --release -p neue-devices --test by_hand -- --ignored --nocapture whisper
//! ```
//!
//! ```bash
//! cargo test -p neue-devices --test by_hand -- --ignored --nocapture this_machine
//! ```
#![cfg(not(target_os = "android"))]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::sleep;
use std::time::{Duration, Instant};

use neue_core::ai::voice::{command_clip, pcm};
use neue_devices::sound::{SystemMicrophones, SystemSpeaker};
use neue_devices::whisper::Whisper;
use neue_sound::aloud::Aloud;
use neue_sound::desk::{Clip, Transcriber};
use neue_sound::mic::{Asked, Mic, Owner};
use neue_sound::source::{Microphones, Sound};
use neue_sound::speaker::play;

const HINTS: &str =
    "Paper Lantern & Moth, summon, set, activate, attack, monster zone, spell zone, battle phase, end turn";

fn given(name: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(|| panic!("{name} says where"), PathBuf::from)
}

/// The samples of a WAV file: what follows its `data` mark.
fn samples(file: &Path) -> Vec<f32> {
    let bytes = std::fs::read(file).expect("a recording");
    let at = bytes.windows(4).position(|mark| mark == b"data").expect("a WAV file") + 8;
    pcm::samples(&bytes[at..], bytes.len() - at)
}

fn recordings() -> Vec<PathBuf> {
    let given = given("NEUE_WHISPER_WAV");
    if given.is_file() {
        return vec![given];
    }
    let mut all: Vec<PathBuf> =
        std::fs::read_dir(given).expect("a folder").map(|file| file.expect("a file").path()).collect();
    all.retain(|file| file.extension().is_some_and(|end| end == "wav"));
    all.sort();
    all
}

#[test]
#[ignore = "needs a speech model and a recording"]
fn whisper_writes_out_a_recording_both_ways_and_gives_up_when_told() {
    let (whisper, model) = (Whisper::default(), given("NEUE_WHISPER_MODEL"));
    let write = |samples: &[f32], hints: &str, command: bool, asked: &Asked| {
        let begun = Instant::now();
        let said = whisper.write_out(&model, false, Clip { samples, hints, command }, asked);
        (said, begun.elapsed())
    };
    let wanted = Asked::default();
    println!("made ready: {:?}", write(&vec![0.0; pcm::RATE / 2], "", true, &wanted));
    for file in recordings() {
        let whole = samples(&file);
        println!("{}: {:.1} s", file.display(), whole.len() as f64 / pcm::RATE as f64);
        println!("  the whole window: {:?}", write(&whole, HINTS, false, &wanted));
        let (said, took) = write(command_clip::trim(&whole), HINTS, true, &wanted);
        let said = command_clip::unrepeat(&said.expect("words"));
        println!("  as a command: {said:?} in {took:?}");
        assert!(!said.is_empty());
        let clip = Clip { samples: &whole, hints: HINTS, command: false };
        println!("  with its times: {:?}", whisper.segments(&model, false, clip, "en", &wanted));

        let (hold, turn) = Mic::default().take(Owner::Ai).expect("free");
        let gone = turn.asked().clone();
        let letting_go = std::thread::spawn(move || {
            sleep(Duration::from_millis(100));
            drop(hold);
            Instant::now()
        });
        let (said, _) = write(&whole, HINTS, false, &gone);
        println!("  let go of: {said:?} {:?} after", letting_go.join().expect("a moment").elapsed());
    }
    assert!(
        whisper
            .write_out(Path::new("no-such-model.bin"), false, Clip { samples: &[], hints: "", command: false }, &wanted)
            .is_err()
    );
}

/// B195: `NEUE_WHISPER_MANY` is a model of many languages (`ggml-base.bin`, or the smaller `ggml-tiny.bin`).
#[test]
#[ignore = "needs a speech model of many languages and a recording"]
fn many_languages_are_written_out_and_not_only_named() {
    let (whisper, model, wanted) = (Whisper::default(), given("NEUE_WHISPER_MANY"), Asked::default());
    for file in recordings() {
        let samples = samples(&file);
        for command in [false, true] {
            let said = whisper.write_out(&model, true, Clip { samples: &samples, hints: "", command }, &wanted);
            println!("{}: {said:?}", file.display());
            assert!(said.is_ok_and(|said| !said.is_empty()));
        }
        let clip = Clip { samples: &samples, hints: "", command: false };
        let window = whisper.segments(&model, true, clip, "", &wanted);
        println!("  {window:?}");
        assert!(window.is_ok_and(|window| !window.is_empty()));
    }
}

#[test]
#[ignore = "needs a microphone"]
fn this_machine_hears() {
    println!("a microphone: {}", SystemMicrophones.any());
    let source = SystemMicrophones.open();
    let begun = Instant::now();
    let mut heard = Vec::new();
    while begun.elapsed() < Duration::from_secs(3) {
        match source.next(Duration::from_millis(10)) {
            Some(Sound::Samples(some)) => heard.extend(some),
            Some(Sound::Open) => println!("open after {:?}", begun.elapsed()),
            Some(Sound::Gone(why)) => return println!("gone after {:?}: {why}", begun.elapsed()),
            None => {}
        }
    }
    let shut = Instant::now();
    source.shut();
    let loud = pcm::rms(&heard.iter().map(|s| f32::from(*s) / 32_768.0).collect::<Vec<_>>());
    println!("{} samples in three seconds, {loud} loud; shut in {:?}", heard.len(), shut.elapsed());
}

#[test]
#[ignore = "needs a speaker"]
fn this_machine_sounds_and_speaks() {
    let tone = |i: u32| ((f64::from(i) * 440.0 * std::f64::consts::TAU / 44_100.0).sin() * 6_000.0) as i16;
    let playing = play(&SystemSpeaker, (0..44_100).map(tone).collect::<Arc<[i16]>>(), 44_100, 0).expect("a sound");
    let begun = Instant::now();
    while !playing.over() && begun.elapsed() < Duration::from_secs(5) {
        sleep(Duration::from_millis(200));
        println!("{:?}: {:?} heard", begun.elapsed(), playing.heard());
    }
    println!("over after {:?}", begun.elapsed());
    let aloud = Aloud::here();
    println!("a voice: {}", aloud.can_speak());
    aloud.speak("These words are read aloud.", 1.0, &|| true);
}
