//! `core/audio/PetSounds.kt`: every sound of Chessy's petting mode: her cat sounds by a small formant voice, a purr, and the
//! toys' and effects' sounds from oscillators, filters and noise; and the mixer that plays them over one another.
//!
//! Parity lane: `sounds`.

use std::f64::consts::PI;

use super::synth::{Biquad, Osc, Q, Wave, env, glide, samples, short, times};
use crate::kotlin::floats::{coerce64, double_to_int, narrow, round_to_int, tanh};
use crate::kotlin::random::Random;

/// `PetSound`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum PetSound {
    Nya,
    Mew,
    Trill,
    Purr,
    Nyaa,
    Giggle,
    Mrrp,
    Hmph,
    Nom,
    Snap,
    Land,
    Thud,
    Bell,
    Wind,
    Scurry,
    Boing,
    Swish,
    Rustle,
    Sparkle,
    Chime,
    Pop,
}

impl PetSound {
    /// `entries`.
    pub const ENTRIES: [Self; 21] = [
        Self::Nya,
        Self::Mew,
        Self::Trill,
        Self::Purr,
        Self::Nyaa,
        Self::Giggle,
        Self::Mrrp,
        Self::Hmph,
        Self::Nom,
        Self::Snap,
        Self::Land,
        Self::Thud,
        Self::Bell,
        Self::Wind,
        Self::Scurry,
        Self::Boing,
        Self::Swish,
        Self::Rustle,
        Self::Sparkle,
        Self::Chime,
        Self::Pop,
    ];
}

/// `Nya`: the nya's knobs: pitch points in Hz, times in seconds, the rest shares.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Nya {
    pub pitch: f64,
    pub length: f64,
    pub start: f64,
    pub peak: f64,
    pub end: f64,
    pub peak_at: f64,
    pub tail: f64,
    pub open: f64,
    pub shut: f64,
    pub mouth: f64,
    pub jaw_at: f64,
    pub close: f64,
    pub trill: f64,
    pub roll: f64,
    pub hum: f64,
    pub nasal: f64,
    pub hump: f64,
    pub tilt: f64,
    pub breath: f64,
    pub rough: f64,
    pub vib: f64,
    pub purr: f64,
    pub attack: f64,
    pub release: f64,
}

/// `NYA`: her nya, as kai tuned it: a rolled "mrr", a hum, then a nya that rises.
pub const NYA: Nya = Nya {
    pitch: 1.37,
    length: 0.37,
    start: 400.0,
    peak: 645.0,
    end: 795.0,
    peak_at: 0.41,
    tail: 0.13,
    open: 1260.0,
    shut: 710.0,
    mouth: 1.3,
    jaw_at: 0.36,
    close: 0.88,
    trill: 0.13,
    roll: 38.5,
    hum: 0.14,
    nasal: 0.0,
    hump: 0.0,
    tilt: 1.65,
    breath: 0.09,
    rough: 0.15,
    vib: 0.008,
    purr: 0.04,
    attack: 0.02,
    release: 0.31,
};

/// `MEW`: shy, surprised, an oops, a sad face: a small, short mew, the mouth barely opening.
pub const MEW: Nya = Nya {
    length: 0.22,
    trill: 0.0,
    hum: 0.05,
    start: 520.0,
    peak: 640.0,
    end: 660.0,
    peak_at: 0.5,
    tail: 0.05,
    open: 1080.0,
    jaw_at: 0.4,
    close: 0.5,
    attack: 0.012,
    release: 0.35,
    ..NYA
};

/// `TRILL`: delighted: rolled all the way through as it opens, rising.
pub const TRILL: Nya = Nya {
    length: 0.36,
    trill: 0.3,
    hum: 0.0,
    roll: 27.0,
    start: 420.0,
    peak: 560.0,
    end: 700.0,
    peak_at: 0.75,
    tail: 0.08,
    open: 1080.0,
    jaw_at: 0.45,
    close: 0.3,
    ..NYA
};

