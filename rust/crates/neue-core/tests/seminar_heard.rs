//! What of a seminar's sound is written out, and what is said of the rest, on sounds made here: nobody's voice
//! (`docs/improve/a-seminar-that-heard-nothing.md`).
#![allow(clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Sound made of numbers.

use std::f64::consts::TAU;

use neue_core::ai::seminar::seminar::{DONE, PARTIAL, Seminar, SpeechSegment, Stretch, Transcription};
use neue_core::ai::seminar::{seminar_codec, seminar_heard, seminar_listening, seminar_recovery};
use neue_core::kotlin::random::Random;

const RATE: f64 = 16_000.0;
/// A window of the sound, as Whisper is given one.
const SECONDS: f64 = 28.0;

struct Made(Random);

impl Made {
    fn new(seed: i64) -> Self {
        Self(Random::new(seed))
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.0.next_double()
    }

    fn noise(&mut self) -> f64 {
        (-2.0 * (1.0 - self.0.next_double()).ln()).sqrt() * (TAU * self.0.next_double()).sin()
    }

    fn hiss(&mut self, loud: f64) -> Vec<f64> {
        (0..(SECONDS * RATE) as usize).map(|_| self.noise() * loud).collect()
    }

    fn fan(&mut self, loud: f64) -> Vec<f64> {
        let mut low = 0.0;
        let x: Vec<f64> = (0..(SECONDS * RATE) as usize)
            .map(|i| {
                low = 0.97 * low + self.noise();
                let t = i as f64 / RATE;
                low / 4.1 * (1.0 + 0.12 * (TAU * 0.7 * t).sin()) + 0.5 * (TAU * 100.0 * t).sin()
            })
            .collect();
        scaled(x, loud)
    }

    /// Syllables of a pitch and its overtones for `seconds`, in phrases with `pause` between them.
    fn voice(&mut self, loud: f64, seconds: f64, pause: f64) -> Vec<f64> {
        let mut x = vec![0.0; (seconds * RATE) as usize];
        let mut at = 0;
        while at < x.len() {
            let end = x.len().min(at + (self.between(1.0, 3.5) * RATE) as usize);
            while at < end {
                let n = (end - at).min((self.between(0.13, 0.32) * RATE) as usize);
                let (pitch, strong) = (120.0 * self.between(0.85, 1.2), self.between(0.4, 1.2));
                for k in 0..n {
                    let t = k as f64 / RATE;
                    let sum: f64 = (1..=12)
                        .map(|h| (TAU * pitch * f64::from(h) * t + f64::from(h * h)).sin() / f64::from(h))
                        .sum();
                    x[at + k] = sum * strong * (TAU / 2.0 * k as f64 / n as f64).sin().powf(0.6);
                }
                at += n + (self.between(0.02, 0.09) * RATE) as usize;
            }
            at += (self.between(0.3, 1.7) * pause * RATE) as usize;
        }
        scaled(x, loud)
    }

    fn knock(&mut self) -> Vec<f64> {
        let peak = self.between(0.05, 0.5);
        (0..1_600).map(|i| self.noise() * peak * (-f64::from(i) / 400.0).exp()).collect()
    }
}

fn scaled(x: Vec<f64>, loud: f64) -> Vec<f64> {
    let on: Vec<f64> = x.iter().copied().filter(|v| v.abs() > 1e-3).collect();
    let by = loud / (on.iter().map(|v| v * v).sum::<f64>() / on.len() as f64).sqrt();
    x.into_iter().map(|v| v * by).collect()
}

fn with(mut x: Vec<f64>, at: f64, o: &[f64]) -> Vec<f64> {
    for (v, o) in x.iter_mut().skip((at * RATE) as usize).zip(o) {
        *v += o;
    }
    x
}

fn heard(x: &[f64]) -> Vec<Stretch> {
    seminar_heard::voices(&x.iter().map(|v| *v as f32).collect::<Vec<_>>())
}

#[test]
fn most_of_a_voice_that_hardly_pauses_is_found_and_not_a_syllable_here_and_there() {
    // Its own voice is more than a third of the levels: a hum looked for any higher than the lowest tenth would be the voice.
    for seed in 0..6 {
        let m = &mut Made::new(seed);
        let x = with(m.hiss(0.002), 0.0, &m.voice(0.006, SECONDS, 0.1));
        let found: i64 = heard(&x).iter().map(|v| v.to - v.from).sum();
        println!("found {found} ms of 28000, seed {seed}");
        assert!(found > 14_000, "{found} ms, seed {seed}");
    }
}

