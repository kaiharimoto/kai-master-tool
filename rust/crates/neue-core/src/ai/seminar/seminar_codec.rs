//! `core/ai/seminar/SeminarCodec.kt`: a seminar's file, read forgivingly, so an older build reads a newer one.
//!
//! Parity lane: `seminars`.

use super::seminar::Seminar;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};

/// `SeminarCodec.json`.
const JSON: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: true,
    explicit_nulls: false,
    coerce_input_values: true,
    ..Config::DEFAULT
};

/// `SeminarCodec.write(s)`.
///
/// # Errors
///
/// None that a seminar can hold: it has no floats.
pub fn write(s: &Seminar) -> Result<String, Failure> {
    kotlinx::encode(s, &JSON)
}

/// `SeminarCodec.read(text)`: a seminar, or none when the text is not one or it has no id.
#[must_use]
pub fn read(text: Option<&str>) -> Option<Seminar> {
    kotlinx::decode::<Seminar>(text?, &JSON).ok().filter(|s| !kotlin::is_blank(&s.id))
}
