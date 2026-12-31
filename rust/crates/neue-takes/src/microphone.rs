//! A microphone open for a take (`LiveMic`, `DeskMic` in `present/record/DeskMedia.kt`): how loud it is, for the meter, and while a
//! take records its sound in the take's file, none of it while the take is paused.
//!
//! **Its sound keeps the take's clock.** A sound card has a clock of its own, which runs a little fast or slow: a hundred parts in
//! a million is ten frames of a video in an hour. Kotlin writes what comes and lets the two part. Here a sample is given twice or
//! left out now and then, at most one in a hundred ([`InStep`]), and what a card loses is silence.

use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::camera::{Moment, Woken};
use crate::sound::Writer;

/// What a microphone gives when it is asked, within a tenth of a second or so whatever its device does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Heard {
    /// It is open, at so many samples a second. Said once, before any.
    Open(u32),
    /// Samples, of one channel.
    Samples(Vec<i16>),
    /// Whether what comes is silence from now on, because another app has the microphone (B993).
    Silenced(bool),
    /// Nothing yet.
    Waiting,
    /// There will be no more, and why.
    Gone(String),
}

/// Where the sound comes from. Dropped, the device is let go of.
pub type Ear = Box<dyn FnMut() -> Heard + Send>;

/// The machine's microphones, as a take asks for them.
pub trait Ears: Send + Sync {
    /// Their names, the system's own first.
    fn names(&self) -> Vec<String>;

    /// The one called `name`, else the system's own, being opened: this returns at once.
    fn listen(&self, name: Option<&str>) -> Ear;
}

/// `DeskMic.silent()`: silence at the clock's pace, where there is no microphone.
#[must_use]
pub fn silent() -> Ear {
    const RATE: u32 = 48_000;
    let (mut begun, mut given) = (None, 0);
    Box::new(move || {
        let Some(begun) = begun else {
            begun = Some(Instant::now());
            return Heard::Open(RATE);
        };
        std::thread::sleep(Duration::from_millis(20));
        let due = begun.elapsed().as_micros() as usize * RATE as usize / 1_000_000;
        // A second at most: the hours a machine slept through are no sound of the take's (B1305), and one piece of them was gigabytes.
        let some = (due - given).min(RATE as usize);
        given = due;
        Heard::Samples(vec![0; some])
    })
}

/// How long the sound is listened to before it is said to run ahead or behind: the piece that came soonest in it says so, since
/// a piece may be late and never early.
const LISTENS: i64 = 1_000;
/// Nearer than this, in ms, nothing is done.
const NEAR: i64 = 5;
/// Further behind than this, in ms, for as long as [`SURE`], and the device lost some: it is silence, at once. A piece that is only
/// late is followed by those that were waiting behind it.
const LOST: i64 = 250;
/// In ms.
const SURE: i64 = 200;
/// At the most one sample in so many is given twice or left out.
const ONE_IN: usize = 100;

/// Sound kept in step with the take's clock.
#[derive(Debug, Clone)]
pub struct InStep {
    rate: i64,
    /// Samples given so far.
    given: i64,
    /// Those still to be made up for: more are wanted, or fewer.
    owes: i64,
    /// Samples since one was last given twice or left out.
    since: usize,
    /// Since when this stretch is listened to, and how far behind its soonest piece came.
    soonest: Option<(i64, i64)>,
    /// The same of a stretch in which every piece came as if some were lost.
    lost: Option<(i64, i64)>,
}

impl InStep {
    /// At `rate` samples a second, nothing given yet.
    #[must_use]
    pub fn new(rate: u32) -> Self {
        Self { rate: i64::from(rate), given: 0, owes: 0, since: 0, soonest: None, lost: None }
    }

    fn samples(&self, ms: i64) -> i64 {
        ms * self.rate / 1_000
    }