#[test]
fn a_last_window_too_short_to_tell_is_read_if_it_sounds_at_all() {
    for seed in 0..20 {
        let m = &mut Made::new(seed);
        for seconds in [0.1, 0.4, 0.7, 1.9, 2.1, 5.0] {
            // Still talking as the seminar is stopped.
            let hiss: Vec<f64> = (0..(seconds * RATE) as usize).map(|_| m.noise() * 0.002).collect();
            let end = with(hiss, 0.0, &m.voice(0.05, seconds, 0.1));
            assert!(!heard(&end).is_empty(), "{seconds} s, seed {seed}");
        }
    }
    let one = heard(&vec![0.05; 6_400]);
    assert_eq!(one, [stretch(0, 400)], "all of it");
    assert!(heard(&vec![0.0; 6_400]).is_empty(), "silence is silence, however short");
    assert!(heard(&[]).is_empty());
}

/// What Kotlin's rule makes of the same window.
fn heard_before(x: &[f64]) -> bool {
    seminar_listening::heard(&seminar_listening::levels(&x.iter().map(|v| *v as f32).collect::<Vec<_>>()))
}

#[test]
fn no_window_with_a_voice_is_ever_left_out() {
    for seed in 0..6 {
        let m = &mut Made::new(seed);
        let one_word = m.voice(0.02, 0.5, 1.0);
        let whisper = m.voice(0.004, 2.0, 1.0);
        let made: Vec<(&str, Vec<f64>)> = vec![
            ("a voice", with(m.hiss(0.002), 0.0, &m.voice(0.05, SECONDS, 1.0))),
            ("as quiet as its hiss", with(m.hiss(0.003), 0.0, &m.voice(0.003, SECONDS, 1.0))),
            ("over a fan", with(m.fan(0.01), 0.0, &m.voice(0.012, SECONDS, 1.0))),
            ("with hardly a pause", with(m.hiss(0.002), 0.0, &m.voice(0.05, SECONDS, 0.1))),
            ("one word in a long silence", with(m.hiss(0.003), 13.0, &one_word)),
            ("two quiet seconds", with(m.hiss(0.002), 20.0, &whisper)),
        ];
        for (what, x) in made {
            assert!(!heard(&x).is_empty(), "{what}, seed {seed}");
        }
    }
}

#[test]
fn a_window_with_no_voice_is_not_read_where_kotlin_s_rule_reads_it() {
    // Of six windows of each sound, how many are read: by the rule before, and now.
    let mut read = [[0; 2]; 6];
    for seed in 0..6 {
        let m = &mut Made::new(seed);
        let mut knocked = m.hiss(0.003);
        for _ in 0..4 {
            let (at, knock) = (m.between(1.0, 27.0), m.knock());
            knocked = with(knocked, at, &knock);
        }
        let made = [vec![0.0; 448_000], m.hiss(0.003), m.hiss(0.005), m.hiss(0.02), m.fan(0.02), knocked];
        for (count, x) in read.iter_mut().zip(&made) {
            count[0] += u32::from(heard_before(x));
            count[1] += u32::from(!heard(x).is_empty());
        }
    }
    println!("read before and now, of 6 each: {read:?}");
    assert_eq!(read.map(|c| c[0]), [0, 0, 6, 6, 6, 6]);
    // In doubt a window is read: a fan that swells, a knock whose end lasts as long as a syllable.
    assert_eq!(read.map(|c| c[1])[..4], [0; 4], "silence and three hisses");
    assert!(read[4][1] <= 1, "{read:?}");
    assert!(read[5][1] < 6, "{read:?}");
}

fn said(from: i64, to: i64, text: &str) -> SpeechSegment {
    SpeechSegment { from, to, text: text.into() }
}

fn stretch(from: i64, to: i64) -> Stretch {
    Stretch { from, to }
}

#[test]
fn what_whisper_writes_over_silence_goes_and_a_word_said_never_does() {
    let voices = [stretch(10_000, 11_000)];
    let placed = [
        said(0, 4_000, "Thanks for watching!"),
        said(4_000, 8_000, "a a a a a a"),
        // The same words where someone spoke, and just beside it.
        said(10_200, 10_900, "Thank you."),
        said(11_800, 12_500, "no, no, no, no"),
        // Words nobody lists are kept, voice or none: they may be a voice too quiet to find.
        said(20_000, 22_000, "I cut the second copy"),
        said(24_000, 25_000, "ha ha ha"),
    ];
    let (kept, gone) = seminar_heard::sift(&placed, &voices);
    assert_eq!(kept, placed[2..], "as they were written");
    assert_eq!(gone, [stretch(0, 4_000), stretch(4_000, 8_000)]);
}

