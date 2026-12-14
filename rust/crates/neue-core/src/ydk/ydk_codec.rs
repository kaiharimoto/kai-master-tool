//! `core/ydk/YdkCodec.kt`: `.ydk` and `.ydkx` files.
//!
//! Read permissively, as decks come from many editors: `#` or `!` before a section's name, in any case and any order,
//! or no section at all; line ends of either kind, a byte-order mark, a line that is no card reported and skipped.
//! Written in `YGOPro`'s order, `#main`, `#extra`, `!side`, then the `#ydkx-extended` payload on one line: kotlinx's
//! tree, kept whole ([`crate::json`]), so a key this app does not own passes through.

use crate::json::{self, Element, EncodingError, Object};
use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::Deck;

const EXTENDED_MARKER: &str = "ydkx-extended";

/// `YdkDocument`: a deck file read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct YdkDocument {
    /// The cards.
    pub deck: Deck,
    /// The `#created by` line's words.
    pub created_by: Option<String>,
    /// The `#ydkx-extended` payload, whole.
    pub extended: Option<Object>,
}

impl YdkDocument {
    /// Whether it carries a payload: a `.ydkx`.
    #[must_use]
    pub fn is_ydkx(&self) -> bool {
        self.extended.is_some()
    }
}

/// `YdkParseResult`: the document and what was skipped, in words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct YdkParseResult {
    /// The document.
    pub document: YdkDocument,
    /// A sentence for each line that was no card, and for a payload that could not be read.
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy)]
enum Section {
    Main,
    Extra,
    Side,
}

/// The first `count` UTF-16 units of `text`, as Kotlin's `take`; half of a pair at the end is written `?`, as the
/// JVM writes it to a file.
fn take_units(text: &str, count: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(count).collect();
    char::decode_utf16(units).map(|c| c.unwrap_or('?')).collect()
}

/// `YdkCodec.parse`.
#[must_use]
pub fn parse(text: &str) -> YdkParseResult {
    let mut warnings = Vec::new();
    let mut deck = Deck::default();
    let mut created_by = None;
    let mut extended = None;
    let mut current = Section::Main;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines: Vec<&str> = kotlin::split(text, '\n').collect();
    let mut index = 0;
    while let Some(raw) = lines.get(index) {
        let line = kotlin::trim(raw);
        index += 1;
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix('#').or_else(|| line.strip_prefix('!')) {
            let words = kotlin::trim(rest);
            let marker = words.to_lowercase();
            match marker.as_str() {
                "main" => current = Section::Main,
                "extra" => current = Section::Extra,
                "side" => current = Section::Side,
                EXTENDED_MARKER => {
                    // Everything after the marker is one JSON document.
                    let payload = lines.get(index..).unwrap_or_default().join("\n");
                    extended = extended_payload(kotlin::trim(&payload), &mut warnings);
                    index = lines.len();
                }
                _ if marker.starts_with("created by") => {
                    let author = words.strip_prefix("created by").unwrap_or(words);
                    let author = kotlin::trim(author);
                    created_by = (!author.is_empty()).then(|| author.to_string());
                }
                // Any other line after a `#` or a `!` is a comment.
                _ => {}
            }
            continue;
        }
        match CardId::parse_or_null(line) {
            Some(id) => match current {
                Section::Main => deck.main.push(id),
                Section::Extra => deck.extra.push(id),
                Section::Side => deck.side.push(id),
            },
            None => warnings.push(format!("Skipped unrecognised line: \"{}\"", take_units(line, 60))),
        }
    }
    YdkParseResult { document: YdkDocument { deck, created_by, extended }, warnings }
}

/// The payload as an object, or none: an empty payload is none and says nothing, and one that is not a JSON object
/// is dropped with a warning.
fn extended_payload(payload: &str, warnings: &mut Vec<String>) -> Option<Object> {
    if payload.is_empty() {
        return None;
    }
    if let Ok(Element::Object(object)) = json::parse(payload) {
        Some(object)
    } else {
        warnings.push("The #ydkx-extended block could not be read and was dropped.".to_string());
        None
    }
}

/// `YdkCodec.write`: `#created by` when there is a maker that is not blank, the three sections, then the payload on
/// one line. A payload kotlinx cannot write (a number that is not finite) is the error Kotlin throws.
pub fn write(deck: &Deck, created_by: Option<&str>, extended: Option<&Object>) -> Result<String, EncodingError> {
    let mut out = String::new();
    if let Some(maker) = created_by.filter(|maker| !kotlin::is_blank(maker)) {
        out.push_str("#created by ");
        out.push_str(maker);
        out.push('\n');
    }
    for (marker, ids) in [("#main\n", &deck.main), ("#extra\n", &deck.extra), ("!side\n", &deck.side)] {
        out.push_str(marker);
        for id in ids {
            out.push_str(&id.0.to_string());
            out.push('\n');
        }
    }
    if let Some(extended) = extended {
        out.push('#');
        out.push_str(EXTENDED_MARKER);
        out.push('\n');
        out.push_str(&json::write(&Element::Object(extended.clone()))?);
        out.push('\n');
    }
    Ok(out)
}

/// `YdkCodec.write(document)`: the document as it was read, its payload included.
pub fn write_document(document: &YdkDocument) -> Result<String, EncodingError> {
    write(&document.deck, document.created_by.as_deref(), document.extended.as_ref())
}
