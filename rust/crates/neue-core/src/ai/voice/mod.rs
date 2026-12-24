//! `core/ai/voice/Voice.kt`: talking to Ai and to the duel, the arithmetic of it. Sound as numbers ([`pcm`]), when someone has
//! stopped speaking ([`speech_gate`]), a command's clip made fit to write out ([`command_clip`], [`command_tuning`]), the
//! words a transcriber is primed with ([`hints`]), what of a reply is said aloud ([`spoken`]) and the speech models
//! ([`voice_model`]). The devices are `neue-sound`'s.

pub mod command_clip;
pub mod command_tuning;
pub mod hints;
pub mod pcm;
pub mod speech_gate;
pub mod spoken;
pub mod voice_model;
