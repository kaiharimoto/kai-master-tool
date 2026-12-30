//! The speaker over a made-up device that asks by its own clock, and a made-up voice that reads aloud: programs every Unix has.

#[cfg(unix)]
#[path = "common/quick.rs"]
mod quick;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use neue_sound::speaker::{Feed, NoSpeaker, Playing, Speaker, play, stream};

/// A device that asks when it is told to.
#[derive(Default)]
struct Device(Mutex<Option<Feed>>);

impl Speaker for Device {
    fn open(&self, feed: Feed) {
        *self.0.lock().expect("a feed") = Some(feed);
    }
}

impl Device {
    /// `frames` of `channels` at `rate`, in whole samples, and whether there is more.
    fn asks(&self, frames: usize, channels: usize, rate: u32, ahead: Duration) -> (Vec<i32>, bool) {
        let mut out = vec![9.0; frames * channels];
        let more = self.0.lock().expect("a feed").as_mut().expect("open").draw(&mut out, channels, rate, ahead);
        (out.iter().map(|s| (s * 32_768.0).round() as i32).collect(), more)
    }

    fn shuts(&self) {
        *self.0.lock().expect("a feed") = None;
    }
}

const NOW: Duration = Duration::ZERO;

fn counting(n: i16) -> Arc<[i16]> {
    (1..=n).collect()
}

#[test]
fn a_sound_is_played_from_where_it_is_asked_and_to_its_end() {
    let device = Device::default();
    let playing = play(&device, counting(600), 8_000, 100).expect("a sound");
    let (first, more) = device.asks(300, 1, 8_000, NOW);
    assert_eq!((first, more), ((101..=400).collect(), true));
    let (rest, more) = device.asks(300, 1, 8_000, NOW);
    let expected: Vec<i32> = (401..=600).chain(std::iter::repeat_n(0, 100)).collect();
    assert_eq!((rest, more), (expected, false));
    assert!(!playing.over(), "what the device holds is still to be heard");
    assert!(playing.heard() < Duration::from_millis(50), "{:?}", playing.heard());
    device.shuts();
    assert!(playing.over());
    assert_eq!(playing.heard(), Duration::from_micros(500 * 125), "to its end, once the device has played it");
    assert!(play(&device, counting(5), 8_000, 5).is_none() && play(&device, counting(5), 8_000, 99).is_none());
}

#[test]
fn it_is_brought_to_the_device_s_own_rate_and_channels() {
    let device = Device::default();
    let _two = play(&device, counting(4), 8_000, 0).expect("a sound");
    assert_eq!(device.asks(5, 2, 8_000, NOW), (vec![1, 1, 2, 2, 3, 3, 4, 4, 0, 0], false));
    let sound: Arc<[i16]> = [0, 100, 200, -100].into();
    let _twice = play(&device, Arc::clone(&sound), 8_000, 0).expect("a sound");
    assert_eq!(device.asks(9, 1, 16_000, NOW), (vec![0, 50, 100, 150, 200, 50, -100, -50, 0], false));
    let _half = play(&device, sound, 8_000, 0).expect("a sound");
    assert_eq!(device.asks(3, 1, 4_000, NOW), (vec![0, 200, 0], false));
    // Whatever pieces it is asked in.
    let whole = |pieces: &[usize]| -> Vec<i32> {
        let _playing = play(&device, counting(700), 22_050, 0).expect("a sound");
        pieces.iter().flat_map(|frames| device.asks(*frames, 1, 48_000, NOW).0).collect()
    };
    assert_eq!(whole(&[1000]), whole(&[1, 9, 290, 500, 200]));
}

#[test]
fn a_stream_is_asked_again_and_again_until_it_is_stopped() {
    let device = Device::default();
    let mut n = 0_i16;
    let playing = stream(&device, 44_100, move |chunk| {
        n += 1;
        chunk.fill(n);
    });
    let (some, more) = device.asks(600, 1, 44_100, NOW);
    assert_eq!((some[0], some[255], some[256], some[599], more), (1, 1, 2, 3, true));
    playing.stop();
    assert!(playing.over());
    assert_eq!(device.asks(4, 1, 44_100, NOW), (vec![0; 4], false), "not one sample more");
    let let_go = stream(&device, 44_100, |chunk| chunk.fill(5));
    drop(let_go);
    assert_eq!(device.asks(1, 1, 44_100, NOW), (vec![0], false));
}

