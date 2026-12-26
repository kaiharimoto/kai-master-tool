//! Neue Master Tool's logic, ported from the Kotlin `:core` module.
//!
//! The Kotlin app is the reference: it ships, and what it does on an input is what this crate does on it. Each
//! module names the Kotlin declaration it ports and keeps that declaration's package as its path
//! (`core/ydk/Base45.kt` is [`ydk::base45`]), so the two can be read side by side.
//!
//! Nothing here is trusted because it reads well. Every ported function has a lane in `fixtures/parity/`: Kotlin's
//! answers on synthetic inputs, written by `ParityFixturesTest` in `app/core`, which the `neue-lanes` crate runs this
//! code against. A function is ported when its lane is green, and a lane is added in the same commit as its
//! function. `docs/rust/R0.md` has the way of working.
//!
//! Four rules hold for everything in this crate:
//!
//! - **No UI toolkit, no files, no network, no clock.** Like `:core`, it is values in and values out, which is what
//!   lets a lane hold it to Kotlin exactly.
//! - **Kotlin's text rules, not Rust's.** A Kotlin `String` is UTF-16 and the app was written against that: ported
//!   code calls [`kotlin`] for trimming, digits, order, length, splitting and parsing, never the std method of the
//!   same name.
//! - **Where Kotlin throws, this returns an error.** A panic is never the port of an exception: the caller decides.
//! - **No `as`.** A cast that cuts a character to sixteen bits or to a byte compiles, reads like Kotlin's `toChar`
//!   and answers wrongly past U+FFFF, where a lane asks only what its author thought of. `try_from` and `from` say
//!   which conversion is meant, and the lint below refuses the rest.

#![deny(clippy::as_conversions)]

pub mod ai;
pub mod audio;
pub mod background;
pub mod backup;
pub mod board;
pub mod cards;
pub mod companion;
pub mod crash;
pub mod data;
pub mod deck;
pub mod duel;
pub mod edition;
pub mod everywhere;
pub mod files;
pub mod hand;
pub mod input;
pub mod json;
pub mod kotlin;
pub mod kotlinx;
pub mod layout;
pub mod library;
pub mod look;
pub mod model;
pub mod motion;
pub mod offline;
pub mod operator;
#[cfg(test)]
mod own_time;
pub mod pdf;
pub mod perf;
pub mod prep;
pub mod present;
pub mod remote;
pub mod search;
pub mod settings;
pub mod sha1;
pub mod shootout;
pub mod siding;
pub mod site;
pub mod start;
pub mod stored;
pub mod sync;
pub mod update;
pub mod web;
pub mod world;
pub mod ydk;
