//! What Neue hears and sounds (`neue/platform/Voice.kt`, `Mic.kt`, `Speaker.kt`), behind one seam: [`Voice`] writes speech out
//! and reads words aloud, [`mic::Mic`] says who may listen, and [`speaker::Speaker`] plays what the app makes in code. A page
//! calls these and knows no device.
//!
//! - **Nothing listens but while somebody holds the microphone** ([`mic::Turn`]): the sound comes from a device opened for that
//!   turn and shut with it.
//! - **No sound is kept and none is sent.** What was heard is in memory until it is written out, on this computer, and is gone.
//! - **Every wait looks up.** What waits on a device, on a transcription or on a voice asks some hundred times a second whether
//!   it is still wanted, so a stop is answered within a tenth of a second whatever the device does.
//!
//! A desk's voice is [`desk::DeskVoice`], and a phone's is the system's own ([`recognised::SystemVoice`]). The machine's devices
//! are `neue-devices`, which only the apps bring in.

pub mod aloud;
pub mod desk;
pub mod mic;
pub mod models;
pub mod recognised;
pub mod source;
pub mod speaker;
pub mod waits;

use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::ai::voice::voice_model::VoiceModel;

use mic::Turn;

/// `Heard`: what the microphone heard, as it goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    /// The system's ordinary recogniser listens from now on, which may send what is said to its maker. Never told of one that works
    /// on the device.
    Ordinary,
    /// How loud it is, 0 to 1.
    Level(f32),
    /// The words so far, where the system hears them live.
    Partial(String),
    /// The microphone is shut, and what was said is being written out.
    Transcribing,
    /// The words.
    Final(String),
    /// Why there are none.
    Failed(String),
}

/// What is said when nothing was.
pub const NOTHING_SAID: &str = "Nothing was said.";

/// What is listened for (`listen(model, hints, command)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// The speech model, where the system writes speech out with one.
    pub model: VoiceModel,
    /// The words likely to be said, which the transcriber is primed with.
    pub hints: String,
    /// A command, the duel's push-to-talk: it ends when it is stopped, a key let go, never at a pause, and is written out for
    /// speed.
    pub command: bool,
}

/// `Voice`: speaking to the app and hearing it. Each of these but the questions takes as long as it takes, and is called away
/// from the window's thread.
pub trait Voice: Send + Sync {
    /// Whether there is a way to listen here at all.
    fn can_listen(&self) -> bool;

    /// Whether speech is written out with a model of the app's own, downloaded, rather than by the system.
    fn uses_models(&self) -> bool;

    /// Whether listening needs `model` downloaded first, and it is not there yet.
    fn needs_model(&self, model: VoiceModel) -> bool;

    /// `model` downloaded and checked. `goes_on` is told the bytes so far, and answers whether to go on.
    ///
    /// # Errors
    ///
    /// Why it is not there now, in words.
    fn download(&self, model: VoiceModel, goes_on: &mut dyn FnMut(u64) -> bool) -> Result<(), String>;

    /// Listens for as long as `turn` lasts or until the person stops speaking, telling `hears` as it goes. The last thing told
    /// is [`Heard::Final`] or [`Heard::Failed`]; a turn let go of, or taken by another, is told nothing more at all.
    fn listen(&self, ask: &Ask, turn: Turn, hears: &mut dyn FnMut(Heard));

    /// The speech model made ready before it is first needed; nothing where there is none to load.
    fn prewarm(&self, model: VoiceModel);

    /// Whether a seminar's sound can be written out here, which only a model of the app's own does (`SeminarSpeech.canTranscribe`).
    fn writes_seminars(&self) -> bool {
        false
    }

    /// `SeminarSpeech.segments(model, samples, hints, language)`: a window of a seminar's sound at 16 kHz, at most 30 s, written
    /// out with each segment's times. `language` is a code, or blank for the model's own guess.
    ///
    /// # Errors
    ///
    /// Why it was not, in words.
    fn segments(&self, _: VoiceModel, _: &[f32], _hints: &str, _language: &str) -> Result<Vec<Raw>, String> {
        Err("There is no speech model here".to_string())
    }

    /// Whether words can be read aloud here.
    fn can_speak(&self) -> bool;

    /// `text` read aloud at `rate`, 1 the voice's own pace. It returns when it is done or stopped, or soon after `wanted` says
    /// no; whatever was being read stops first.
    fn speak(&self, text: &str, rate: f32, wanted: &dyn Fn() -> bool);

    /// Whatever is being read stops, at once.
    fn stop_speaking(&self);

    /// The app ends: what is read stops, and nothing more is read.
    fn close(&self);
}