#[test]
fn what_is_heard_follows_the_device_s_clock() {
    let device = Device::default();
    let playing = play(&device, counting(4_000), 1_000, 0).expect("a sound");
    let heard = |playing: &Playing| playing.heard().as_millis();
    assert_eq!(heard(&playing), 0);
    device.asks(500, 1, 1_000, Duration::from_millis(40));
    assert_eq!(heard(&playing), 0, "nothing was handed over before");
    device.asks(500, 1, 1_000, Duration::from_millis(40));
    // The first 500, less what the device still holds; the sample after them is looked at too.
    assert_eq!(heard(&playing), 461);
    device.asks(1, 1, 1_000, Duration::from_millis(900));
    assert_eq!(heard(&playing), 461, "never backwards");
}

#[test]
fn a_sound_that_fails_is_over_and_no_more() {
    let device = Device::default();
    let playing = stream(&device, 8_000, |_| panic!("a made-up fault"));
    assert_eq!(device.asks(3, 1, 8_000, NOW), (vec![0; 3], false));
    device.shuts();
    assert!(playing.over());
}

#[test]
fn where_there_is_no_speaker_nothing_plays_and_nothing_fails() {
    let playing = play(&NoSpeaker, counting(9), 8_000, 0).expect("asked");
    assert!(playing.over() && playing.heard().is_zero());
}

#[cfg(unix)]
mod aloud {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use neue_sound::aloud::{Aloud, Start};

    use super::quick::quick;

    const AT_ONCE: Duration = Duration::from_millis(250);

    /// `program` with its arguments, given the words.
    fn by(program: &'static str, arguments: &'static [&'static str]) -> Arc<Aloud> {
        Arc::new(Aloud::made_up(move |text, _| Start {
            program,
            arguments: arguments.iter().map(ToString::to_string).collect(),
            input: Some(text.to_string()),
            hush: None,
        }))
    }

    fn reading(aloud: &Arc<Aloud>) -> thread::JoinHandle<Duration> {
        let aloud = Arc::clone(aloud);
        thread::spawn(move || {
            let begun = Instant::now();
            aloud.speak("some words", 1.0, &|| true);
            begun.elapsed()
        })
    }

    #[test]
    fn it_returns_when_the_words_are_read() {
        // Far more than a pipe holds, to a program that reads it all and one that reads none of it.
        let long = "words ".repeat(100_000);
        for program in ["cat", "true"] {
            quick(Duration::from_secs(5), || {
                let begun = Instant::now();
                by(program, &[]).speak(&long, 1.0, &|| true);
                begun.elapsed()
            });
        }
        by("a-program-nobody-has", &[]).speak("x", 1.0, &|| true);
        Aloud::by(None).speak("x", 1.0, &|| true);
    }

    /// A voice whose words take half a minute, and how many readings it has begun.
    fn slow() -> (Arc<Aloud>, Arc<AtomicUsize>) {
        let begun = Arc::new(AtomicUsize::new(0));
        let counts = Arc::clone(&begun);
        let aloud = Aloud::made_up(move |_, _| {
            counts.fetch_add(1, Ordering::SeqCst);
            Start { program: "sleep", arguments: vec!["30".to_string()], input: None, hush: None }
        });
        (Arc::new(aloud), begun)
    }

    /// One more reading, once its thread has begun it.
    fn under_way((aloud, begun): &(Arc<Aloud>, Arc<AtomicUsize>)) -> thread::JoinHandle<Duration> {
        let before = begun.load(Ordering::SeqCst);
        let read = reading(aloud);
        let since = Instant::now();
        while begun.load(Ordering::SeqCst) == before {
            assert!(since.elapsed() < Duration::from_mins(1), "it never began");
            thread::sleep(Duration::from_millis(1));
        }
        read
    }

    /// How long after `ends` a reading that has gone on for a tenth of a second is over.
    fn ended(slow: &(Arc<Aloud>, Arc<AtomicUsize>), ends: impl FnOnce()) -> Duration {
        let read = under_way(slow);
        thread::sleep(Duration::from_millis(100));
        let begun = Instant::now();
        ends();
        read.join().expect("read");
        begun.elapsed()
    }

    #[test]
    fn a_stop_ends_it_at_once_and_so_does_whoever_reads_next() {
        quick(AT_ONCE, replaced);
        quick(AT_ONCE, || {
            let slow = slow();
            ended(&slow, || slow.0.stop())
        });
        quick(Duration::from_millis(60) + AT_ONCE, wanted_no_more);
    }

    /// How long one is read on whose place another has taken.
    fn replaced() -> Duration {
        let slow = slow();
        let first = under_way(&slow);
        thread::sleep(Duration::from_millis(100));
        let second = under_way(&slow);
        let begun = Instant::now();
        first.join().expect("read");
        let took = begun.elapsed();
        assert!(!second.is_finished(), "the second goes on");
        slow.0.stop();
        second.join().expect("read");
        took
    }

    /// Of one that was stopped before, which keeps nothing from being read.
    fn wanted_no_more() -> Duration {
        let aloud = by("sleep", &["30"]);
        aloud.stop();
        let begun = Instant::now();
        aloud.speak("x", 1.0, &|| begun.elapsed() < Duration::from_millis(60));
        begun.elapsed()
    }

    #[test]
    fn a_reading_that_comes_late_does_not_end_the_one_in_its_place() {
        let aloud = by("sleep", &["30"]);
        let now = reading(&aloud);
        thread::sleep(Duration::from_millis(100));
        aloud.speak("late", 1.0, &|| false);
        thread::sleep(Duration::from_millis(100));
        assert!(!now.is_finished(), "it was cut off");
        aloud.stop();
        now.join().expect("read");
    }

    /// A program that leaves `file` behind once it has run for `seconds`.
    fn leaves(file: &std::path::Path, seconds: &'static str) -> Arc<Aloud> {
        let script = format!("echo >> '{0}.begun'; sleep {seconds}; echo > '{0}'", file.display());
        Arc::new(Aloud::made_up(move |_, _| Start {
            program: "sh",
            arguments: vec!["-c".to_string(), script.clone()],
            input: None,
            hush: None,
        }))
    }

    #[test]
    fn what_is_replaced_or_stopped_is_ended_and_not_only_left() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("ran");
        let aloud = leaves(&file, "0.5");
        let begun = |n: usize| {
            let lines = || std::fs::read(folder.path().join("ran.begun")).unwrap_or_default().len();
            let since = Instant::now();
            while lines() < n {
                assert!(since.elapsed() < Duration::from_mins(1), "it never began");
                thread::sleep(Duration::from_millis(2));
            }
        };
        let first = reading(&aloud);
        begun(1);
        let second = reading(&aloud);
        begun(2);
        aloud.stop();
        assert!(first.join().is_ok() && second.join().is_ok());
        thread::sleep(Duration::from_millis(700));
        assert!(!file.exists(), "it went on");
    }

