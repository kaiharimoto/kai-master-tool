//! Neue (Rust preview) on Android (`docs/rust/R5.md`): the builder the desktop preview draws ([`neue_host`]), hosted by
//! `GameActivity`, drawn with Skia on OpenGL ES, touched through `DeskTouch`, typed into through `GameTextInput`, and
//! kept in the app's own folder behind the data wall's Android rules. Its APK (`apk/`) has a preview identity of its own
//! and a debug key; it reads nothing of the Kotlin APK's.
//!
//! - [`keys`]: a hardware keyboard's keys by the shortcut table's names.
//! - [`text`]: an input method's spans, counted in UTF-16, found in the search's text.
//! - [`imports`]: what the builder makes of a document opened and the codes read (R5.2).
//! - [`frames`]: the functions of a crash's frames named as the app's own (R5.3).
//! - [`lean`]: a phone's sensors made into how a card shown alone leans (R5.3).
//! - [`panics`]: a panic written as the crash journal reads a crash, and what a debug build's walk can provoke.
//! - `shell`, `gl`, `log`, `asks`, `handed`, `crashes`, `fetch` and `platform` are Android's alone: the activity's events,
//!   GLES and Skia, the device's log, what the builder asks of the Java layer, what Android hands the app from outside, the
//!   crash reporter's Rust half, the network's threads, and every door only FFI opens, in that one file.

pub mod frames;
pub mod imports;
pub mod keys;
pub mod lean;
pub mod panics;
pub mod text;

#[cfg(target_os = "android")]
mod asks;
#[cfg(target_os = "android")]
mod crashes;
#[cfg(target_os = "android")]
mod fetch;

#[cfg(target_os = "android")]
mod gl;
#[cfg(target_os = "android")]
mod handed;
#[cfg(target_os = "android")]
mod log;
#[cfg(target_os = "android")]
mod platform;
#[cfg(target_os = "android")]
mod shell;
