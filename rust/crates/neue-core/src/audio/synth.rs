//! `core/audio/Synth.kt`: oscillators with their edges smoothed (polyBLEP), the RBJ biquads Web Audio's filters are, a wave
//! shaper, envelopes that ramp and decay as Web Audio's do, a small reverb, and the takeover's sounds made of them.
//!
//! Parity lane: `sounds`.

use std::f64::consts::PI;

use crate::ai::chessy::takeover_horn as horn;
use crate::ai::round_to_int;
use crate::kotlin::floats::coerce64;
use crate::kotlin::random::Random;

/// `Wave`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Wave {
    Sine,
    Triangle,
    Saw,
    Square,
}

/// `Osc`: a running oscillator.
#[derive(Debug, Clone, PartialEq)]
pub struct Osc {
    wave: Wave,
    rate: f64,
    p: f64,
}

impl Osc {
    /// `Osc(type, rate, phase)`.
    #[must_use]
    pub fn new(wave: Wave, rate: i32, phase: f64) -> Self {
        Self { wave, rate: f64::from(rate), p: phase }
    }

    /// `next`: a sample at `freq` Hz.
    pub fn next(&mut self, freq: f64) -> f64 {
        let inc = freq / self.rate;
        let p = self.p;
        let v = match self.wave {
            Wave::Sine => (2.0 * PI * p).sin(),
            Wave::Triangle => 1.0 - 4.0 * (p - 0.5).abs(),
            Wave::Saw => (2.0 * p - 1.0) - blep(p, inc),
            Wave::Square => (if p < 0.5 { 1.0 } else { -1.0 }) + blep(p, inc) - blep((p + 0.5) % 1.0, inc),
        };
        self.p += inc;
        if self.p >= 1.0 {
            self.p -= 1.0;
        }
        v
    }
}

