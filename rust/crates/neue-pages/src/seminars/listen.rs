//! A seminar's sound written out on this computer (`Seminars.listen`): a window at a time, cut between words, each segment on the
//! seminar's own clock. What is read is kept as it goes, so a stop, the person's or the app closing, goes on from there.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use neue_core::ai::seminar::seminar::{self, DONE, PARTIAL, Seminar, SpeechSegment, Transcription};
use neue_core::ai::seminar::seminar_listening::{self as listening, FRAME_MS, MAX_MS, RATE};

use super::files::Files;
use super::wave::Wave;
use crate::work::{Asked, Tell};

/// `YIELD_MS`: how long it waits between windows while someone else listens.
const YIELD_MS: u64 = 500;
/// `SAVE_WINDOWS`: the synced file is written after this many windows, and at the end.
const SAVE_WINDOWS: usize = 8;

/// What is to be written out, and how.
pub(super) struct Wanted {
    pub deck: String,
    pub id: String,
    pub model: String,
    pub language: String,
    pub hints: String,
    /// From the start again; what was written out before stays past where the new reading has got to.
    pub again: bool,
    /// Whether the person keeps a sound that is written out, as they have it now.
    pub keeps: Arc<AtomicBool>,
}

/// What the window is told of it.
pub(super) enum Told {
    /// How far into its sound it is, and how long that is, in milliseconds.
    At(i64, i64),
    /// It is written out to the end of its sound, in this many lines.
    Written { lines: usize, whole: bool },
    /// It could not be, in words for the person.
    Not(String),
}

/// `frames * 1000 / RATE`, in milliseconds.
fn ms_of(frames: u64) -> i64 {
    i64::try_from(frames * 1000 / RATE as u64).unwrap_or(i64::MAX)
}

/// The seminar written out; it ends where it is told to, with what it read kept.
pub(super) fn write_out(files: &Files, w: &Wanted, asked: &Asked, tell: &Tell<Told>) {
    let Some(mut s) = files.read(&w.deck, &w.id) else { return };
    let mut before: Vec<SpeechSegment> = Vec::new();
    if w.again {
        before = std::mem::take(&mut s.speech);
        s.transcription = Transcription::default();
    }
    // A recording a crash left behind is kept at 16 kHz first.
    files.convert(&w.deck, &w.id);
    let sound = Wave::open(&files.root, &seminar::audio(&w.deck, &w.id));
    let Some(sound) = sound.filter(|it| usize::try_from(it.rate) == Ok(RATE) && it.channels == 1) else {
        return tell.say(Told::Not("No sound is kept for this seminar".into()));
    };
    let speech = s.speech.clone();
    let mut at = Listener { files, w, before, sound, s, speech, unsaved: 0, windows: 0, longest: 0, spent: 0 };
    let ended = at.reads(asked, tell);
    // Stopped, or broken off: what was read is kept.
    if at.unsaved > 0 && ended != Ended::Gone {
        files.keep(&at.s, true);
    }
    if let Some(each) = at.spent.checked_div(at.windows) {
        let (id, model, n, longest) = (&w.id, &w.model, at.windows, at.longest);
        files.event(&format!(
            "A seminar written out ({id}, {model}): {n} windows, {each} ms each, the longest {longest} ms"
        ));
    }
    match ended {
        Ended::Whole => {
            let whole = at.s.transcription.state == DONE;
            tell.say(Told::Written { lines: at.s.speech.len(), whole });
        }
        Ended::Broken(why) => tell.say(Told::Not(format!("The seminar could not be written out: {why}"))),
        Ended::Stopped | Ended::Gone => {}
    }
}

/// How a reading ended.
#[derive(PartialEq, Eq)]
enum Ended {
    /// At its sound's end.
    Whole,
    /// It was told to stop.
    Stopped,
    /// The seminar was deleted meanwhile, and is not written back.
    Gone,
    /// The model could not read it.
    Broken(String),
}

struct Listener<'a> {
    files: &'a Files,
    w: &'a Wanted,
    before: Vec<SpeechSegment>,
    sound: Wave,
    s: Seminar,
    /// What this reading has, without what was there before it.
    speech: Vec<SpeechSegment>,
    unsaved: usize,
    /// How many windows were read, and how long the longest and all of them held the model.
    windows: i64,
    longest: i64,
    spent: i64,
}

impl Listener<'_> {
    fn reads(&mut self, asked: &Asked, tell: &Tell<Told>) -> Ended {
        let total = ms_of(self.sound.frames_left());
        let mut at = self.s.transcription.up_to_ms.clamp(0, total);
        self.sound.skip(u64::try_from(at).unwrap_or(0) * RATE as u64 / 1000);
        let most = (MAX_MS + 4_000) * RATE / 1000;
        let mut heard: Vec<f32> = Vec::new();
        tell.say(Told::At(at, total));
        loop {
            // Whoever listens at the microphone goes first.
            while !asked.stopped() && self.files.ways.taken() {
                thread::sleep(Duration::from_millis(YIELD_MS));
            }
            if asked.stopped() {
                return Ended::Stopped;
            }
            let more = self.sound.next((most - heard.len()) as u64);
            heard.extend(more.iter().map(|s| f32::from(*s) / 32_768.0));
            if heard.is_empty() {
                return Ended::Whole;
            }
            let over = self.sound.frames_left() == 0;
            let levels = listening::levels(&heard);
            let frames = listening::cut(&levels, over);
            let cut = (frames * RATE * FRAME_MS / 1000).min(heard.len());
            let end = at + ms_of(cut as u64);
            if listening::heard(&levels[..frames.min(levels.len())])
                && let Err(why) = self.window(&heard[..cut], at, end)
            {
                return Ended::Broken(why);
            }
            heard.drain(..cut);
            at = end;
            let state = if over && heard.is_empty() { DONE } else { PARTIAL };
            self.s.speech = listening::with_tail(&self.speech, &self.before, self.s.sound_from + at);
            self.s.transcription = Transcription {
                state: state.into(),
                up_to_ms: at,
                model: self.w.model.clone(),
                language: self.w.language.clone(),
                at: self.files.ways.now(),
            };
            self.unsaved += 1;
            if self.unsaved >= SAVE_WINDOWS || state == DONE {
                // One in which no words were heard keeps its sound.
                if state == DONE && !self.s.speech.is_empty() && !self.w.keeps.load(Ordering::SeqCst) {
                    self.files.marks(&self.s);
                }
                if !self.files.keep(&self.s, true) {
                    return Ended::Gone;
                }
                self.unsaved = 0;
            }
            tell.say(Told::At(at, total));
            // At its end whoever asks it to stop comes too late: that it is whole is said, and its sound goes where none is kept.
            if state == DONE {
                return Ended::Whole;
            }
        }
    }

    /// One window of the sound, from `at` to `end`, read into the seminar.
    fn window(&mut self, sound: &[f32], at: i64, end: i64) -> Result<(), String> {
        let (ways, w) = (&self.files.ways, self.w);
        let begun = ways.now();
        let mut said = ways.segments(&w.model, sound, &w.hints, &w.language)?;
        said.retain(|raw| !listening::invented(&raw.text));
        let took = ways.now() - begun;
        self.windows += 1;
        self.spent += took;
        self.longest = self.longest.max(took);
        let from = self.s.sound_from;
        let placed = listening::place(from + at, from + end, &said);
        self.speech = listening::merge(&self.speech, from + at, &placed);
        Ok(())
    }
}
