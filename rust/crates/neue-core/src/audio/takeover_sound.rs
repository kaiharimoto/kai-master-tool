//! `core/audio/TakeoverSound.kt`: the takeover's whole soundtrack, rendered once before it plays: every cue made and laid at
//! its time, the horn's echo run through the room over the whole alarm, and the mix at the storyboard's master level.
//!
//! Parity lane: `soundtrack`.

use super::pet_sounds::{PetSounds, VARIANTS};
use super::synth::{Synth, pcm16};
use crate::ai::chessy::takeover::{CUES, END, Sound};
use crate::kotlin::floats::{float, round_to_int};

/// The storyboard's master gain.
pub const MASTER: f64 = 0.32;
/// The samples a second it is made at.
pub const RATE: i32 = 32_000;
/// Her voice in the mix, against its ceiling: over the alarm, as she is the one talking.
pub const VOICE: f64 = 1.1;

/// `render`: the soundtrack; `mute` leaves those sounds out, to hear what is left.
#[must_use]
pub fn render(rate: i32, seed: i32, mute: &[Sound]) -> Vec<i16> {
    let mut s = Synth::new(rate, seed);
    let mut pets = PetSounds::new(rate, seed);
    let mut take = 0;
    let total = s.samples(f64::from(END) + 2.0);
    let mut mix = vec![0.0; total];
    let mut echo = vec![0.0; total];
    let lay = |into: &mut [f64], at: f32, x: &[f64]| {
        for (into, x) in into.iter_mut().skip(sample_at(at, rate)).zip(x) {
            *into += x;
        }
    };
    for cue in CUES.iter().filter(|c| !mute.contains(&c.sound)) {
        let sound = match cue.sound {
            Sound::Horn => {
                let len = f64::from(cue.len);
                let mut send = vec![0.0; s.samples(len + 1.0)];
                let blast = s.horn(len, Some(&mut send));
                lay(&mut echo, cue.at, &send);
                blast
            }
            Sound::Tick => s.tick(),
            Sound::Static => s.hiss(0.25),
            Sound::Chirp => s.chirp(),
            Sound::Buzz => s.buzz(0.26, 0.0, 0.3),
            Sound::Crush => s.crush(),
            Sound::Powerdown => s.powerdown(),
            Sound::Nya => s.nya(),
            Sound::Popup => s.popup(),
            Sound::Voice => {
                let Some(voice) = cue.voice else { continue };
                let said = pets.loud(voice, take % VARIANTS);
                take += 1;
                said.into_iter().map(|x| x * VOICE).collect()
            }
            Sound::Key => s.key(),
            Sound::Restore => s.restore(),
            Sound::Powerup => s.powerup(),
        };
        lay(&mut mix, cue.at, &sound);
    }
    for (x, room) in mix.iter_mut().zip(s.room(&echo)) {
        *x += room;
    }
    pcm16(&mix, MASTER)
}

/// `sampleAt`: the sample to start from for a moment of the cinematic.
#[must_use]
pub fn sample_at(t: f32, rate: i32) -> usize {
    usize::try_from(round_to_int(t * float(rate))).unwrap_or_default()
}
