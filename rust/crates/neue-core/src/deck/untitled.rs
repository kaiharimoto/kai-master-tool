//! What a deck is called that nobody has named: one word wherever it is read, and in a file's name the one it always had.
//!
//! Rust's own: Kotlin wrote "Untitled Deck", "Untitled deck" and "Untitled", by page.

use crate::kotlin;

/// What it is called.
pub const UNTITLED: &str = "Untitled deck";
/// What it was called where decks are kept, and is still in a file's name.
const BEFORE: &str = "Untitled Deck";

/// `name`, or what a deck with none is called.
#[must_use]
pub fn or_untitled(name: &str) -> &str {
    if kotlin::is_blank(name) { UNTITLED } else { name }
}

/// What a deck brought in under `name` is called: its name, and for one that left with none, by a file or a code, [`UNTITLED`].
#[must_use]
pub fn brought(name: &str) -> &str {
    if name == BEFORE { UNTITLED } else { name }
}

/// `name`, a deck's or one made of it, as a file is called by it: one that nobody gave begins as it always did.
#[must_use]
pub fn in_a_file(name: &str) -> String {
    match name.strip_prefix(UNTITLED) {
        Some(rest) if rest.is_empty() || rest.starts_with(' ') => format!("{BEFORE}{rest}"),
        _ => name.to_string(),
    }
}
