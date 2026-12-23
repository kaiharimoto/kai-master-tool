//! `neue/platform/Speaker.kt`: the sounds the app makes in code, played. The device asks for samples by its own clock, from its
//! own thread, so what is drawn can follow what is heard ([`Playing::heard`]). Where there is no device nothing plays, nothing
//! fails and no thread stays.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use crate::waits::Once;

/// How many samples are asked for at a time, as Kotlin asks.
const CHUNK: usize = 256;

/// What fills a chunk with the next samples, and says how many: fewer than it holds are the last.
type Fill = Box<dyn FnMut(&mut [i16]) -> usize + Send>;

/// The speaker.
pub trait Speaker: Send + Sync {
    /// `feed` played on the speaker in use, which is opened on a thread of its own: this returns at once.
    fn open(&self, feed: Feed);
}

/// `play(pcm, rate, from)`: `pcm` at `rate` samples a second from the sample `from` on, until it runs out or is stopped; none
/// when there is nothing after `from`.
pub fn play(speaker: &dyn Speaker, pcm: Arc<[i16]>, rate: u32, from: usize) -> Option<Playing> {
    if from >= pcm.len() {
        return None;
    }
    let mut at = from;
    let fill: Fill = Box::new(move |chunk| {
        let n = chunk.len().min(pcm.len() - at);
        chunk[..n].copy_from_slice(&pcm[at..at + n]);
        at += n;
        n
    });
    Some(started(speaker, rate, fill))
}

/// `stream(rate, fill)`: `fill` asked for the next samples, again and again, until it is stopped.
pub fn stream(speaker: &dyn Speaker, rate: u32, mut fill: impl FnMut(&mut [i16]) + Send + 'static) -> Playing {
    let endless = move |chunk: &mut [i16]| {
        fill(chunk);
        chunk.len()
    };
    started(speaker, rate, Box::new(endless))
}

fn started(speaker: &dyn Speaker, rate: u32, fill: Fill) -> Playing {
    let shared =
        Arc::new(Shared { rate, stopped: AtomicBool::new(false), heard: AtomicU64::new(0), over: Once::default() });
    let feed = Feed {
        shared: Arc::clone(&shared),
        fill,
        chunk: vec![0; CHUNK],
        at: CHUNK,
        ends: CHUNK,
        around: None,
        between: 0.0,
        given: 0,
        ran_out: false,
    };
    speaker.open(feed);
    Playing(shared)
}

#[derive(Debug)]
struct Shared {
    rate: u32,
    stopped: AtomicBool,
    /// Samples of the sound's own that have been heard.
    heard: AtomicU64,
    over: Once,
}

/// `Playing`: sound playing. Dropped, it stops.
#[derive(Debug)]
pub struct Playing(Arc<Shared>);

impl Playing {
    /// It ends at once.
    pub fn stop(&self) {
        self.0.stopped.store(true, Ordering::SeqCst);
    }

    /// Whether it is over: run out, stopped, or never begun, there being no device.
    pub fn over(&self) -> bool {
        self.0.stopped.load(Ordering::SeqCst) || self.0.over.is_done()
    }

    /// How much of the sound has been heard, by the device's own clock.
    pub fn heard(&self) -> Duration {
        Duration::from_secs_f64(self.0.heard.load(Ordering::SeqCst) as f64 / f64::from(self.0.rate.max(1)))
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        self.stop();
    }
}

/// A sound as a device draws on it, at the device's own rate. Dropped, the sound is over.
pub struct Feed {
    shared: Arc<Shared>,
    fill: Fill,
    chunk: Vec<i16>,
    /// Where in the chunk the next sample is.
    at: usize,
    /// Where the chunk's samples end.
    ends: usize,
    /// The two samples the device's next one falls between, each none past the sound's end; and how far past the first it does.
    around: Option<[Option<i16>; 2]>,
    between: f64,
    /// Samples of the sound's own handed over.
    given: u64,
    /// The last of it has been handed over.
    ran_out: bool,
}

impl std::fmt::Debug for Feed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Feed(at {} a second, {} given)", self.shared.rate, self.given)
    }
}

impl Feed {
    /// Samples a second.
    pub fn rate(&self) -> u32 {
        self.shared.rate
    }

    /// Whether nothing more of it is to be heard.
    pub fn stopped(&self) -> bool {
        self.shared.stopped.load(Ordering::SeqCst)
    }

    /// What says it has stopped, for the thread that holds the device.
    pub fn watch(&self) -> impl Fn() -> bool + Send + 'static {
        let shared = Arc::clone(&self.shared);
        move || shared.stopped.load(Ordering::SeqCst)
    }

    fn sample(&mut self) -> Option<i16> {
        if self.at == self.ends && self.ends == CHUNK {
            let (fill, chunk) = (&mut self.fill, &mut self.chunk);
            // Called from the system's own thread, which nothing may unwind through: a sound that fails is over.
            self.ends = catch_unwind(AssertUnwindSafe(|| fill(chunk))).unwrap_or(0).min(CHUNK);
            self.at = 0;
        }
        if self.at == self.ends {
            return None;
        }
        let sample = self.chunk[self.at];
        self.at += 1;
        self.given += 1;
        Some(sample)
    }

    /// The next of it for a device that plays `rate` frames of `channels` samples a second, the same in every channel, and
    /// `ahead` the time until the first of them is heard. What is left over is silent. Whether there is more.
    pub fn draw(&mut self, out: &mut [f32], channels: usize, rate: u32, ahead: Duration) -> bool {
        out.fill(0.0);
        if self.stopped() {
            return false;
        }
        // What was handed over before is heard but for what still waits to be.
        let waits = (ahead.as_secs_f64() * f64::from(self.shared.rate)) as u64;
        self.shared.heard.fetch_max(self.given.saturating_sub(waits), Ordering::SeqCst);
        let step = f64::from(self.shared.rate) / f64::from(rate.max(1));
        for frame in out.chunks_mut(channels.max(1)) {
            let mut around = match self.around {
                Some(around) => around,
                None => [self.sample(), self.sample()],
            };
            while self.between >= 1.0 {
                around = [around[1], self.sample()];
                self.between -= 1.0;
            }
            self.around = Some(around);
            let Some(last) = around[0].map(f64::from) else {
                self.ran_out = true;
                return false;
            };
            let next = around[1].map_or(0.0, f64::from);
            let value = (last + (next - last) * self.between) / 32_768.0;
            frame.fill(value as f32);
            self.between += step;
        }
        true
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        // The device lets go of it once it has played what it held.
        if self.ran_out {
            self.shared.heard.store(self.given, Ordering::SeqCst);
        }
        self.shared.over.done();
    }
}

/// No speaker: a scene, a test, a machine with none.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoSpeaker;

impl Speaker for NoSpeaker {
    fn open(&self, _: Feed) {}
}
