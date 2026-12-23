//! `core/ai/seminar`: the person teaching a deck by doing it, written down on one clock (R6.4b): what is kept
//! ([`seminar`], [`seminar_codec`]), what was done as it happens ([`seminar_log`], [`seminar_recorder`],
//! [`seminar_duel_watch`]), the sound and what was said ([`resample_16k`], [`seminar_listening`], and Rust's own [`seminar_heard`]), one the app closed on
//! ([`seminar_recovery`]), and the timeline as Ai reads and searches it ([`seminar_timeline`], [`seminar_search`]).
//!
//! The microphone, the speech model and the files are `:neue`'s.
//!
//! Parity lane: `seminars`.

pub mod resample_16k;
#[allow(clippy::module_inception)]
pub mod seminar;
pub mod seminar_codec;
pub mod seminar_duel_watch;
pub mod seminar_heard;
pub mod seminar_listening;
pub mod seminar_log;
pub mod seminar_recorder;
pub mod seminar_recovery;
pub mod seminar_search;
pub mod seminar_timeline;
