//! `core/duel/lounge/LoungeWords.kt`: what people in the Lounge call themselves, their rooms and their decks, and what they
//! say: one plain line each.
//!
//! Parity lanes: `lounge-rules`, `lounge-wire`.

use crate::kotlin;

/// `TABLE`: who the table's own lines in a room are said by: nobody may be called it.
pub const TABLE: &str = "The table";

/// `UNSEEN`: signs nobody sees: those that turn the text after them round, the blanks of no width, and the letters that show
/// nothing.
const fn unseen(c: char) -> bool {
    matches!(
        c,
        '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{202a}'..='\u{202e}' | '\u{2060}' | '\u{2066}'..='\u{2069}'
            | '\u{feff}' | '\u{ad}' | '\u{115f}' | '\u{1160}' | '\u{3164}' | '\u{ffa0}' | '\u{2800}'
    )
}

/// `JOINS`: what only joins its neighbours, as in a picture made of several: kept between words, and no words by itself.
const fn joins(c: char) -> bool {
    matches!(c, '\u{200c}' | '\u{200d}' | '\u{fe0e}' | '\u{fe0f}')
}

/// `plain(raw)`: `raw` as one line, what nobody sees taken out and its blanks run together; empty when nothing of it can be
/// seen.
#[must_use]
pub fn plain(raw: &str) -> String {
    let (mut out, mut space) = (String::with_capacity(raw.len()), false);
    for c in raw.chars().filter(|c| !unseen(*c)) {
        // Rust's controls are the ones the JVM counts, U+0000 to U+001F and U+007F to U+009F.
        if kotlin::is_whitespace_char(c) || c.is_control() {
            space = !out.is_empty();
            continue;
        }
        if std::mem::take(&mut space) {
            out.push(' ');
        }
        out.push(c);
    }
    if out.chars().all(|c| c == ' ' || joins(c)) { String::new() } else { out }
}
