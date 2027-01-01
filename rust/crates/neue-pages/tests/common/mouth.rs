//! A device's voice of the tests' own, under the pages' one seam (`neue_pages::sound`): it hears what it is told to, reads until
//! it is told that it is done, and fetches its model piece by piece.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_pages::shell::App;
use neue_pages::sound::sound_over;
use neue_sound::mic::Turn;
use neue_sound::speaker::NoSpeaker;
use neue_sound::{Ask, Heard, Voice};

use super::window::Window;

#[derive(Default)]
pub struct Kept {
    pub deaf: bool,
    pub dumb: bool,
    /// Its model is still to be fetched.
    pub lacks: bool,
    /// What was listened for, in turn.
    pub asks: Vec<Ask>,
    /// How many are listened to now.
    pub open: usize,
    /// What it hears next.
    pub tells: VecDeque<Heard>,
    /// What it writes out where it is told to stop.
    pub said: String,
    /// What was read aloud, and how fast.
    pub read: Vec<(String, f32)>,
    /// Over nought, it reads on.
    pub reads: usize,
    /// How long it takes to shut its microphone once it is let go of, in milliseconds.
    pub slow: u64,
    /// How often it began to read with the microphone open.
    pub heard_itself: usize,
    /// How often it was told to stop reading.
    pub hushes: usize,
    /// What came of the model so far, and how it ends.
    pub pieces: VecDeque<Result<u64, String>>,
    pub fetched: Vec<VoiceModel>,
    pub warmed: Vec<VoiceModel>,
    /// What each window of a seminar is written out as, in turn; past the last, nothing is in it.
    pub windows: VecDeque<Result<&'static str, String>>,
    /// How many windows it was handed, with the hints and the language of the last.
    pub read_out: usize,
    pub told: (String, String),
    /// The model it was last asked for, and the one a seminar was last read with.
    pub asked_for: Option<VoiceModel>,
    pub read_with: Option<VoiceModel>,
    /// It waits before each window for this to be more than it has read.
    pub lets: Option<usize>,
}

/// The test's end of it.
#[derive(Clone, Default)]
pub struct Mouth(Arc<Mutex<Kept>>);

impl Mouth {
    pub fn given(app: &mut App) -> Self {
        let mouth = Mouth::default();
        sound_over(app, Arc::new(mouth.clone()), Arc::new(NoSpeaker));
        mouth
    }

    /// The same, and the seminars begun with it as the app does when it starts.
    pub fn with_seminars(app: &mut App) -> Self {
        let mouth = Mouth::given(app);
        let here = neue_pages::seminars::here::Here::new(app, |_| {});
        neue_pages::seminars::opened_by(app, Arc::new(here));
        mouth
    }

    pub fn kept(&self) -> MutexGuard<'_, Kept> {
        self.0.lock().expect("a list")
    }

    pub fn hears(&self, heard: Heard) {
        self.kept().tells.push_back(heard);
    }
}

fn a_moment() {
    std::thread::sleep(Duration::from_millis(1));
}

impl Voice for Mouth {
    fn can_listen(&self) -> bool {
        !self.kept().deaf
    }

    fn uses_models(&self) -> bool {
        true
    }

    fn needs_model(&self, model: VoiceModel) -> bool {
        let mut kept = self.kept();
        kept.asked_for = Some(model);
        kept.lacks
    }

    fn download(&self, model: VoiceModel, goes_on: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        self.kept().fetched.push(model);
        loop {
            let piece = self.kept().pieces.pop_front();
            match piece {
                Some(Ok(bytes)) if bytes == model.bytes() => {
                    self.kept().lacks = false;
                    return Ok(());
                }
                Some(Ok(bytes)) => {
                    if !goes_on(bytes) {
                        return Err("Stopped.".to_string());
                    }
                }
                Some(Err(why)) => return Err(why),
                None => a_moment(),
            }
        }
    }

    fn listen(&self, ask: &Ask, turn: Turn, hears: &mut dyn FnMut(Heard)) {
        {
            let mut kept = self.kept();
            kept.asks.push(ask.clone());
            kept.open += 1;
        }
        while !turn.asked().gone() {
            let next = self.kept().tells.pop_front();
            if let Some(heard) = next {
                let last = matches!(heard, Heard::Final(_) | Heard::Failed(_));
                hears(heard);
                if last {
                    break;
                }
            } else if turn.asked().stopped() {
                hears(Heard::Transcribing);
                hears(Heard::Final(self.kept().said.clone()));
                break;
            } else {
                a_moment();
            }
        }
        let slow = self.kept().slow;
        std::thread::sleep(Duration::from_millis(slow));
        self.kept().open -= 1;
    }

    fn prewarm(&self, model: VoiceModel) {
        self.kept().warmed.push(model);
    }

    fn writes_seminars(&self) -> bool {
        true
    }

    fn segments(&self, model: VoiceModel, _: &[f32], hints: &str, language: &str) -> Result<Vec<Raw>, String> {
        let waits = || {
            let kept = self.kept();
            kept.lets.is_some_and(|lets| lets <= kept.read_out)
        };
        while waits() {
            a_moment();
        }
        let mut kept = self.kept();
        kept.read_out += 1;
        kept.read_with = Some(model);
        kept.told = (hints.to_string(), language.to_string());
        let said = kept.windows.pop_front().transpose()?;
        Ok(said.into_iter().map(|text| Raw { t0: 0, t1: 900, text: text.to_string() }).collect())
    }

    fn can_speak(&self) -> bool {
        !self.kept().dumb
    }

    fn speak(&self, text: &str, rate: f32, wanted: &dyn Fn() -> bool) {
        {
            let mut kept = self.kept();
            kept.read.push((text.to_string(), rate));
            kept.heard_itself += usize::from(kept.open > 0);
        }
        while self.kept().reads > 0 && wanted() {
            a_moment();
        }
    }

    fn stop_speaking(&self) {
        self.kept().hushes += 1;
    }

    fn close(&self) {}
}

/// Waited until it is so.
#[track_caller]
pub fn until(w: &mut Window, what: &str, so: impl Fn(&Window) -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_mins(1) {
        w.hands.dispatch(neue_pages::desk::Input::Tick);
        w.settled();
        if so(w) {
            return;
        }
        a_moment();
    }
    let said = w.said();
    panic!("never {what}: {:?}", &said[said.len().saturating_sub(40)..]);
}
