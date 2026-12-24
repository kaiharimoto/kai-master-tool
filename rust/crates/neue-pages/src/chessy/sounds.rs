//! What she is heard with (`PetAudio.kt`): her sounds made in code once, off the window's thread, the first time she comes
//! out, and one stream to the speaker while she is out and sound is on. Where there is no speaker nothing plays and nothing
//! fails.
//!
//! The speaker is behind [`Speaker`]. The app's is handed to her with the rest of the pages' sound
//! ([`crate::sound::sound_over`]); until it is, she is silent.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use neue_core::audio::pet_sounds::{MASTER, PetMix, PetSound, PetSounds, RATE};
use neue_core::audio::takeover_sound;
use neue_core::kotlin::random::Random;

use crate::shell::{App, Held, Waker};
use crate::work::{Came, Work};

/// What asks for the next samples, 16 bits each.
pub type Fill = Box<dyn FnMut(&mut [i16]) + Send>;

/// The speaker, as the app has one.
pub trait Speaker {
    /// `fill` asked for the next samples, `rate` a second, again and again until what this gives back is stopped or let go.
    fn stream(&self, rate: u32, fill: Fill) -> Box<dyn Stream>;
}

/// Sound playing. Let go of, it stops.
pub trait Stream {
    /// It ends at once.
    fn stop(&self);

    /// How much of it has been heard, in milliseconds by the device's own clock; none where there is no device.
    fn heard(&self) -> Option<i64>;
}

/// The app's speaker, for whoever sounds; none until the app gives one.
#[derive(Default)]
pub struct Speakers(pub Option<Rc<dyn Speaker>>);

impl Held for Speakers {
    fn make(_app: &App) -> Self {
        Speakers::default()
    }
}

/// The pages' own speaker ([`crate::sound::sound_over`]), as she asks for one.
pub(crate) struct ByTheApp(pub Arc<dyn neue_sound::speaker::Speaker>);

impl Speaker for ByTheApp {
    fn stream(&self, rate: u32, fill: Fill) -> Box<dyn Stream> {
        Box::new(neue_sound::speaker::stream(self.0.as_ref(), rate, fill))
    }
}

impl Stream for neue_sound::speaker::Playing {
    fn stop(&self) {
        neue_sound::speaker::Playing::stop(self);
    }

    fn heard(&self) -> Option<i64> {
        let heard = i64::try_from(neue_sound::speaker::Playing::heard(self).as_millis()).ok()?;
        Some(heard).filter(|heard| *heard > 0 || !self.over())
    }
}

/// Every take of each of her sounds.
type Takes = HashMap<u8, Vec<Vec<f32>>>;

/// Her sounds, made once and kept for as long as the app runs.
#[derive(Default)]
struct Made {
    takes: Option<Takes>,
    coming: Option<Work<Takes>>,
}

/// Her voice and her toys' noises while she is out.
pub(super) struct Audio {
    made: Made,
    mix: Arc<Mutex<PetMix>>,
    stream: Option<Box<dyn Stream>>,
    on: bool,
    random: Random,
    /// What was asked for last, for a test to hear.
    #[cfg(test)]
    pub asked: Vec<(PetSound, f32)>,
}

impl Audio {
    pub fn new(seed: i32) -> Self {
        Audio {
            made: Made::default(),
            mix: Arc::new(Mutex::new(PetMix::new(MASTER))),
            stream: None,
            on: false,
            random: Random::new(i64::from(seed)),
            #[cfg(test)]
            asked: Vec::new(),
        }
    }

    /// Whether sound is on now.
    pub fn on(&self) -> bool {
        self.on
    }

