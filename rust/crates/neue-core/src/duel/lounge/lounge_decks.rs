//! `core/duel/lounge/LoungeDecks.kt`: a member's decks, kept on kai's computer: what was uploaded, pasted or edited, read
//! once into a deck and kept as `.ydk` text with its name.
//!
//! Parity lane: `lounge-wire`.

use std::sync::LazyLock;

use super::lounge_wire::DeckInfo;
use crate::ai::take;
use crate::duel::net::duel_host;
use crate::json::EncodingError;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx_class;
use crate::model::deck::Deck;
use crate::ydk::{deck_exports, ydk_codec};

/// `MAX_DECKS`: the most one member keeps.
pub const MAX_DECKS: usize = 40;
/// `MAX_TEXT`: the longest text one deck may be.
pub const MAX_TEXT: usize = 64 * 1024;

const YDKE: &str = "ydke://";

kotlinx_class! {
    /// `LoungeDecks.Kept`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Kept {
        /// `name`.
        "name" => pub name: String,
        /// `text`.
        "text" => pub text: String,
        /// `library`: the library deck kai brought it from.
        "library" => pub library: Option<String> = None,
    }
}

/// `LoungeDecks.read(text)`: a `.ydk`, a `.ydkx` or a `ydke://` code as a deck, or none.
#[must_use]
pub fn read(text: &str) -> Option<Deck> {
    let t = kotlin::trim(text);
    if t.is_empty() || kotlin::length(t) > MAX_TEXT {
        return None;
    }
    if t.starts_with(YDKE) {
        return deck_exports::ydke_decode(t);
    }
    let deck = ydk_codec::parse(t).document.deck;
    (!deck.main.is_empty() || !deck.extra.is_empty() || !deck.side.is_empty()).then_some(deck)
}

/// `LoungeDecks.tooLarge(deck)`.
#[must_use]
pub fn too_large(deck: &Deck) -> Option<String> {
    duel_host::too_large(deck.main.len(), deck.extra.len(), deck.side.len())
}

/// `LoungeDecks.text(original, deck)`: the text kept: a payload as it came, a code written as `.ydk`.
///
/// # Errors
///
/// None that a deck with no payload has.
pub fn text(original: &str, deck: &Deck) -> Result<String, EncodingError> {
    let t = kotlin::trim(original);
    if t.starts_with(YDKE) { ydk_codec::write(deck, None, None) } else { Ok(format!("{t}\n")) }
}

/// `LoungeDecks.info(id, name, deck, issues)`.
#[must_use]
pub fn info(id: &str, name: &str, deck: &Deck, issues: &[String]) -> DeckInfo {
    let size = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    DeckInfo {
        id: id.to_string(),
        name: name.to_string(),
        main: size(deck.main.len()),
        extra: size(deck.extra.len()),
        side: size(deck.side.len()),
        legal: issues.is_empty(),
        issues: issues.to_vec(),
    }
}

/// White space run together, as `replace(Regex("\\s+"), " ")` makes it.
pub(crate) fn single_spaced(text: &str) -> String {
    static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s+", false));
    SPACES.split(text).join(" ")
}

/// `LoungeDecks.name(raw)`: never empty, never long.
#[must_use]
pub fn name(raw: &str) -> String {
    let name = take(&single_spaced(kotlin::trim(raw)), 60);
    if name.is_empty() { "Untitled deck".to_string() } else { name }
}
