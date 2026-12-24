//! `core/look/material`: Material's ground (`docs/neue-ui/MATERIAL.md`), a coloured pixel matrix between Light and Dark.
//! [`tile`] writes its pixels from its settings, its clock, its pointer, what is held and whether a dialog recedes it;
//! [`cadence`] is its time, and [`field`] the slow noise under it, and [`tables`] the constants and the arithmetic of the page it was designed on.
//!
//! Kotlin takes its sines, exponentials and powers from fdlibm (`StrictMath`), to match a browser's bit for bit; this takes
//! the platform's, which may differ in a double's last bit. Every one of them is narrowed to a float, rounded to a
//! sixteenth of a pixel or looked up in a table before a pixel is made of it, and the `material-ground` lane holds the
//! pixels.
//!
//! Parity lanes: `material-ground`, `material-time`.

#![allow(
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "the design page's own letters, as Kotlin keeps them"
)]

pub mod cadence;
mod field;
pub mod tables;
pub mod tile;
