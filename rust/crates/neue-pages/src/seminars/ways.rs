//! What a seminar needs of this computer that the pages do not reach themselves: a microphone, a voice model that writes sound
//! out, the clock and the log. The app hands them over ([`super::opened_by`]); without them nothing is recorded.

use neue_core::ai::seminar::seminar_listening::Raw;

/// `LiveMic`: a microphone open, its samples 16-bit and at its own rate. Dropped, it is closed.
pub trait Microphone: Send {
    /// Samples a second.
    fn rate(&self) -> i32;

    /// How many channels they come in, one after another.
    fn channels(&self) -> i32;

    /// What it heard since the last time, waited for a moment at most; nothing yet is an empty block, and none that it has
    /// stopped.
    fn hear(&mut self) -> Option<Vec<i16>>;
}

/// Whether sound can be written out here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ear {
    /// It can.
    Ready,
    /// Once the voice model is downloaded.
    NeedsModel,
    /// It cannot (`SeminarSpeech.canTranscribe`).
    None,
}

/// What the app hands over.
pub trait Ways: Send + Sync + 'static {
    /// `Capture.openMic(name)`: the microphone called `name`, else the system's own; none when there is none.
    fn microphone(&self, name: Option<&str>) -> Option<Box<dyn Microphone>>;

    /// `Mic.owner`: whether someone else listens now (Ai's voice, the duel's push-to-talk), who goes before a seminar being
    /// written out.
    fn taken(&self) -> bool;

    /// Whether `model` writes sound out here.
    fn ear(&self, model: &str) -> Ear;

    /// `SeminarSpeech.segments`: what is said in some sound at 16 kHz, told `hints` and the language ("" the model's guess).
    ///
    /// # Errors
    ///
    /// Why it could not be read.
    fn segments(&self, model: &str, sound: &[f32], hints: &str, language: &str) -> Result<Vec<Raw>, String>;

    /// `DiagnosticLog.event`.
    fn event(&self, words: &str);

    /// The time, in milliseconds.
    fn now(&self) -> i64;
}