#[test]
fn what_was_left_out_is_one_list_and_what_is_read_anyway_leaves_it() {
    let two =
        seminar_heard::left_out(&[stretch(0, 4_000)], &[stretch(4_500, 8_000), stretch(30_000, 58_000), stretch(9, 9)]);
    assert_eq!(two, [stretch(0, 8_000), stretch(30_000, 58_000)]);
    assert_eq!(seminar_heard::left_out(&two, &two), two, "said twice");
    assert_eq!(
        seminar_heard::left_out(&[stretch(0, 9_000)], &[stretch(1_000, 2_000)]),
        [stretch(0, 9_000)],
        "one inside another"
    );
    assert_eq!(seminar_heard::written_anyway(&two, &stretch(30_000, 58_000)), [stretch(0, 8_000)]);
    assert_eq!(
        seminar_heard::written_anyway(&two, &stretch(6_000, 40_000)),
        [stretch(0, 6_000), stretch(40_000, 58_000)]
    );
}

fn seminar(state: &str, unheard: &[Stretch]) -> Seminar {
    let read = |text: &str| seminar_codec::read(Some(text)).expect("a seminar");
    let transcription = Transcription { state: state.into(), ..Transcription::default() };
    Seminar { transcription, unheard: unheard.to_vec(), ..read(r#"{"id":"s1"}"#) }
}

#[test]
fn a_sound_with_anything_left_out_stays_whatever_the_setting() {
    let left = [stretch(0, 8_000)];
    assert!(!seminar_heard::sound_stays(&seminar(DONE, &[]), false));
    assert!(seminar_heard::sound_stays(&seminar(DONE, &[]), true));
    assert!(seminar_heard::sound_stays(&seminar(DONE, &left), false));
    assert!(seminar_heard::sound_stays(&seminar(PARTIAL, &[]), false), "not written out to its end");
}

#[test]
fn what_was_left_out_is_kept_with_the_seminar_and_a_file_without_any_is_as_it_was() {
    let none = seminar_codec::write(&seminar(DONE, &[])).expect("written");
    assert!(!none.contains("unheard"), "{none}");
    let some = seminar(DONE, &[stretch(0, 8_000)]);
    let text = seminar_codec::write(&some).expect("written");
    assert_eq!(seminar_codec::read(Some(&text)), Some(some.clone()));
    // A working copy left by a crash takes the synced file's words, and what goes with them.
    let working = seminar("none", &[]);
    let synced = Seminar { speech: vec![said(9_000, 9_500, "one")], ..some.clone() };
    assert_eq!(seminar_recovery::promote(&working, Some(&synced)).unheard, some.unheard);
}

#[test]
fn the_page_and_the_note_say_it_in_words() {
    let words = |ms: i64| seminar_heard::left_out_words(&seminar(DONE, &[stretch(1_000, 1_000 + ms)]));
    assert_eq!(words(45_000).as_deref(), Some("No voice heard in 45 s, not written out"));
    assert_eq!(words(125_000).as_deref(), Some("No voice heard in 2 min, not written out"));
    assert_eq!(words(120).as_deref(), Some("No voice heard in 1 s, not written out"));
    assert_eq!(seminar_heard::left_out_words(&seminar(DONE, &[])), None);
    let hour = 41 * 60_000 + 20_000;
    assert_eq!(seminar_heard::ended_words(hour, 65_000), "Seminar kept: 41:20, a voice heard in 1:05 of it");
    assert_eq!(seminar_heard::ended_words(hour, 0), "Seminar kept: 41:20, no voice heard in it");
    assert_eq!(seminar_heard::ended_words(hour, 300_000), "Seminar kept: 41:20");
    assert_eq!(seminar_heard::ended_words(0, 0), "Seminar kept: 0:00");
}

#[test]
fn someone_talks_between_their_words_too() {
    assert_eq!(seminar_heard::talking(&[]), 0);
    // Two syllables a second apart are one stretch, from the start of the sound at the soonest.
    assert_eq!(seminar_heard::talking(&[stretch(400, 600), stretch(1_600, 1_800)]), 2_800);
    assert_eq!(seminar_heard::talking(&[stretch(10_000, 10_200), stretch(60_000, 60_200)]), 4_400);
}
