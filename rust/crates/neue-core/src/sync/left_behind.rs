//! What a deck deleted on another device left here (B1828): an older app took the deck alone, or the deck and the few files it knew of. Nothing shows
//! the rest and nothing took it away. It goes once the deck has been gone for thirty days, as a deck can come back by a sync until then.
//!
//! Only the deletion that this device agreed with the others says that there was a deck, and when it went: a file whose deck is not known is
//! left alone.

use super::sync::Version;
use super::synced_deck;
use crate::kotlinx::Map;

/// How long a deck has been gone, and each file of it has lain as it is, before the file goes.
pub const AFTER_MS: i64 = 30 * 24 * 3_600_000;

/// Whether what last happened `at` is long enough ago at `now`. What a clock says of a day to come is not.
#[must_use]
pub fn long_ago(at: i64, now: i64) -> bool {
    at > 0 && now.checked_sub(at).is_some_and(|since| since >= AFTER_MS)
}

/// The decks that are deleted in `agreed` long enough ago, by their ids.
#[must_use]
pub fn decks(agreed: &Map<String, Version>, now: i64) -> Vec<&str> {
    let gone = agreed.0.iter().filter(|(_, version)| version.deleted && long_ago(version.at, now));
    gone.filter_map(|(path, _)| synced_deck::id_of(path)).collect()
}

/// Whether the file at `path` in the data folder is one that Ai made of a deck. Its guide, the marks on it and what Ai was told of the deck
/// may hold a person's own words, and stay.
#[must_use]
pub fn is_ais(path: &str) -> bool {
    path.starts_with("ai/") && !["ai/guides/", "ai/decks/"].iter().any(|folder| path.starts_with(folder))
}