/// `MRRP`: a leap, or finding something: a quick rolled chirp up.
pub const MRRP: Nya = Nya {
    length: 0.2,
    trill: 0.08,
    hum: 0.0,
    roll: 30.0,
    start: 480.0,
    peak: 700.0,
    end: 760.0,
    peak_at: 0.8,
    tail: 0.05,
    open: 1050.0,
    jaw_at: 0.5,
    close: 0.2,
    attack: 0.01,
    release: 0.3,
    ..NYA
};

/// `NYAA`: catnip: her nya drawn out and dreamy, a swell in the middle, a little vibrato and purr.
pub const NYAA: Nya = Nya {
    length: 0.9,
    hump: 1.0,
    vib: 0.03,
    start: 400.0,
    peak: 660.0,
    end: 520.0,
    peak_at: 0.3,
    tail: 0.0,
    jaw_at: 0.25,
    close: 0.6,
    breath: 0.12,
    purr: 0.1,
    ..NYA
};

/// `HMPH`: cross: a closed-mouth "mm-hm" that barely opens, falling.
pub const HMPH: Nya = Nya {
    length: 0.32,
    trill: 0.0,
    hum: 0.2,
    start: 520.0,
    peak: 560.0,
    end: 420.0,
    peak_at: 0.3,
    tail: 0.0,
    open: 860.0,
    shut: 680.0,
    jaw_at: 0.4,
    close: 0.6,
    breath: 0.14,
    ..NYA
};

/// `GIGGLE`: one syllable of the giggle.
pub const GIGGLE: Nya = Nya {
    length: 0.1,
    trill: 0.0,
    hum: 0.0,
    start: 600.0,
    peak: 700.0,
    end: 660.0,
    peak_at: 0.4,
    tail: 0.0,
    open: 1150.0,
    jaw_at: 0.35,
    close: 0.5,
    attack: 0.008,
    release: 0.4,
    ..NYA
};

/// `GIGGLE_STEPS`: its syllables' pitches.
pub const GIGGLE_STEPS: [f64; 4] = [1.1, 1.04, 0.98, 0.94];
/// Seconds between them.
pub const GIGGLE_SPACING: f64 = 0.12;
/// The samples a second everything is made at.
pub const RATE: i32 = 32_000;
/// Takes of each sound, pitches a little apart, so nothing repeats exactly.
pub const VARIANTS: i32 = 3;
/// The loudness every sound is brought to.
pub const CEILING: f64 = 0.9;
/// Seconds the mouse is heard running.
pub const SCURRY_FOR: f64 = 4.5;
/// kai's tuning of the snap's pitch.
pub const SNAP_PITCH: f64 = 0.96;

