//! What a take of a presentation is recorded with (`docs/present/RECORDING.md`): what happened is written down while the person
//! presents, and the video is drawn afterwards.
//!
//! - [`store`] is where takes are kept, and [`capture`] what they are recorded with here;
//! - [`camera`] is the camera open, its newest picture and its file while a take records;
//! - [`program`] is `FFmpeg`, run beside the app and spoken to over pipes: it opens the cameras and writes the videos;
//! - [`microphone`] is the microphone open, its level, and its sound in step with the take's clock;
//! - [`phone`] is a phone's camera, microphone and encoder, which Java has;
//! - [`frames`] is the camera's pictures, each at its moment on the take's clock;
//! - [`listen`] is a course's video heard, for the voice model;
//! - [`sound`] is what the microphone heard, written and read back by the video's frames;
//! - [`video`] is a take's video being written, and the camera of a take read back for it.
//!
//! Both are files Kotlin's app writes and reads too, so a take made by either is a take to the other.

pub mod camera;
pub mod capture;
pub mod frames;
pub mod listen;
pub mod microphone;
pub mod phone;
pub mod program;
pub mod sound;
pub mod store;
pub mod video;
