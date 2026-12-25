//! The desk's voice (`Voice.jvm.kt`): the microphone at 16 kHz, the end of speech found by [`SpeechGate`], and the words written
//! out by a transcriber on this computer. Nothing heard leaves it.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::ai::voice::speech_gate::{self, SpeechGate, State};
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::ai::voice::{command_clip, hints, pcm};
use neue_core::duel::voice::duel_speech;

use crate::aloud::Aloud;
use crate::mic::{Asked, Turn};
use crate::models::Models;
use crate::source::{Microphones, Sound};
use crate::waits::LOOK_UP;
use crate::{Ask, Heard, NOTHING_SAID, Voice};

/// A slice: a tenth of a second.
const SLICE: usize = pcm::RATE / 10;
/// How long a slice under way is waited for once it is to stop: the last word is still being said as the key comes up.
const LAST: Duration = Duration::from_millis(80);
/// A device that is open and gives nothing at all is given up on after this long, as one that gives silence is.
const SILENT: Duration = Duration::from_secs(8);
/// Softer than this at its loudest, the microphone heard nothing at all.
const HEARD_NOTHING: f32 = 0.002;

const NO_MICROPHONE: &str =
    "No microphone could be opened. Check that one is plugged in, and that this app may use it.";
const NOTHING_AT_ALL: &str = "The microphone heard nothing at all. It may be muted, or the system may not let this app use it \
(on Windows: Settings \u{2192} Privacy \u{2192} Microphone; on a Mac: System Settings \u{2192} Privacy & Security \u{2192} \
Microphone).";
/// Kotlin has no words for it: its line reads nothing for ever.
const PULLED_OUT: &str = "The microphone went away. Check that it is plugged in, and try again.";

/// What is to be written out.
#[derive(Debug, Clone, Copy)]
pub struct Clip<'a> {
    /// Sound at 16 kHz, -1 to 1.
    pub samples: &'a [f32],
    /// The words likely to be in it.
    pub hints: &'a str,
    /// Whether it is a command, wanted at once.
    pub command: bool,
}

/// What writes speech out: Whisper, or a made-up one.
pub trait Transcriber: Send + Sync {
    /// `transcribe(file, anyLanguage, samples, hints, command)`: `clip` written out by the model in `file`. It gives up soon
    /// after `asked` says nobody wants it any more.
    ///
    /// # Errors
    ///
    /// Why it could not be, in words.
    fn write_out(&self, file: &Path, any_language: bool, clip: Clip<'_>, asked: &Asked) -> Result<String, String>;

    /// `segments(file, anyLanguage, samples, hints, language)`: a seminar's window, at most 30 s, with each segment's times.
    /// `language` is a code, or blank for the model's own guess where it can tell languages apart.
    ///
    /// # Errors
    ///
    /// Why it could not be, in words.
    fn segments(
        &self,
        file: &Path,
        any_language: bool,
        clip: Clip<'_>,
        language: &str,
        asked: &Asked,
    ) -> Result<Vec<Raw>, String>;
}

/// `Voice` on a desk.
pub struct DeskVoice {
    models: Models,
    microphones: Box<dyn Microphones>,
    transcriber: Arc<dyn Transcriber>,
    aloud: Aloud,
}

/// What came of listening.
enum Listened {
    /// This much sound.
    Sound(Vec<i16>),
    /// Nothing to write out, and why.
    Nothing(&'static str),
    /// Nobody wants it any more.
    Gone,
}

impl DeskVoice {
    /// A voice that writes speech out with `models`.
    pub fn new(
        models: Models,
        microphones: Box<dyn Microphones>,
        transcriber: Arc<dyn Transcriber>,
        aloud: Aloud,
    ) -> Self {
        DeskVoice { models, microphones, transcriber, aloud }
    }

    /// The models, for a seminar's own reading, which asks for one by [`Models::whole`] (`modelFile`).
    pub fn models(&self) -> &Models {
        &self.models
    }

    /// Listens until the person stops, or until it is told to; `level` is told how loud each slice was.
    fn listened(&self, command: bool, asked: &Asked, level: &mut dyn FnMut(f32)) -> Listened {
        // Let go of while it waited its turn: whoever is next opens the microphone, not this one.
        if asked.gone() {
            return Listened::Gone;
        }
        let source = self.microphones.open();
        // A command is push-to-talk: letting go of the key ends it, never a pause.
        let mut gate = if command { SpeechGate::push_to_talk() } else { SpeechGate::default() };
        let mut kept: Vec<i16> = Vec::new();
        let mut read = 0;
        let mut loudest: f32 = 0.0;
        let mut open = false;
        let mut stopped_at: Option<Instant> = None;
        let mut last_heard = Instant::now();
        let mut pulled_out = false;
        let mut stalled = false;
        'listening: loop {
            let mut waits = LOOK_UP;
            if asked.stopped() {
                let at = *stopped_at.get_or_insert_with(Instant::now);
                if asked.gone() || !open {
                    break;
                }
                // Past its time, what was heard already is still taken: on a busy computer the last of it may lie there.
                if at.elapsed() >= LAST {
                    waits = Duration::ZERO;
                }
            }
            match source.next(waits) {
                None if waits.is_zero() => break,
                None if last_heard.elapsed() < SILENT => continue,
                None => {
                    stalled = open;
                    break;
                }
                Some(Sound::Open) => {
                    open = true;
                    last_heard = Instant::now();
                }
                Some(Sound::Samples(some)) => {
                    open = true;
                    // An empty piece is nothing heard.
                    if !some.is_empty() {
                        last_heard = Instant::now();
                    } else if last_heard.elapsed() >= SILENT {
                        stalled = true;
                        break;
                    }
                    kept.extend_from_slice(&some);
                }
                Some(Sound::Gone(_)) => {
                    pulled_out = open;
                    break;
                }
            }
            while kept.len() - read >= SLICE {
                let loud = pcm::rms(&floats(&kept[read..read + SLICE]));
                read += SLICE;
                loudest = loudest.max(loud);
                gate.feed(loud, read as f64 / pcm::RATE as f64);
                level(loud);
                // The slice under way as it was told to stop is the last, though it was told while this one waited for it.
                if gate.is_done() || stopped_at.is_some() || asked.stopped() {
                    break 'listening;
                }
            }
        }
        source.shut();
        if asked.gone() {
            return Listened::Gone;
        }
        if !open {
            // Let go of before the microphone was open; else there is none, or it never opened.
            return Listened::Nothing(if stopped_at.is_some() { NOTHING_SAID } else { NO_MICROPHONE });
        }
        // Half a command could be another one: a message cut off is still worth its words.
        if pulled_out && (command || loudest < speech_gate::FLOOR)
            || stalled && command && loudest >= speech_gate::FLOOR
        {
            return Listened::Nothing(PULLED_OUT);
        }
        if gate.state() == State::DoneNothing || loudest < speech_gate::FLOOR {
            return Listened::Nothing(if loudest < HEARD_NOTHING { NOTHING_AT_ALL } else { NOTHING_SAID });
        }
        Listened::Sound(kept)
    }