fn smooth(x: f64) -> f64 {
    let c = coerce64(x, 0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

/// `PetSounds`: see the file. Deterministic for a seed.
#[derive(Debug, Clone)]
pub struct PetSounds {
    rate: i32,
    rng: Random,
}

impl PetSounds {
    /// `PetSounds(rate, seed)`.
    #[must_use]
    pub fn new(rate: i32, seed: i32) -> Self {
        Self { rate, rng: Random::new(i64::from(seed)) }
    }

    /// `render`: every take of every sound, as floats.
    pub fn render(&mut self) -> Vec<(PetSound, Vec<Vec<f32>>)> {
        let mut takes = |s: PetSound| (0..VARIANTS).map(|k| to_floats(&self.make(s, k))).collect();
        PetSound::ENTRIES.into_iter().map(|s| (s, takes(s))).collect()
    }

    /// `make`.
    pub fn make(&mut self, sound: PetSound, take: i32) -> Vec<f64> {
        let p = 1.0 + (f64::from(take) - f64::from(VARIANTS - 1) / 2.0) * 0.06;
        match sound {
            PetSound::Nya => self.nya(&NYA, p * NYA.pitch),
            PetSound::Mew => self.nya(&MEW, p * MEW.pitch),
            PetSound::Nyaa => self.nya(&NYAA, p * NYAA.pitch),
            PetSound::Hmph => self.nya(&HMPH, p * HMPH.pitch),
            PetSound::Trill => self.nya(&TRILL, p * TRILL.pitch),
            PetSound::Mrrp => self.nya(&MRRP, p * MRRP.pitch),
            PetSound::Giggle => self.giggle(p),
            PetSound::Purr => self.purr(1.7, p),
            PetSound::Nom => self.nom(p),
            PetSound::Snap => self.snap(p * SNAP_PITCH),
            PetSound::Land => self.land(p),
            PetSound::Thud => self.thud(p),
            PetSound::Bell => self.bell(p),
            PetSound::Wind => self.wind(p),
            PetSound::Scurry => self.scurry(SCURRY_FOR),
            PetSound::Boing => self.boing(p),
            PetSound::Swish => self.swish(p),
            PetSound::Rustle => self.rustle(),
            PetSound::Sparkle => self.sparkle(p),
            PetSound::Chime => self.chime(take),
            PetSound::Pop => self.pop(p),
        }
    }

    /// `loud`: one take of `sound` at the loudness ceiling, as the takeover lays her voice into its soundtrack.
    pub fn loud(&mut self, sound: PetSound, take: i32) -> Vec<f64> {
        let x = self.make(sound, take);
        let k = lift(&x);
        x.into_iter().map(|x| x * k).collect()
    }

    fn n(&self, seconds: f64) -> usize {
        samples(seconds, self.rate)
    }

    fn noise(&mut self) -> f64 {
        self.rng.next_double() * 2.0 - 1.0
    }

    fn osc(&self, wave: Wave) -> Osc {
        Osc::new(wave, self.rate, 0.0)
    }

    fn biquad(&self) -> Biquad {
        Biquad::new(self.rate)
    }

    /// Each sample's time in a sound of `seconds`.
    fn time(&self, seconds: f64) -> impl Iterator<Item = f64> + use<> {
        times(self.n(seconds), self.rate)
    }

    /// Adds a sound to `out` from sample `from`, at most `most` samples of it, each from its own time.
    fn lay(&mut self, out: &mut [f64], from: usize, most: usize, mut f: impl FnMut(&mut Self, f64) -> f64) {
        let from = from.min(out.len());
        let n = (out.len() - from).min(most);
        for (x, t) in out[from..].iter_mut().zip(times(n, self.rate)) {
            *x += f(self, t);
        }
    }

    /// A cat's "nya": a sum of harmonics through three resonances, one jaw gesture opening the first, the pitch through
    /// three points, and a rolled or hummed onset.
    fn nya(&mut self, k: &Nya, p: f64) -> Vec<f64> {
        let rate = f64::from(self.rate);
        let len = k.length;
        let [mut f1, mut f2, mut f3, mut lips] = [self.biquad(), self.biquad(), self.biquad(), self.biquad()];
        let (mut air, mut rumble) = (self.biquad(), self.biquad());
        air.highpass(1800.0, Q);
        rumble.lowpass(180.0, Q);
        let top = k.start.max(k.peak).max(k.end) * (1.0 + k.tail) * p;
        let count = double_to_int(rate * 0.45 / top).max(1);
        let phases: Vec<f64> = (0..count).map(|_| self.rng.next_double()).collect();
        #[allow(clippy::approx_constant)] // Kotlin's own number
        let vph = self.rng.next_double() * 6.28;
        let b0 = (len * 0.5).min(k.trill + k.hum);
        let b1 = (b0 + len * 0.3).max(len - k.nasal);
        let mut ph = 0.0;
        let mut drift = 0.0;
        let mut out = Vec::new();
        for t in self.time(len) {
            let w = t / len;
            let v = (t - b0) / (b1 - b0);
            // the mouth: shut (barely open in a trill) before the body, open and easing back through it, shut for an "n"
            let jaw = if v < 0.0 {
                if t < k.trill { 0.12 } else { 0.0 }
            } else if v > 1.0 {
                0.0
            } else {
                smooth(v / k.jaw_at) * (1.0 - k.close * smooth((v - k.jaw_at) / (1.0 - k.jaw_at)))
            };
            let d = (v - 0.55) / 0.13;
            let dip = k.hump * (-(d * d)).exp();
            let j = jaw * (1.0 - 0.65 * dip);
            let nose = if k.hum > 0.0 && t < b0 {
                1.0 - smooth((t - (b0 - 0.03)) / 0.03)
            } else if k.nasal > 0.0 && t > b1 - 0.03 {
                smooth((t - (b1 - 0.03)) / 0.03)
            } else {
                0.0
            };
            drift = drift * 0.997 + self.noise() * 0.0015;
            let mut f0 = if w < k.peak_at {
                k.start + (k.peak - k.start) * smooth(w / k.peak_at)
            } else {
                k.peak + (k.end - k.peak) * smooth((w - k.peak_at) / (1.0 - k.peak_at))
            };
            f0 *= p
                * (1.0 + k.tail * smooth((w - 0.72) / 0.28))
                * (1.0 - 0.07 * dip)
                * (1.0 + drift * k.rough + k.vib * (2.0 * PI * 5.5 * t + vph).sin());
            ph += f0 / rate;
            let mut src = 0.0;
            for (h, phase) in (1..).map(f64::from).zip(&phases) {
                if h * f0 >= rate * 0.45 {
                    break;
                }
                src += (2.0 * PI * (h * ph + phase)).sin() * h.powf(-k.tilt);
            }
            src += air.next(self.noise()) * k.breath * (0.4 + 0.6 * j);
            let r1 = ((k.shut + (k.open - k.shut) * j) * (1.0 - nose) + 300.0 * nose) * k.mouth;
            let r2 = (2850.0 + 250.0 * j) * k.mouth;
            let r3 = (4700.0 + 150.0 * j) * k.mouth;
            let mut y = f1.bandpass(r1, r1 / 150.0).next(src)
                + (f2.bandpass(r2, r2 / 260.0).next(src) * 0.4 + f3.bandpass(r3, r3 / 380.0).next(src) * 0.15)
                    * (1.0 - 0.8 * nose);
            // the lips: muffled while shut, open with the jaw, closed and quiet for an "m" or "n"
            y = lips.lowpass((1000.0 + 8000.0 * j) * (1.0 - nose) + 500.0 * nose, Q).next(y) * (1.0 - 0.7 * nose);
            let roller = if t < k.trill {
                let r = (PI * k.roll * t).sin();
                0.4 + 0.6 * (r * r)
            } else {
                1.0
            };
            let level = if (0.0..=1.0).contains(&v) { 0.4 + 0.6 * j.max(0.5 * nose) } else { 0.55 };
            let purr = 0.5 + 0.5 * (2.0 * PI * 26.0 * t).sin();
            let purring = if k.purr > 0.0 { 1.0 - k.purr * 0.3 * purr } else { 1.0 };
            let a = level
                * roller
                * purring
                * smooth(t / k.attack)
                * (smooth((len - t) / (len * k.release)) * 1.0001).min(1.0)
                * (1.0 + k.rough * 0.05 * (2.0 * PI * 37.0 * t).sin());
            if k.purr > 0.0 {
                y += rumble.next(self.noise()) * k.purr * 0.6 * purr;
            }
            out.push(y * a);
        }
        out
    }

    /// A giggle: four quick little nyas, each a step lower, in her own voice.
    fn giggle(&mut self, p: f64) -> Vec<f64> {
        let mut out = vec![0.0; self.n(0.5)];
        for (k, step) in (0..).map(f64::from).zip(GIGGLE_STEPS) {
            let h = self.nya(&GIGGLE, p * GIGGLE.pitch * step);
            let at = self.n(k * GIGGLE_SPACING);
            for (x, h) in out.iter_mut().skip(at).zip(h) {
                *x += h;
            }
        }
        out
    }

    /// A purr: throat pulses about 26 a second through a low, breathy resonance, swelling as she breathes in and out.
    fn purr(&mut self, len: f64, p: f64) -> Vec<f64> {
        let (mut lp, mut body) = (self.biquad(), self.biquad());
        lp.lowpass(320.0 * p, Q);
        body.bandpass(140.0 * p, 2.0);
        let mut o = self.osc(Wave::Sine);
        self.time(len)
            .map(|t| {
                let pulse = (PI * 26.0 * p * t).sin().abs().powf(3.0);
                let breath = 0.65 + 0.35 * (2.0 * PI * t / 0.85).sin();
                let throat = lp.next(self.noise()) * 2.2 + body.next(self.noise()) * 1.2 + o.next(52.0 * p) * 0.25;
                throat * pulse * breath * (t / 0.15).min(1.0) * ((len - t) / 0.3).min(1.0) * 0.9
            })
            .collect()
    }

    /// A bite: two clicks of teeth and a soft thump, "nom".
    fn nom(&mut self, p: f64) -> Vec<f64> {
        let mut hp = self.biquad();
        hp.highpass(2200.0, Q);
        let mut o = self.osc(Wave::Sine);
        self.time(0.16)
            .map(|t| {
                let teeth = env(t, 0.0005, 0.9, 0.006) + env(t - 0.05, 0.0005, 0.6, 0.006);
                let click = teeth * hp.next(self.noise());
                click + o.next(glide(t, 240.0 * p, 110.0 * p, 0.07)) * env(t, 0.002, 0.7, 0.09)
            })
            .collect()
    }

    /// Jaws snapping on nothing: one sharp click and a breath of air.
    fn snap(&mut self, p: f64) -> Vec<f64> {
        let (mut hp, mut bp) = (self.biquad(), self.biquad());
        hp.highpass(1800.0 * p, Q);
        bp.bandpass(1200.0 * p, 1.0);
        self.time(0.14)
            .map(|t| {
                let click = hp.next(self.noise()) * env(t, 0.0005, 0.8, 0.008);
                click + bp.next(self.noise()) * env(t, 0.01, 0.25, 0.1)
            })
            .collect()
    }

    /// Her landing: a soft pat on the floor.
    fn land(&mut self, p: f64) -> Vec<f64> {
        let mut lp = self.biquad();
        lp.lowpass(380.0 * p, Q);
        let mut o = self.osc(Wave::Sine);
        self.time(0.16)
            .map(|t| {
                let pat = lp.next(self.noise()) * env(t, 0.002, 1.2, 0.06);
                pat + o.next(glide(t, 120.0 * p, 60.0, 0.1)) * env(t, 0.002, 0.6, 0.12)
            })
            .collect()
    }

    /// The yarn on the floor: a soft, woolly thud.
    fn thud(&mut self, p: f64) -> Vec<f64> {
        let mut lp = self.biquad();
        lp.lowpass(520.0 * p, Q);
        let mut o = self.osc(Wave::Sine);
        self.time(0.18)
            .map(|t| {
                let low = o.next(glide(t, 165.0 * p, 70.0, 0.12)) * env(t, 0.002, 0.8, 0.14);
                low + lp.next(self.noise()) * env(t, 0.001, 0.8, 0.05)
            })
            .collect()
    }

    /// Her bell: a little jingle, three strikes of a small bell's partials with a rattle.
    fn bell(&mut self, p: f64) -> Vec<f64> {
        let mut out = vec![0.0; self.n(0.9)];
        let partials = [(1.0, 0.5), (2.32, 0.3), (4.25, 0.18), (6.63, 0.1)];
        let mut hp = self.biquad();
        hp.highpass(5000.0, Q);
        for (k, at) in [(0.0, 0.0), (1.0, 0.075), (2.0, 0.16)] {
            let base = 1760.0 * p * (1.0 + k * 0.012);
            let mut oscs = [Wave::Sine; 4].map(|w| self.osc(w));
            let strike = 1.0 - k * 0.22;
            let from = self.n(at);
            self.lay(&mut out, from, usize::MAX, |s, t| {
                let mut y = 0.0;
                for ((j, (partial, level)), o) in (0..).map(f64::from).zip(partials).zip(&mut oscs) {
                    y += o.next(base * partial) * level * env(t, 0.001, 1.0, 0.55 / (1.0 + j * 0.6));
                }
                (y + hp.next(s.noise()) * env(t, 0.0005, 0.35, 0.01)) * strike
            });
        }
        out
    }

    /// Winding the mouse: a ratchet's clicks, a little higher each time.
    fn wind(&mut self, p: f64) -> Vec<f64> {
        let mut out = vec![0.0; self.n(0.5)];
        let mut bp = self.biquad();
        bp.bandpass(2800.0 * p, 6.0);
        let click = self.n(0.03);
        for k in (0..8).map(f64::from) {
            let mut o = self.osc(Wave::Triangle);
            let from = self.n(k * 0.055);
            self.lay(&mut out, from, click, |s, t| {
                let ratchet = bp.next(s.noise()) * env(t, 0.0004, 1.4, 0.012);
                ratchet + o.next((1500.0 + k * 60.0) * p) * env(t, 0.0005, 0.2, 0.01)
            });
        }
        out
    }

    /// The mouse running: quick little ticks of its feet over a faint whirr of clockwork, for `len` seconds.
    fn scurry(&mut self, len: f64) -> Vec<f64> {
        let mut whirr = self.osc(Wave::Square);
        let (mut lp, mut bp) = (self.biquad(), self.biquad());
        lp.lowpass(500.0, Q);
        bp.bandpass(3600.0, 4.0);
        let dt = 1.0 / f64::from(self.rate);
        let mut next = 0;
        let mut since = 0_u32;
        self.time(len)
            .enumerate()
            .map(|(i, t)| {
                if i >= next {
                    since = 0;
                    next = i + samples(0.055 + self.rng.next_double() * 0.03, self.rate);
                }
                let fade = (t / 0.1).min(1.0) * ((len - t) / 0.6).min(1.0);
                let feet = bp.next(self.noise()) * env(f64::from(since) * dt, 0.0004, 0.9, 0.01);
                since += 1;
                (feet + lp.next(whirr.next(95.0)) * 0.08) * fade * 0.7
            })
            .collect()
    }

    /// The mouse bouncing off her: a spring's "boing".
    fn boing(&self, p: f64) -> Vec<f64> {
        let mut o = self.osc(Wave::Triangle);
        self.time(0.55)
            .map(|t| {
                let wobble = 1.0 + 0.22 * (-t * 5.0).exp() * (2.0 * PI * 13.0 * t).sin();
                o.next(glide(t, 220.0 * p, 440.0 * p, 0.25) * wobble) * env(t, 0.004, 0.7, 0.5)
            })
            .collect()
    }

    /// The feather sweeping through the air.
    fn swish(&mut self, p: f64) -> Vec<f64> {
        let mut bp = self.biquad();
        self.time(0.2)
            .map(|t| {
                let sweep = glide(t, 700.0 * p, 2600.0 * p, 0.18);
                bp.bandpass(sweep, 1.3).next(self.noise()) * env(t, 0.05, 0.6, 0.14)
            })
            .collect()
    }

    /// The catnip pouch: a crinkle of dry leaves.
    fn rustle(&mut self) -> Vec<f64> {
        let mut out = vec![0.0; self.n(0.45)];
        let mut hp = self.biquad();
        hp.highpass(2500.0, Q);
        let leaf = self.n(0.008);
        for _ in 0..34 {
            let from = samples(self.rng.next_double() * 0.4, self.rate);
            let g = 0.3 + self.rng.next_double() * 0.7;
            self.lay(&mut out, from, leaf, |s, t| s.noise() * g * env(t, 0.0003, 1.0, 0.006));
        }
        out.into_iter().map(|x| hp.next(x) * 0.8).collect()
    }

    /// A twinkle for sparkles: three high pings, quick.
    fn sparkle(&mut self, p: f64) -> Vec<f64> {
        let mut out = vec![0.0; self.n(0.5)];
        for (k, f) in [(0.0, 2637.0), (1.0, 3520.0), (2.0, 4186.0)] {
            let (mut o, mut o2) = (self.osc(Wave::Sine), self.osc(Wave::Sine));
            let from = self.n(k * 0.05);
            self.lay(&mut out, from, usize::MAX, |_, t| {
                (o.next(f * p) + o2.next(f * p * 2.01) * 0.2) * env(t, 0.002, 0.28, 0.28)
            });
        }
        out
    }

    /// Her fondness grown: four bells rising on a pentatonic scale, from a step that rises with `take`.
    fn chime(&mut self, take: i32) -> Vec<f64> {
        let scale = [1046.5, 1174.7, 1318.5, 1568.0, 1760.0, 2093.0, 2349.3, 2637.0];
        let mut out = vec![0.0; self.n(1.3)];
        for k in 0..4 {
            let f = scale[usize::try_from(take.wrapping_add(k).clamp(0, 7)).unwrap_or_default()];
            let (mut o, mut o2) = (self.osc(Wave::Sine), self.osc(Wave::Sine));
            let from = self.n(f64::from(k) * 0.085);
            self.lay(&mut out, from, usize::MAX, |_, t| {
                (o.next(f) + o2.next(f * 2.76) * 0.22) * env(t, 0.003, 0.3, 0.9)
            });
        }
        out
    }

    /// An emote: a round little "bloop".
    fn pop(&self, p: f64) -> Vec<f64> {
        let mut o = self.osc(Wave::Sine);
        self.time(0.12).map(|t| o.next(glide(t, 420.0 * p, 980.0 * p, 0.07)) * env(t, 0.003, 0.55, 0.09)).collect()
    }
}

/// What brings a sound to the ceiling: at most four times what it was.
fn lift(x: &[f64]) -> f64 {
    (CEILING / super::synth::peak(x).max(1e-9)).min(4.0)
}

/// Every sound brought to one loudness ceiling, so the mixer's gains mean the same for each.
fn to_floats(x: &[f64]) -> Vec<f32> {
    let k = lift(x);
    x.iter().map(|x| narrow(x * k)).collect()
}

#[derive(Debug, Clone, PartialEq)]
struct Voice {
    id: i32,
    samples: Vec<f32>,
    gain: f32,
    at: usize,
}

/// `PetMix`: the petting mode's mixer: sounds started at any moment, summed into whatever the speaker asks for next, at most
/// [`MAX`] at once (the oldest let go), softly limited so many at once never clip.
#[derive(Debug, Clone, PartialEq)]
pub struct PetMix {
    master: f32,
    voices: Vec<Voice>,
    ids: i32,
}

/// `PetMix`'s own level.
pub const MASTER: f32 = 0.55;
/// The most sounds at once.
pub const MAX: usize = 14;

impl PetMix {
    /// `PetMix(master)`.
    #[must_use]
    pub fn new(master: f32) -> Self {
        Self { master, voices: Vec::new(), ids: 0 }
    }

    /// `playing`: how many sounds play.
    #[must_use]
    pub fn playing(&self) -> usize {
        self.voices.len()
    }

    /// `play`: starts `samples` at `gain`; the id [`PetMix::stop`] takes, or 0 when nothing started.
    pub fn play(&mut self, samples: Vec<f32>, gain: f32) -> i32 {
        if gain <= 0.0 {
            return 0;
        }
        self.ids = self.ids.wrapping_add(1);
        self.voices.push(Voice { id: self.ids, samples, gain, at: 0 });
        if self.voices.len() > MAX {
            self.voices.remove(0);
        }
        self.ids
    }

    /// `stop`: stops the sound that id was given to, if it still plays.
    pub fn stop(&mut self, id: i32) {
        self.voices.retain(|v| v.id != id);
    }

    /// `stopAll`.
    pub fn stop_all(&mut self) {
        self.voices.clear();
    }

    /// `fill`: the next samples, 16-bit; silence when nothing plays.
    pub fn fill(&mut self, out: &mut [i16]) {
        for (i, x) in out.iter_mut().enumerate() {
            let s = self.voices.iter().fold(0.0, |s, v| v.samples.get(v.at + i).map_or(s, |x| s + x * v.gain));
            *x = short(round_to_int(tanh(s * self.master) * 32_000.0));
        }
        for v in &mut self.voices {
            v.at += out.len();
        }
        self.voices.retain(|v| v.at < v.samples.len());
    }
}