    /// `piece`, the last of which was heard at `at` on the take's clock, as it is to be written.
    pub fn push(&mut self, piece: &[i16], at: i64) -> Vec<i16> {
        let mut out = Vec::with_capacity(piece.len() + piece.len() / ONE_IN + 1);
        let behind = self.samples(at) - self.given - piece.len() as i64;
        if self.given == 0 {
            // The take began before its first sound came.
            out.resize(usize::try_from(behind).unwrap_or(0), 0);
        } else if behind >= self.samples(LOST) {
            let (since, least) = heard(self.lost, at, behind);
            self.lost = Some((since, least));
            if at - since >= SURE {
                (self.owes, self.soonest, self.lost) = (0, None, None);
                out.resize(usize::try_from(least).unwrap_or(0), 0);
            }
        } else if self.owes == 0 {
            let (since, least) = heard(self.soonest, at, behind);
            self.soonest = Some((since, least));
            if at - since >= LISTENS {
                self.soonest = None;
                if least.abs() >= self.samples(NEAR) {
                    self.owes = least;
                }
            }
        }
        if behind < self.samples(LOST) {
            self.lost = None;
        }
        for sample in piece {
            self.since += 1;
            let turn = self.owes != 0 && self.since >= ONE_IN;
            if turn {
                self.since = 0;
            }
            if turn && self.owes < 0 {
                self.owes += 1;
                continue;
            }
            out.push(*sample);
            if turn && self.owes > 0 {
                self.owes -= 1;
                out.push(*sample);
            }
        }
        self.given += out.len() as i64;
        out
    }
}

/// A stretch listened to since `at` at the latest, and the least any piece of it is behind.
fn heard(stretch: Option<(i64, i64)>, at: i64, behind: i64) -> (i64, i64) {
    stretch.map_or((at, behind), |(since, least)| (since, least.min(behind)))
}

struct File {
    writer: Writer,
    step: InStep,
    moment: Moment,
}

struct Shared {
    running: AtomicBool,
    /// Whether another app has it, and the system gives silence for it.
    silenced: AtomicBool,
    /// Whether the person muted it: silence is written for as long.
    muted: AtomicBool,
    /// Heard again just now: the piece on its way was begun before it was, and is silence too.
    trails: AtomicBool,
    /// Whether somebody looks at how loud it is.
    metered: AtomicBool,
    /// Its samples a second; 0 until it is open.
    rate: AtomicU32,
    /// How loud it is, as an `f32`'s bits.
    level: AtomicU32,
    error: Mutex<Option<String>>,
    file: Mutex<Option<File>>,
}

fn held<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `LiveMic`. Closed when it is dropped.
pub struct Microphone {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Microphone {
    /// The one `ear` hears by. `woken` is told when it is open and when something is said; and, once it is [`Self::metered`], as
    /// the level changes.
    pub fn new(ear: Ear, woken: Woken) -> io::Result<Self> {
        let shared = Arc::new(Shared {
            running: AtomicBool::new(true),
            silenced: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            trails: AtomicBool::new(false),
            metered: AtomicBool::new(false),
            rate: AtomicU32::new(0),
            level: AtomicU32::new(0),
            error: Mutex::default(),
            file: Mutex::default(),
        });
        let own = Arc::clone(&shared);
        let thread = std::thread::Builder::new().name("a take's microphone".into());
        let thread = thread.spawn(move || own.run(ear, &*woken))?;
        Ok(Self { shared, thread: Some(thread) })
    }

    /// Whether it is open, and may record.
    #[must_use]
    pub fn open(&self) -> bool {
        self.shared.rate.load(Ordering::Acquire) > 0
    }

    /// Whether another app has it: what it gives until then is silence.
    #[must_use]
    pub fn silenced(&self) -> bool {
        self.shared.silenced.load(Ordering::Acquire)
    }

    /// Muted from now on, or heard again: what is written meanwhile is silence, so the sound stays in step.
    pub fn mute(&self, on: bool) {
        self.shared.trails.store(!on && self.muted(), Ordering::Release);
        self.shared.muted.store(on, Ordering::Release);
    }

    /// Whether the person muted it.
    #[must_use]
    pub fn muted(&self) -> bool {
        self.shared.muted.load(Ordering::Acquire)
    }

