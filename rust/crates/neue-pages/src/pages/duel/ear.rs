//! The device's own ear and voice for the table (`DuelVoice.kt`'s half that hears), over the one [`Sound`] every page has: there is
//! one microphone, so holding M takes it from Ai, and Ai takes it back.

use std::cell::Cell;

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_sound::Ask;
use neue_sound::Heard as Sounds;
use neue_sound::mic::Owner;

use super::voice::{Heard, Speech};
use crate::shell::{App, Waker};
use crate::sound::{Deaf, Listening, Reading, Sound};

const KEPT: &str = "A seminar is recording: the microphone is its until it stops";

/// It, for the table.
pub(super) struct Ear {
    sound: Sound,
    waker: Waker,
    /// Whether there is a microphone, asked of the system at most once a press: it is drawn by, and the asking is slow.
    hears: Cell<Option<bool>>,
    listening: Option<(u64, Listening)>,
    /// What is told of a listening that never began.
    untold: Vec<(u64, Heard)>,
    reading: Option<Reading>,
    warmed: Option<VoiceModel>,
}

/// The device's voice; none where it has none.
pub(super) fn of(app: &App) -> Option<Box<dyn Speech>> {
    let sound = app.held::<Sound>().filter(|sound| sound.is_here())?.clone();
    Some(Box::new(Ear {
        sound,
        waker: app.waker.clone(),
        hears: Cell::new(None),
        listening: None,
        untold: Vec::new(),
        reading: None,
        warmed: None,
    }))
}

impl Speech for Ear {
    fn hears(&self) -> bool {
        self.hears.get().unwrap_or_else(|| {
            let hears = self.sound.can_listen();
            self.hears.set(Some(hears));
            hears
        })
    }

    fn looks_again(&mut self) {
        self.hears.set(None);
    }

    fn speaks(&self) -> bool {
        self.sound.can_speak()
    }

    fn kept(&self) -> Option<&'static str> {
        (self.sound.owner() == Some(Owner::Seminar)).then_some(KEPT)
    }

    fn needs(&self, model: VoiceModel) -> bool {
        self.sound.needs_model(model)
    }

    fn warms(&mut self, model: VoiceModel) {
        if self.sound.uses_models() && self.warmed.replace(model) != Some(model) {
            self.sound.prewarm(model);
        }
    }

    fn listen(&mut self, turn: u64, hints: &str, model: VoiceModel) {
        self.listening = None;
        let ask = Ask { model, hints: hints.to_string(), command: true };
        match self.sound.listen(Owner::Duel, ask, self.waker.clone()) {
            Ok(listening) => self.listening = Some((turn, listening)),
            Err(why) => {
                let why = match why {
                    Deaf::NoMicrophone => "No microphone could be found".to_string(),
                    Deaf::Taken(_) => KEPT.to_string(),
                    Deaf::Failed(why) => why,
                };
                self.untold.push((turn, Heard::Failed(why)));
                self.waker.wake();
            }
        }
    }

    fn stop(&mut self) {
        if let Some((_, listening)) = &self.listening {
            listening.stop();
        }
    }

    fn forget(&mut self) {
        self.listening = None;
    }

    fn told(&mut self) -> Vec<(u64, Heard)> {
        let mut told = std::mem::take(&mut self.untold);
        while let Some((turn, next)) = self.listening.as_ref().and_then(|(turn, l)| Some((*turn, l.next()?))) {
            told.push(match next {
                Some(Sounds::Ordinary) => (turn, Heard::Ordinary),
                Some(Sounds::Level(level)) => (turn, Heard::Level(level)),
                Some(Sounds::Partial(words)) => (turn, Heard::Partial(words)),
                Some(Sounds::Transcribing) => (turn, Heard::Writing),
                Some(Sounds::Final(words)) => (turn, Heard::Words(words)),
                Some(Sounds::Failed(why)) => (turn, Heard::Failed(why)),
                None => {
                    self.listening = None;
                    (turn, Heard::Over)
                }
            });
        }
        told
    }

    fn say(&mut self, words: &str, rate: f32) {
        self.reading = self.sound.speak(words, rate, self.waker.clone());
    }

    fn hush(&mut self) {
        if self.reading.take().is_some() {
            self.sound.stop_speaking();
        }
    }

    fn taken(&mut self) -> bool {
        if self.reading.as_ref().is_some_and(Reading::over) {
            self.reading = None;
        }
        self.reading.is_some() || self.sound.owner().is_some()
    }
}