    #[test]
    fn nothing_is_read_that_nobody_wants_or_once_the_app_ends() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("ran");
        let aloud = leaves(&file, "0");
        aloud.speak("x", 1.0, &|| false);
        thread::sleep(Duration::from_millis(100));
        assert!(!file.exists());
        aloud.speak("x", 1.0, &|| true);
        assert!(std::fs::remove_file(&file).is_ok());
        aloud.close();
        aloud.speak("x", 1.0, &|| true);
        assert!(!file.exists());
        quick(AT_ONCE, || {
            let slow = slow();
            ended(&slow, || slow.0.close())
        });
    }

    #[test]
    fn a_voice_that_is_another_program_s_is_hushed_too() {
        let folder = tempfile::tempdir().expect("a folder");
        // A program that writes down what it was started with, and stays when it is given words.
        let program = folder.path().join("speaks");
        let said = folder.path().join("said");
        let script = format!("#!/bin/sh\necho \"$1\" >> {}\n[ \"$1\" = -S ] || exec sleep 30\n", said.display());
        std::fs::write(&program, script).expect("a script");
        let script: &'static str = Box::leak(program.to_str().expect("a path").to_string().into_boxed_str());
        let hush: &'static [&'static str] = Box::leak(Box::new([script, "-S"]));
        let aloud = Arc::new(Aloud::made_up(move |text, _| Start {
            program: "sh",
            arguments: vec![script.to_string(), text.to_string()],
            input: None,
            hush: Some(hush),
        }));
        let read = reading(&aloud);
        let since = Instant::now();
        while std::fs::read(&said).unwrap_or_default().is_empty() {
            assert!(since.elapsed() < Duration::from_mins(1), "it never spoke");
            thread::sleep(Duration::from_millis(2));
        }
        aloud.stop();
        read.join().expect("read");
        assert_eq!(std::fs::read_to_string(said).expect("a file"), "some words\n-S\n");
    }
}