    /// How loud it is is shown from now on. While a take records nobody sees it, and a window is not woken for every piece.
    pub fn metered(&self) {
        self.shared.metered.store(true, Ordering::Relaxed);
    }

    /// How loud it is now, 0 to 1.
    #[must_use]
    pub fn level(&self) -> f32 {
        f32::from_bits(self.shared.level.load(Ordering::Relaxed))
    }

    /// What went wrong, in words; none while it works.
    #[must_use]
    pub fn error(&self) -> Option<String> {
        held(&self.shared.error).clone()
    }

    /// `startRecording`: what is heard from now on written into a WAV at `path`, at its `moment`.
    ///
    /// # Errors
    ///
    /// A file that could not be begun, or a microphone that is not open.
    pub fn record(&self, path: &Path, moment: Moment) -> io::Result<()> {
        let rate = self.shared.rate.load(Ordering::Acquire);
        if rate == 0 {
            return Err(io::Error::other("the microphone is not open"));
        }
        let writer = Writer::new(path, i32::try_from(rate).map_err(io::Error::other)?, 1)?;
        *held(&self.shared.file) = Some(File { writer, step: InStep::new(rate), moment });
        Ok(())
    }

    /// `stopRecording()`: the file finished and closed when this returns. It may wait on the disk.
    pub fn stop_recording(&self) {
        let file = held(&self.shared.file).take();
        if let Some(Err(why)) = file.map(|file| file.writer.close()) {
            *held(&self.shared.error) = Some(broken(&why));
        }
    }

    /// Whether its sound is being written.
    #[must_use]
    pub fn recording(&self) -> bool {
        held(&self.shared.file).is_some()
    }
}

impl Drop for Microphone {
    fn drop(&mut self) {
        self.shared.running.store(false, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
        self.stop_recording();
    }
}

fn broken(why: &io::Error) -> String {
    format!("The sound's file: {why}")
}

/// `rms(b, n)`: how loud `samples` are, stretched so that a voice near by fills the meter.
fn loud(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|sample| (f64::from(*sample) / 32_768.0).powi(2)).sum();
    ((sum / samples.len() as f64).sqrt() * 4.0).clamp(0.0, 1.0) as f32
}

impl Shared {
    fn run(&self, mut ear: Ear, woken: &(dyn Fn() + Send + Sync)) {
        while self.running.load(Ordering::Acquire) {
            match ear() {
                Heard::Open(rate) => self.rate.store(rate, Ordering::Release),
                Heard::Samples(samples) => {
                    let broke = !self.keep(&samples);
                    let level = loud(&samples).to_bits();
                    let other = self.level.swap(level, Ordering::Relaxed) != level;
                    let shown = other && self.metered.load(Ordering::Relaxed);
                    if !(broke || shown) {
                        continue;
                    }
                }
                Heard::Silenced(now) => {
                    if self.silenced.swap(now, Ordering::AcqRel) == now {
                        continue;
                    }
                }
                Heard::Waiting => continue,
                Heard::Gone(why) => {
                    *held(&self.error) = Some(format!("The microphone stopped: {why}"));
                    self.level.store(0, Ordering::Relaxed);
                    woken();
                    break;
                }
            }
            woken();
        }
    }

    /// Into the take's file. A write that fails ends the take's sound as it stands, and it is said; the meter goes on. Whether all is well.
    fn keep(&self, samples: &[i16]) -> bool {
        // Muted is asked first: as it is heard again, what trails is set before it.
        let muted = self.muted.load(Ordering::Acquire);
        let trails = !muted && self.trails.swap(false, Ordering::AcqRel);
        let mut file = held(&self.file);
        let Some(own) = file.as_mut() else { return true };
        let Some(at) = (own.moment)() else { return true };
        // A piece half heard as it is muted, or as it is heard again, is silence whole.
        let quiet = (muted || trails).then(|| vec![0; samples.len()]);
        let sound = own.step.push(quiet.as_deref().unwrap_or(samples), at);
        if let Err(why) = own.writer.write(&sound) {
            *file = None;
            *held(&self.error) = Some(broken(&why));
            return false;
        }
        true
    }
}