    /// `sound` written out, or why there is nothing in it.
    fn written(&self, ask: &Ask, sound: &[i16], asked: &Asked, transcribing: &mut dyn FnMut()) -> Heard {
        let whole = floats(sound);
        // A command's clip: the key's clicks cut off, and too little voice never handed to the transcriber, which invents words
        // for near-silence.
        let samples = if ask.command { command_clip::trim(&whole) } else { &whole };
        let voiced = if ask.command { command_clip::voiced(samples) } else { f64::MAX };
        if voiced < command_clip::VOICED_LEAST {
            return Heard::Failed(NOTHING_SAID.to_string());
        }
        transcribing();
        let clip = Clip { samples, hints: &ask.hints, command: ask.command };
        let any = ask.model == VoiceModel::Base;
        let file = match self.models.whole(ask.model) {
            Ok(file) => file,
            Err(why) => return Heard::Failed(why),
        };
        let written = match self.transcriber.write_out(&file, any, clip, asked) {
            Ok(written) => written,
            Err(why) => return Heard::Failed(format!("The speech model failed: {why}")),
        };
        let text = if ask.command { command_clip::unrepeat(&written) } else { written };
        let nothing = if ask.command {
            command_clip::is_nothing(&text) || command_clip::echoes(&text, &ask.hints, voiced, &duel_speech::WORDS)
        } else {
            hints::is_nothing(&text)
        };
        if nothing { Heard::Failed(NOTHING_SAID.to_string()) } else { Heard::Final(text) }
    }
}

fn floats(sound: &[i16]) -> Vec<f32> {
    sound.iter().map(|s| f32::from(*s) / 32_768.0).collect()
}

impl Voice for DeskVoice {
    fn can_listen(&self) -> bool {
        self.microphones.any()
    }

    fn uses_models(&self) -> bool {
        true
    }

    fn needs_model(&self, model: VoiceModel) -> bool {
        self.models.needs(model)
    }

    fn download(&self, model: VoiceModel, goes_on: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        self.models.download(model, goes_on)
    }

    fn listen(&self, ask: &Ask, mut turn: Turn, hears: &mut dyn FnMut(Heard)) {
        turn.wait();
        let asked = turn.asked().clone();
        let mut tell = |heard| {
            if !asked.gone() {
                hears(heard);
            }
        };
        let listened = self.listened(ask.command, &asked, &mut |level| tell(Heard::Level(level)));
        turn.shut();
        match listened {
            Listened::Gone => {}
            Listened::Nothing(why) => tell(Heard::Failed(why.to_string())),
            Listened::Sound(sound) => {
                let written = self.written(ask, &sound, &asked, &mut || tell(Heard::Transcribing));
                tell(written);
            }
        }
    }

    /// Half a second of silence is written out once, so the model's own buffers are made too.
    fn prewarm(&self, model: VoiceModel) {
        if self.needs_model(model) {
            return;
        }
        let silence = vec![0.0; pcm::RATE / 2];
        let clip = Clip { samples: &silence, hints: "", command: true };
        let any = model == VoiceModel::Base;
        let _ =
            self.models.whole(model).and_then(|file| self.transcriber.write_out(&file, any, clip, &Asked::default()));
    }

    fn writes_seminars(&self) -> bool {
        true
    }

    fn segments(&self, model: VoiceModel, samples: &[f32], hints: &str, language: &str) -> Result<Vec<Raw>, String> {
        let file = self.models.whole(model)?;
        let clip = Clip { samples, hints, command: false };
        self.transcriber.segments(&file, model == VoiceModel::Base, clip, language, &Asked::default())
    }

    fn can_speak(&self) -> bool {
        self.aloud.can_speak()
    }

    fn speak(&self, text: &str, rate: f32, wanted: &dyn Fn() -> bool) {
        self.aloud.speak(text, rate, wanted);
    }

    fn stop_speaking(&self) {
        self.aloud.stop();
    }

    fn close(&self) {
        self.aloud.close();
    }
}
