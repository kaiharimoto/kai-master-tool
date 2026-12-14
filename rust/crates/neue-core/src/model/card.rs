//! `core/model/Card.kt`: a card and its passcode.

use crate::kotlin;

/// `CardId`: a Konami passcode, the number a `.ydk` file holds. An alternate artwork has its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CardId(pub i32);

impl CardId {
    /// `CardId.parseOrNull`: a line of a `.ydk` as a passcode, or none. Trimmed the JVM's way, then every UTF-16 unit
    /// a decimal digit of any script, then read as an `Int`: `１２` is passcode 12, `2147483648` is none.
    #[must_use]
    pub fn parse_or_null(raw: &str) -> Option<Self> {
        let text = kotlin::trim(raw);
        if text.is_empty() || !text.encode_utf16().all(kotlin::is_digit) {
            return None;
        }
        kotlin::to_int_or_null(text).map(Self)
    }
}
