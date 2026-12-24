//! The microphone of a seminar being recorded, on a thread of its own: opened, its sound written as it comes, and once the seminar
//! stops brought to 16 kHz.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::seminar::seminar;
use neue_core::present::record::wav;

use super::SAVE_MS;
use super::files::Files;
use super::wave::{bytes, raw_of};
use super::ways::Microphone;
use crate::work::{Asked, Tell};

/// `MIC_TRIES`, `MIC_RETRY_MS`: how often the microphone is opened before the seminar goes on without it, and the wait between.
const MIC_TRIES: usize = 2;
const MIC_RETRY_MS: u64 = 600;
/// How long it rests when there is nothing to hear.
const REST_MS: u64 = 40;

/// What becomes of the sound when the seminar stops.
pub(super) const KEPT: u8 = 0;
/// The app is closing: the recording stands as it is, for the next start.
pub(super) const LEFT: u8 = 1;
/// The seminar's deck is gone, and the sound with it.
pub(super) const DISCARDED: u8 = 2;

/// What the window says to the microphone.
#[derive(Default)]
pub(super) struct Line {
    /// What it hears is written: not before the window knows where on the seminar's clock the sound begins, nor while paused.
    pub writes: AtomicBool,
    /// What becomes of it.
    pub fate: AtomicU8,
}

/// What the window is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Heard {
    /// It is open.
    Open,
    /// None could be opened.
    None,
    /// The sound could not be written.
    Unwritten,
    /// It stopped by itself.
    Lost,
    /// Nothing new: the window is woken to keep the working copy.
    Beat,
}

/// The sound of one seminar.
pub(super) struct Sound<'a> {
    pub files: &'a Files,
    pub line: &'a Line,
    pub deck: &'a str,
    pub id: &'a str,
    /// The microphone the person chose; none is the system's own.
    pub microphone: Option<&'a str>,
}

impl Sound<'_> {
    /// From the microphone opened to the sound kept.
    pub fn records(&self, asked: &Asked, tell: &Tell<Heard>) {
        self.hears(asked, tell);
        match self.line.fate.load(Ordering::SeqCst) {
            KEPT => self.files.convert(self.deck, self.id),
            DISCARDED => self.files.drop_deck(self.deck),
            _ => {}
        }
    }

    fn opens(&self, asked: &Asked) -> Option<Box<dyn Microphone>> {
        for attempt in 0..MIC_TRIES {
            if attempt > 0 {
                rests(MIC_RETRY_MS, asked);
            }
            let microphone = self.files.ways.microphone(self.microphone);
            if microphone.is_some() || asked.stopped() {
                return microphone;
            }
        }
        None
    }

    fn hears(&self, asked: &Asked, tell: &Tell<Heard>) {
        let raw = raw_of(&seminar::audio(self.deck, self.id));
        let root = &self.files.root;
        let mut microphone = self.opens(asked);
        let mut second = usize::MAX;
        tell.say(match &microphone {
            None => Heard::None,
            Some(m) => {
                let (rate, channels) = (m.rate(), m.channels());
                second = usize::try_from(rate.saturating_mul(channels)).unwrap_or(1).max(1);
                let made = root.create_dir(&seminar::audio_dir(self.deck));
                if made.and_then(|()| root.write(&raw, &wav::header(rate, channels, 0))).is_ok() {
                    Heard::Open
                } else {
                    microphone = None;
                    Heard::Unwritten
                }
            }
        });
        let mut heard: Vec<i16> = Vec::new();
        let mut beat = Instant::now();
        while !asked.stopped() {
            let writes = self.line.writes.load(Ordering::SeqCst);
            match microphone.as_mut().map(|m| m.hear()) {
                Some(Some(more)) if !more.is_empty() => {
                    if writes {
                        heard.extend(more);
                    }
                }
                Some(None) => {
                    microphone = None;
                    tell.say(Heard::Lost);
                }
                _ => rests(REST_MS, asked),
            }
            if heard.len() >= second && !self.writes_down(&raw, &mut heard) {
                microphone = None;
                tell.say(Heard::Unwritten);
            }
            if beat.elapsed() >= Duration::from_millis(SAVE_MS.unsigned_abs()) {
                beat = Instant::now();
                tell.say(Heard::Beat);
            }
        }
        self.writes_down(&raw, &mut heard);
    }

    /// Whether what was heard is written; it is let go of either way.
    fn writes_down(&self, raw: &str, heard: &mut Vec<i16>) -> bool {
        let sound = std::mem::take(heard);
        sound.is_empty() || self.files.root.append(raw, &bytes(&sound)).is_ok()
    }
}

/// Waits, a moment at a time, for as long as nothing stops it.
fn rests(ms: u64, asked: &Asked) {
    let begun = Instant::now();
    while !asked.stopped() && begun.elapsed() < Duration::from_millis(ms) {
        thread::sleep(Duration::from_millis(REST_MS.min(ms)));
    }
}
