//! Present (`core/present`), a deck told on slides, without its window: the presentation and its file
//! ([`present_model`], [`present_codec`]), layouts, placeholders, themes and a chart's inks ([`slide_layouts`],
//! [`placeholders`], [`themes`], [`chart_inks`]), the deck's stage and the camera's zone ([`stage`]), playing it
//! ([`play`]), editing it ([`edit`]), the slides made from the app's data ([`modules`]), Ai's hands on it ([`ai`]), a
//! take of it ([`record`]), and a deck profile made from the saved list and the guide ([`profile_plan`], [`guide_profile`],
//! [`editorial_slides`]).
//!
//! Every number is Kotlin's: a `Float` is an `f32`, each operation in the width Kotlin does it in.
//!
//! Parity lanes: `present-codec`, `present-themes`, `present-layouts`, `present-stage`, `present-show`, `present-edits`,
//! `present-shapes`, `present-text`, `present-modules`, `present-writer`, `present-report`, `profile-plan`, `profile-slides`,
//! `profile-guide`, `profile-review`, `take-log` and `take-media`.

// A box's x, y, w and h, a turn's cosine and sine, and a slide, an element and a run beside them: Kotlin's own names.
#![allow(clippy::many_single_char_names)]

pub mod ai;
pub mod chart_inks;
pub mod class;
pub mod edit;
pub mod editorial_slides;
pub mod guide_profile;
pub mod modules;
pub mod picture_detail;
pub mod placeholders;
pub mod play;
pub mod present_codec;
pub mod present_model;
pub mod profile_brief;
pub mod profile_examples;
pub mod profile_plan;
pub mod profile_reasons;
pub mod profile_review;
pub mod record;
pub mod slide_layouts;
pub mod speaker_cues;
pub mod stage;
pub mod themes;

use crate::kotlin;
use crate::kotlinx::{Key, Map};

/// What Kotlin throws where a function of Present returns this instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thrown {
    /// `ArithmeticException`: a whole number divided by zero.
    Arithmetic,
    /// `ArrayIndexOutOfBoundsException`: a place outside an array.
    IndexOutOfBounds,
    /// `IllegalArgumentException`: a range upside down, or a value of the wrong kind.
    IllegalArgument,
    /// `SerializationException`: a value that does not read or write, with why.
    Serialization(String),
}

impl Thrown {
    /// The exception's simple name, as a lane records what Kotlin threw.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Thrown::Arithmetic => "ArithmeticException",
            Thrown::IndexOutOfBounds => "ArrayIndexOutOfBoundsException",
            Thrown::IllegalArgument => "IllegalArgumentException",
            Thrown::Serialization(_) => "SerializationException",
        }
    }
}

impl From<crate::kotlinx::Failure> for Thrown {
    fn from(failure: crate::kotlinx::Failure) -> Self {
        Thrown::Serialization(failure.what)
    }
}

/// `map[key]`.
pub(crate) fn get<'a, K: Key, V>(map: &'a Map<K, V>, key: &K) -> Option<&'a V> {
    map.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `map + (key to value)`: in the key's place when it is there, at the end when it is not.
pub(crate) fn put<K: Key, V>(map: &mut Map<K, V>, key: K, value: V) {
    match map.0.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => map.0.push((key, value)),
    }
}

/// A list's size as Kotlin's `Int`.
pub(crate) fn size(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// How many copies of a card a pile holds.
pub(crate) fn copies_of(pile: &[i32], id: i32) -> i32 {
    size(pile.iter().filter(|c| **c == id).count())
}

/// A position of a Kotlin list, a negative one past every list.
pub(crate) fn at(i: i32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

/// Whether two ids or words are the first of `list`: each value once, in the order first met (a `LinkedHashSet`).
pub(crate) fn distinct<T: PartialEq>(items: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out: Vec<T> = Vec::new();
    for item in items {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

/// `Long.toFloat()`: the nearest float, a tie to the even one, which reading the number's text gives.
pub(crate) fn long_to_float(x: i64) -> f32 {
    x.to_string().parse().unwrap_or(0.0)
}

/// `Long.toInt()`: the low 32 bits.
pub(crate) fn low_int(x: i64) -> i32 {
    u32::try_from(x.cast_unsigned() & 0xffff_ffff).unwrap_or_default().cast_signed()
}

/// `Float.roundToInt()`. Kotlin throws on a NaN; nothing Present rounds can be one, since every element's place is made
/// sane as it is read, so a NaN is 0 here.
pub(crate) fn round(x: f32) -> i32 {
    crate::input::round_to_int(x).unwrap_or(0)
}

/// `Double.roundToInt()`, a NaN 0 (Kotlin throws: a module's input that holds one is refused before it is rounded).
pub(crate) fn round_double(x: f64) -> i32 {
    let whole = kotlin::round_to_long(x);
    i32::try_from(whole).unwrap_or(if whole < 0 { i32::MIN } else { i32::MAX })
}

/// `text.ifBlank { null }`.
pub(crate) fn not_blank(text: &str) -> Option<&str> {
    (!kotlin::is_blank(text)).then_some(text)
}
