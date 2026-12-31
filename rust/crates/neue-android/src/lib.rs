//! Neue (Rust preview) on Android (`docs/rust/R5.md`): the builder the desktop preview draws ([`neue_host`]), hosted by
//! `GameActivity`, drawn with Skia on OpenGL ES, touched through `DeskTouch`, typed into through `GameTextInput`, and
//! kept in the app's own folder behind the data wall's Android rules. Its APK (`apk/`) has a preview identity of its own
//! and a debug key; it reads nothing of the Kotlin APK's.
//!
//! - [`approvals`]: how the owner answered an approval's prompt, in words.
//! - [`awake`]: what keeps the app alive out of sight.
//! - [`buttons`]: a mouse's click, told twice, taken once, and its wheel.
//! - [`keys`]: a hardware keyboard's keys by the shortcut table's names.
//! - [`text`]: an input method's spans, counted in UTF-16, found in the search's text.
//! - [`lean`]: a phone's sensors made into how a card shown alone leans (R5.3).
//! - [`limits`]: how large a file may be that is handed to the app.
//! - [`named`]: what stands on the page by the names a walk calls it.
//! - [`voice`]: what the phone's recogniser and voice are asked, and what they tell (R7.12).
//! - [`spoken`]: what stands on Present's page called by its words, for the walk.
//! - [`takes`]: the phone's camera, microphone and encoder, which a take is made with (R7.7d).
//! - [`panics`]: what a debug build's walk can provoke.
//! - [`remote`]: this phone as a remote of the person's desk, joined to the window's settings.
//! - `remote_keys`: the phone's two keys for the remote, in Android's Keystore.
//! - [`short`]: what Android wants back when it is short of memory.
//! - [`turns`]: when the screen is asked to turn.
//! - [`work`]: Ai at work while the app is out of sight.
//! - [`whose`]: who asked for the file being chosen, kept while Android's picker stands over the app.
//! - `shell`, `gl`, `log`, `asks`, `handed`, `crashes`, `fetch`, `reader` and `platform` are Android's alone: the activity's events,
//!   GLES and Skia, the device's log, what the builder asks of the Java layer, what Android hands the app from outside, the
//!   crash reporter's Rust half, the network's threads, and every door only FFI opens, in that one file.

/// Whether Skia may draw curved paths by tessellating them on the GPU. Never: on the emulator Ai's face went that way alone and
/// none of it reached the screen, and on a surface of one sample a pixel the edges of a curve are steps. Without it a path is made
/// as the words and the cards are, and looks as the desk draws it (`tests/paths.rs`).
pub const TESSELLATES: bool = false;

/// Built with `--workspace` a release takes in what the tests ask of the data folder's rules, and would open nobody's data.
const _: () = assert!(
    !neue_profile::FOR_TESTS || cfg!(debug_assertions),
    "a release of the app is built by itself: -p neue-android"
);

pub mod approvals;
pub mod awake;
pub mod buttons;
pub mod keys;
pub mod lean;
pub mod limits;
pub mod named;
pub mod panics;
pub mod remote;
pub mod short;
pub mod spoken;
pub mod stops;
pub mod takes;
pub mod text;
pub mod turns;
pub mod typing;
pub mod voice;
pub mod whose;
pub mod work;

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
mod lent;
#[cfg(target_os = "android")]
mod log;
#[cfg(target_os = "android")]
mod platform;
#[cfg(target_os = "android")]
mod reader;
#[cfg(target_os = "android")]
pub mod remote_keys;
#[cfg(target_os = "android")]
mod shell;
#[cfg(target_os = "android")]
mod ways;
