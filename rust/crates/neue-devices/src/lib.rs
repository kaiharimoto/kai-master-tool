//! The machine's own sound, behind `neue-sound`'s seam: its microphone and its speaker ([`sound`]), and Whisper, which writes
//! speech out on a desk ([`whisper`]). A phone has a recogniser of its own (`neue-android`).

pub mod sound;
#[cfg(not(target_os = "android"))]
pub mod whisper;