fn blep(t: f64, dt: f64) -> f64 {
    if dt <= 0.0 {
        0.0
    } else if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// `Biquad`: a biquad as Web Audio's: lowpass, highpass, bandpass (constant peak) and peaking, from the RBJ cookbook. Each
/// sets it and leaves what has gone through it.
#[derive(Debug, Clone, PartialEq)]
pub struct Biquad {
    rate: f64,
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

/// The filters' ordinary Q, to the four places Kotlin has it.
#[allow(clippy::approx_constant)]
pub const Q: f64 = 0.7071;

impl Biquad {
    /// `Biquad(rate)`: it lets everything through until it is set.
    #[must_use]
    pub fn new(rate: i32) -> Self {
        Self { rate: f64::from(rate), b: [1.0, 0.0, 0.0], a: [0.0; 2], x: [0.0; 2], y: [0.0; 2] }
    }

    /// `lowpass`.
    pub fn lowpass(&mut self, f: f64, q: f64) -> &mut Self {
        self.set(f, q, |c, al| [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al])
    }

    /// `highpass`.
    pub fn highpass(&mut self, f: f64, q: f64) -> &mut Self {
        self.set(f, q, |c, al| [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al])
    }

    /// `bandpass`.
    pub fn bandpass(&mut self, f: f64, q: f64) -> &mut Self {
        self.set(f, q, |c, al| [al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al])
    }

    /// `peaking`.
    pub fn peaking(&mut self, f: f64, q: f64, db: f64) -> &mut Self {
        let a = 10.0_f64.powf(db / 40.0);
        self.set(f, q, |c, al| [1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a])
    }

    fn set(&mut self, f: f64, q: f64, k: impl Fn(f64, f64) -> [f64; 6]) -> &mut Self {
        let w = 2.0 * PI * coerce64(f, 10.0, self.rate * 0.49) / self.rate;
        let al = w.sin() / (2.0 * q);
        let c = k(w.cos(), al);
        self.b = [c[0] / c[3], c[1] / c[3], c[2] / c[3]];
        self.a = [c[4] / c[3], c[5] / c[3]];
        self
    }

    /// `next`.
    pub fn next(&mut self, x: f64) -> f64 {
        let ([b0, b1, b2], [a1, a2], [x1, x2], [y1, y2]) = (self.b, self.a, self.x, self.y);
        let y = b0 * x + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        self.x = [x, x1];
        self.y = [y, y1];
        y
    }
}

/// `env`: Web Audio's envelope: a linear ramp to `peak` in `attack`, then an exponential fall to 0.0001 over `decay`.
#[must_use]
pub fn env(t: f64, attack: f64, peak: f64, decay: f64) -> f64 {
    if t < 0.0 {
        return 0.0;
    }
    if t < attack {
        return peak * t / attack;
    }
    let u = (t - attack) / decay;
    if u >= 1.0 { 0.0 } else { peak * ((0.0001 / peak).ln() * u).exp() }
}

/// An exponential glide from `a` to `b` over `len` seconds, held at `b` after.
pub(crate) fn glide(t: f64, a: f64, b: f64, len: f64) -> f64 {
    if t >= len { b } else { a * (b / a).powf(t / len) }
}

/// How many samples `seconds` are, one at least.
pub(crate) fn samples(seconds: f64, rate: i32) -> usize {
    usize::try_from(round_to_int(seconds * f64::from(rate)).max(1)).unwrap_or(1)
}

/// Where a sound laid `seconds` in starts, in samples.
fn start(seconds: f64, rate: i32) -> usize {
    usize::try_from(round_to_int(seconds * f64::from(rate))).unwrap_or_default()
}

/// Each sample's time, from 0.
pub(crate) fn times(n: usize, rate: i32) -> impl Iterator<Item = f64> {
    let dt = 1.0 / f64::from(rate);
    (0..u32::try_from(n).unwrap_or(u32::MAX)).map(move |i| f64::from(i) * dt)
}

/// `Synth`: see the file. Deterministic for a seed.
#[derive(Debug, Clone)]
pub struct Synth {
    rate: i32,
    rng: Random,
}

impl Synth {
    /// `Synth(rate, seed)`.
    #[must_use]
    pub fn new(rate: i32, seed: i32) -> Self {
        Self { rate, rng: Random::new(i64::from(seed)) }
    }

    /// `samples`: how many samples `seconds` are.
    #[must_use]
    pub fn samples(&self, seconds: f64) -> usize {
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

    /// A sound of `seconds`, sample by sample from its time.
    fn made(&self, seconds: f64, f: impl FnMut(f64) -> f64) -> Vec<f64> {
        times(self.samples(seconds), self.rate).map(f).collect()
    }

    /// `horn`: the air horn, a blast of `len` seconds, before its echo; the echo's send is added to `echo`.
    pub fn horn(&mut self, len: f64, echo: Option<&mut [f64]>) -> Vec<f64> {
        let f = f64::from(horn::PITCH_HZ);
        let spread = f64::from(horn::SPREAD_CENTS);
        let release = f64::from(horn::RELEASE_S);
        let n = self.samples(len + release + 0.02);
        let mut reed = |wave: Wave, cents: f64, level: f64| {
            (Osc::new(wave, self.rate, self.rng.next_double()), 2.0_f64.powf(cents / 1200.0), level)
        };
        let mut reeds = [
            reed(Wave::Saw, -spread * 0.6, 1.0),
            reed(Wave::Saw, spread * 0.5, 1.0),
            reed(Wave::Saw, spread, 1.0),
            reed(Wave::Square, 0.0, f64::from(horn::PULSE)),
        ];
        let mut air = self.biquad();
        air.bandpass(1600.0, 0.7);
        let mut chain = [self.biquad(), self.biquad(), self.biquad(), self.biquad(), self.biquad()];
        chain[0].peaking(f64::from(horn::LOW_HZ), 1.3, f64::from(horn::LOW_DB));
        chain[1].peaking(f64::from(horn::MID_HZ), 1.6, f64::from(horn::MID_DB));
        chain[2].peaking(f64::from(horn::HIGH_HZ), 2.0, f64::from(horn::HIGH_DB));
        chain[3].lowpass(f64::from(horn::BRIGHT_HZ), Q);
        chain[4].highpass(50.0, Q);
        let drive = f64::from(horn::DRIVE);
        let norm = drive.tanh();
        let vol = f64::from(horn::VOLUME);
        let scoop = f64::from(horn::SCOOP_S);
        let sag_from = scoop.max(len - 0.1);
        let attack = f64::from(horn::ATTACK_S);
        let let_go = attack.max(len - 0.05);
        let mut out = Vec::with_capacity(n);
        for t in times(n, self.rate) {
            let pitch = if t < scoop {
                glide(t, f * f64::from(horn::SCOOP), f, scoop)
            } else if t < sag_from {
                f
            } else {
                glide(t - sag_from, f, f * f64::from(horn::SAG), (len + 0.06) - sag_from)
            };
            let mut x = 0.0;
            for (osc, cents, level) in &mut reeds {
                x += *level * osc.next(pitch * *cents);
            }
            x += f64::from(horn::AIR) * air.next(self.noise());
            let mut y = (coerce64(x, -1.0, 1.0) * drive).tanh() / norm;
            for b in &mut chain {
                y = b.next(y);
            }
            y *= 1.0 + f64::from(horn::FLUTTER_DEPTH) * (2.0 * PI * f64::from(horn::FLUTTER_HZ) * t).sin();
            let level = if t < attack {
                vol * t / attack
            } else if t < let_go {
                vol
            } else {
                vol * ((0.0005 / vol).ln() * ((t - let_go) / (release + 0.05)).min(1.0)).exp()
            };
            out.push(y * level);
        }
        if let Some(echo) = echo {
            for (e, x) in echo.iter_mut().zip(&out) {
                *e += x * f64::from(horn::ECHO);
            }
        }
        out
    }

    /// `static`: band-passed noise somewhere between 1.8 and 4.2 kHz.
    pub fn hiss(&mut self, len: f64) -> Vec<f64> {
        let mut bp = self.biquad();
        bp.bandpass(1800.0 + self.rng.next_double() * 2400.0, 0.8);
        let n = self.samples(len + 0.06);
        times(n, self.rate).map(|t| bp.next(self.noise()) * env(t, 0.01, 0.35, len)).collect()
    }

    /// `tick`: high-passed noise, a click.
    pub fn tick(&mut self) -> Vec<f64> {
        let mut hp = self.biquad();
        hp.highpass(3000.0, Q);
        let n = self.samples(0.05);
        times(n, self.rate).map(|t| hp.next(self.noise()) * env(t, 0.002, 0.5, 0.03)).collect()
    }

    /// `chirp`: a data chirp: a square jumping a fifth up or down after 25 ms.
    pub fn chirp(&mut self) -> Vec<f64> {
        let mut o = self.osc(Wave::Square);
        let f0 = 1200.0 + self.rng.next_double() * 1800.0;
        let f1 = f0 * if self.rng.next_boolean() { 1.5 } else { 0.75 };
        self.made(0.08, |t| o.next(if t < 0.025 { f0 } else { f1 }) * env(t, 0.002, 0.05, 0.05))
    }

    /// `buzz`: distorted buzzing: a low saw and square crushed to a few levels, stuttering, its band sweeping up. No `base`
    /// (0) is a pitch of its own.
    pub fn buzz(&mut self, len: f64, base: f64, gain: f64) -> Vec<f64> {
        let f = if base > 0.0 { base } else { 55.0 + self.rng.next_double() * 70.0 };
        let to = f * if self.rng.next_boolean() { 1.7 } else { 0.55 };
        let (mut saw, mut sq, mut gate) = (self.osc(Wave::Saw), self.osc(Wave::Square), self.osc(Wave::Square));
        let gate_hz = 16.0 + self.rng.next_double() * 26.0;
        let from = 300.0 + self.rng.next_double() * 500.0;
        let up_to = 1400.0 + self.rng.next_double() * 1400.0;
        let mut bp = self.biquad();
        let mut i = 0_usize;
        self.made(len + 0.05, |t| {
            let u = (t / len).min(1.0);
            if i.is_multiple_of(32) {
                bp.bandpass(from * (up_to / from).powf(u), 1.1);
            }
            i += 1;
            let x = saw.next(f + (to - f) * u) + sq.next(f * 2.02);
            let crushed = f64::from(round_to_int((coerce64(x, -1.0, 1.0) * 9.0).tanh() * 3.0)) / 3.0;
            bp.next(crushed) * (0.5 + 0.5 * gate.next(gate_hz)) * env(t, 0.004, gain, len)
        })
    }

    /// `crush`: two buzzes, deep and low, and static.
    pub fn crush(&mut self) -> Vec<f64> {
        let parts = [self.buzz(0.7, 42.0, 0.45), self.buzz(0.5, 90.0, 0.25), self.hiss(0.4)];
        mix(&parts)
    }

    /// `powerdown`: the power going down: a saw falling from 420 Hz to 30 through a low-pass.
    #[must_use]
    pub fn powerdown(&self) -> Vec<f64> {
        let mut o = self.osc(Wave::Saw);
        let mut lp = self.biquad();
        lp.lowpass(1400.0, Q);
        self.made(0.8, |t| lp.next(o.next(glide(t, 420.0, 30.0, 0.7))) * env(t, 0.005, 0.25, 0.7))
    }

    /// `nya`: her chime as she lands: three bells rising, with a little vibrato.
    #[must_use]
    pub fn nya(&self) -> Vec<f64> {
        let mut out = vec![0.0; self.samples(1.2)];
        for (freq, at) in [(1318.5, 0.0), (1760.0, 0.09), (2637.0, 0.18)] {
            let mut o = self.osc(Wave::Sine);
            self.lay(&mut out, at, |t| o.next(freq + 6.0 * (2.0 * PI * 6.0 * t).sin()) * env(t, 0.005, 0.16, 0.9));
        }
        out
    }

    /// Adds a sound to `out` from `at` seconds in to its end, sample by sample from its own time.
    fn lay(&self, out: &mut [f64], at: f64, mut f: impl FnMut(f64) -> f64) {
        let from = start(at, self.rate).min(out.len());
        let left = out.len() - from;
        for (x, t) in out[from..].iter_mut().zip(times(left, self.rate)) {
            *x += f(t);
        }
    }

    /// `popup`: a warning window popping up: a bright square "bip" dropping a fourth, crushed.
    pub fn popup(&mut self) -> Vec<f64> {
        let mut o = self.osc(Wave::Square);
        let f0 = 880.0 * if self.rng.next_boolean() { 1.0 } else { 1.12 };
        self.made(0.16, |t| {
            let x = o.next(if t < 0.05 { f0 } else { f0 * 0.75 });
            f64::from(round_to_int(x * 3.0)) / 3.0 * env(t, 0.002, 0.09, 0.12)
        })
    }

    /// `huh`: "Huh?": a triangle rising like a question.
    #[must_use]
    pub fn huh(&self) -> Vec<f64> {
        let mut o = self.osc(Wave::Triangle);
        self.made(0.3, |t| o.next(glide(t, 700.0, 1500.0, 0.18)) * env(t, 0.01, 0.14, 0.25))
    }

    /// `key`: a key typed in her box.
    pub fn key(&mut self) -> Vec<f64> {
        let mut o = self.osc(Wave::Triangle);
        let f = 1900.0 + self.rng.next_double() * 700.0;
        self.made(0.05, |t| o.next(f) * env(t, 0.001, 0.05, 0.03))
    }

    /// `restore`: Ai's restore: one quiet clean tick.
    #[must_use]
    pub fn restore(&self) -> Vec<f64> {
        let mut o = self.osc(Wave::Sine);
        self.made(0.16, |t| o.next(1046.5) * env(t, 0.003, 0.07, 0.12))
    }

    /// `powerup`: the power coming back: a rising sine and a major chord.
    #[must_use]
    pub fn powerup(&self) -> Vec<f64> {
        let mut out = vec![0.0; self.samples(1.95)];
        let mut rise = self.osc(Wave::Sine);
        for (x, t) in out.iter_mut().zip(times(self.samples(0.6), self.rate)) {
            *x += rise.next(glide(t, 180.0, 660.0, 0.5)) * env(t, 0.02, 0.18, 0.5);
        }
        for (k, freq) in [(0.0, 523.25), (1.0, 659.25), (2.0, 783.99)] {
            let mut o = self.osc(Wave::Triangle);
            self.lay(&mut out, 0.45 + k * 0.06, |t| o.next(freq) * env(t, 0.02, 0.09, 1.2));
        }
        out
    }

    /// `room`: the horn's echo: a small reverb of four combs and two all-passes (a short dark room), low-passed at 2.2 kHz,
    /// run over a whole send bus.
    #[must_use]
    pub fn room(&self, send: &[f64]) -> Vec<f64> {
        let line = |s: f64| (vec![0.0; start(s, self.rate)], 0_usize);
        let mut combs = [0.0297, 0.0371, 0.0411, 0.0437].map(line);
        let mut passes = [0.005, 0.0017].map(line);
        let mut lp = self.biquad();
        lp.lowpass(2200.0, Q);
        send.iter()
            .map(|x| {
                let mut y = 0.0;
                for (buf, pos) in &mut combs {
                    let o = buf[*pos];
                    buf[*pos] = x + o * 0.78;
                    *pos = (*pos + 1) % buf.len();
                    y += o;
                }
                y /= 4.0;
                for (buf, pos) in &mut passes {
                    let o = buf[*pos];
                    let v = y + o * 0.5;
                    buf[*pos] = v;
                    *pos = (*pos + 1) % buf.len();
                    y = o - v * 0.5;
                }
                lp.next(y)
            })
            .collect()
    }
}

/// `mix`: sounds laid over one another from their start.
#[must_use]
pub fn mix(parts: &[Vec<f64>]) -> Vec<f64> {
    let mut out = vec![0.0; parts.iter().map(Vec::len).max().unwrap_or_default()];
    for p in parts {
        for (x, y) in out.iter_mut().zip(p) {
            *x += y;
        }
    }
    out
}

/// `pcm16`: samples as 16-bit, clipped.
#[must_use]
pub fn pcm16(x: &[f64], gain: f64) -> Vec<i16> {
    x.iter().map(|x| short(round_to_int(x * gain * 32_767.0))).collect()
}

/// A whole number cut to 16 bits' ends.
pub(crate) fn short(n: i32) -> i16 {
    i16::try_from(n).unwrap_or(if n > 0 { i16::MAX } else { i16::MIN })
}

/// `peak`: the loudest sample, either way.
#[must_use]
pub fn peak(x: &[f64]) -> f64 {
    x.iter().fold(0.0, |most, x| most.max(x.abs()))
}

/// `rms`: how loud a run of samples is on the whole.
#[must_use]
pub fn rms(x: &[f64]) -> f64 {
    let n = f64::from(u32::try_from(x.len().max(1)).unwrap_or(u32::MAX));
    (x.iter().fold(0.0, |s, x| s + x * x) / n).sqrt()
}
