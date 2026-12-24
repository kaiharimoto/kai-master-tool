//! What a take of a presentation is recorded with (`docs/present/RECORDING.md`): what happened is written down while the person
//! presents, and the video is drawn afterwards.
//!
//! - [`frames`] is the camera's pictures, each at its moment on the take's clock;
//! - [`sound`] is what the microphone heard, written and read back by the video's frames.
//!
//! Both are files Kotlin's app writes and reads too, so a take made by either is a take to the other.

pub mod frames;
pub mod sound;
