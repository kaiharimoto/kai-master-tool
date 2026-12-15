//! Each stored document read and written as the app reads and writes it: with its own settings for kotlinx, what it
//! falls back to when it does not read, and `sanitised()` where the app applies it.
//!
//! A document that does not read is answered with its defaults, as Kotlin answers it, and [`Read::readable`] says so:
//! the preview never saves over such a document (the app would, with its defaults).

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::stored::generated::{NeuePreferences, PoolRecord, PrepDoc, UiPreferences, WebLibrary};

/// `NeuePreferences.KEY`.
pub const NEUE_UI: &str = "neue.ui";
/// `WebLibrary.KEY`.
pub const WEBS: &str = "neue.webs";
/// `PrepDoc.KEY`.
pub const PREP: &str = "neue.prep";
/// `PoolRecord.KEY`.
pub const POOL: &str = "card.pool";
/// `PreferencesRepository.KEY`: the classic tablet's settings, of which Neue reads and writes the format played and
/// whether search reads the cards' text.
pub const CLASSIC_UI: &str = "deckbuilder.ui";

/// `PreferencesRepository`'s settings: `ignoreUnknownKeys`, `encodeDefaults`.
const PREFERENCES: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `PrepCodec`'s settings: forgiving, and every default written.
const PREP_CODEC: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    encode_defaults: true,
    ..Config::DEFAULT
};

/// `CardRepository.recordJson`: unknown keys ignored, defaults left out.
const RECORD: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// A document as read: its value, and whether the stored text read at all.
#[derive(Debug, Clone, PartialEq)]
pub struct Read<T> {
    /// The document, or its defaults when the text did not read.
    pub value: T,
    /// Whether the text read; a document that did not is never saved over.
    pub readable: bool,
}

fn read_or<T: kotlinx::Typed>(stored: Option<&str>, config: &Config, empty: fn() -> T) -> Read<T> {
    match stored {
        None => Read { value: empty(), readable: true },
        Some(text) => match kotlinx::decode::<T>(text, config) {
            Ok(value) => Read { value, readable: true },
            Err(_) => Read { value: empty(), readable: false },
        },
    }
}

/// `NeuePreferences.DEFAULT`.
#[must_use]
pub fn default_preferences() -> NeuePreferences {
    kotlinx::constant("{}")
}

/// `loadNeue`: the settings, sanitised; their defaults when there are none, or when they do not read.
#[must_use]
pub fn neue_ui(stored: Option<&str>) -> Read<NeuePreferences> {
    let read = read_or(stored, &PREFERENCES, default_preferences);
    Read { value: read.value.sanitised(), readable: read.readable }
}

/// `saveNeue`'s text: the settings sanitised, every default written.
///
/// # Errors
///
/// A float that is not finite, which `sanitised()` leaves only where the app keeps one.
pub fn neue_ui_text(preferences: &NeuePreferences) -> Result<String, Failure> {
    kotlinx::encode(&preferences.clone().sanitised(), &PREFERENCES)
}

/// `loadWebs`: the library of webs; an empty one when there is none, or when it does not read.
#[must_use]
pub fn webs(stored: Option<&str>) -> Read<WebLibrary> {
    read_or(stored, &PREFERENCES, || kotlinx::constant("{}"))
}

/// `saveWebs`' text.
///
/// # Errors
///
/// A float that is not finite.
pub fn webs_text(library: &WebLibrary) -> Result<String, Failure> {
    kotlinx::encode(library, &PREFERENCES)
}

/// `PrepCodec.decode`: Prep's document; an empty one for blank text or text that does not read.
#[must_use]
pub fn prep(stored: Option<&str>) -> Read<PrepDoc> {
    match stored {
        Some(text) if !kotlin::is_blank(text) => read_or(Some(text), &PREP_CODEC, || kotlinx::constant("{}")),
        _ => Read { value: kotlinx::constant("{}"), readable: true },
    }
}

/// `PrepCodec.encode`.
///
/// # Errors
///
/// A float that is not finite.
pub fn prep_text(doc: &PrepDoc) -> Result<String, Failure> {
    kotlinx::encode(doc, &PREP_CODEC)
}

/// `CardRepository.record`: what was written down about the pool when it was fetched; none when nothing was, or it
/// does not read.
#[must_use]
pub fn pool_record(stored: Option<&str>) -> Option<PoolRecord> {
    kotlinx::decode(stored?, &RECORD).ok()
}

/// `CardRepository.keep`'s text: defaults left out.
///
/// # Errors
///
/// A float that is not finite.
pub fn pool_record_text(record: &PoolRecord) -> Result<String, Failure> {
    kotlinx::encode(record, &RECORD)
}

/// `load`: the classic settings; their defaults when there are none, or when they do not read. They are read whole, so
/// a document fails where Kotlin's does, but not sanitised: Neue uses only [`UiPreferences::format`] and
/// [`UiPreferences::search_effects`], which `sanitised()` leaves as they are, and the rest is the tablet's old play
/// stage, which the preview never draws.
#[must_use]
pub fn classic_ui(stored: Option<&str>) -> Read<UiPreferences> {
    read_or(stored, &PREFERENCES, || kotlinx::constant("{}"))
}