    fn mixing<R>(&self, does: impl FnOnce(&mut PetMix) -> R) -> R {
        does(&mut self.mix.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Sound on or off; off stops the stream and every sound. Without a speaker nothing is made either.
    pub fn start(&mut self, on: bool, speaker: Option<&Rc<dyn Speaker>>, waker: &Waker) {
        self.on = on;
        let Some(speaker) = speaker.filter(|_| on) else { return self.stop() };
        if self.made.takes.is_none() && self.made.coming.is_none() {
            // A making that dies leaves her quiet: never the app's end.
            let made = Work::begin("Chessy's sounds", waker.clone(), |_, tell| {
                let made = PetSounds::new(RATE, 21).render();
                tell.say(made.into_iter().map(|(sound, takes)| (place(sound), takes)).collect());
            });
            self.made.coming = made.ok();
        }
        if self.stream.is_none() {
            let mix = self.mix.clone();
            let fill = move |out: &mut [i16]| mix.lock().unwrap_or_else(PoisonError::into_inner).fill(out);
            self.stream = Some(speaker.stream(RATE.unsigned_abs(), Box::new(fill)));
        }
    }

    pub fn stop(&mut self) {
        if let Some(stream) = self.stream.take() {
            stream.stop();
        }
        self.mixing(PetMix::stop_all);
    }

    /// Takes in what the thread that makes them has told.
    pub fn follow(&mut self) {
        while let Some(came) = self.made.coming.as_ref().and_then(Work::next) {
            match came {
                Came::Found(made) => {
                    self.made.takes = Some(made);
                }
                Came::Died(_) | Came::Over => {
                    self.made.coming = None;
                    // Not begun again: a second time would end as the first did.
                    self.made.takes.get_or_insert_with(HashMap::new);
                }
            }
        }
    }

    /// Plays `sound` at `gain`, a take of it chosen at random; what [`Audio::cut`] stops it by, or 0.
    pub fn play(&mut self, sound: PetSound, gain: f32) -> i32 {
        self.take(sound, gain, None)
    }

    /// The same, the take of it said where there is one.
    pub fn take(&mut self, sound: PetSound, gain: f32, take: Option<usize>) -> i32 {
        #[cfg(test)]
        self.asked.push((sound, gain));
        if !self.on || self.stream.is_none() {
            return 0;
        }
        let Some(takes) = self.made.takes.as_ref().and_then(|takes| takes.get(&place(sound))) else { return 0 };
        if takes.is_empty() {
            return 0;
        }
        let any = || self.random.next_int_until(i32::try_from(takes.len()).unwrap_or(1)).unsigned_abs() as usize;
        let at = take.filter(|at| *at < takes.len()).unwrap_or_else(any);
        let samples = takes[at].clone();
        self.mixing(|mix| mix.play(samples, gain))
    }

    /// Stops a sound [`Audio::play`] started.
    pub fn cut(&mut self, id: i32) {
        if id != 0 {
            self.mixing(|mix| mix.stop(id));
        }
    }
}

/// What the soundtrack's coins start from, as Kotlin has it.
const SEED: i32 = 7;

/// The takeover's soundtrack (`Takeovers.sound`): made whole off the window's thread the first time it is wanted, then played
/// from wherever the clock is.
#[derive(Default)]
pub(super) struct Track {
    made: Option<Arc<Vec<i16>>>,
    coming: Option<Work<Vec<i16>>>,
    stream: Option<Box<dyn Stream>>,
}

impl Track {
    /// Plays it from `at` seconds, if it does not play already and is made.
    pub fn plays(&mut self, speaker: &Rc<dyn Speaker>, at: f32, waker: &Waker) {
        if self.stream.is_some() {
            return;
        }
        while let Some(came) = self.coming.as_ref().and_then(Work::next) {
            match came {
                Came::Found(made) => self.made = Some(Arc::new(made)),
                Came::Died(_) | Came::Over => {
                    self.coming = None;
                    // Not begun again: a second time would end as the first did.
                    self.made.get_or_insert_with(Arc::default);
                }
            }
        }
        let Some(made) = self.made.clone() else {
            if self.coming.is_none() {
                let made = Work::begin("Chessy's takeover's sound", waker.clone(), |_, tell| {
                    tell.say(takeover_sound::render(takeover_sound::RATE, SEED, &[]));
                });
                self.coming = made.ok();
            }
            return;
        };
        let mut next = takeover_sound::sample_at(at, takeover_sound::RATE);
        let fill = move |out: &mut [i16]| {
            for sample in out {
                *sample = made.get(next).copied().unwrap_or_default();
                next += 1;
            }
        };
        self.stream = Some(speaker.stream(takeover_sound::RATE.unsigned_abs(), Box::new(fill)));
    }

    /// It ends at once; what is made is kept.
    pub fn stop(&mut self) {
        if let Some(stream) = self.stream.take() {
            stream.stop();
        }
    }
}

impl Drop for Track {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stop();
    }
}

fn place(sound: PetSound) -> u8 {
    PetSound::ENTRIES.iter().position(|s| *s == sound).unwrap_or_default() as u8
}
