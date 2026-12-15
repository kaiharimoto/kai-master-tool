//! `core/search/TextMatching.kt`, its normalising half: names as the pool, its search and the banlists match them.
//!
//! Card names are full of punctuation players do not type ("Ash Blossom & Joyous Spring", "D/D/D Wave King"), so a
//! name is matched as its lower-case letters and digits, one space between words. Unit by unit, as Kotlin reads a
//! `String`: a character past U+FFFF is two units that are neither letters nor digits, so it is a space; and the
//! letters are JDK 21's ([`kotlin::is_letter_or_digit`]), not Rust's newer Unicode.

use crate::kotlin;

/// `TextMatching.normalize`: lower case, and every run of what is not a letter or a digit one space; no space at
/// either end.
#[must_use]
pub fn normalize(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_was_space = true;
    for unit in input.encode_utf16() {
        let lowered = kotlin::lowercase_char(unit);
        match char::from_u32(u32::from(lowered)) {
            Some(c) if kotlin::is_letter_or_digit(lowered) => {
                out.push(c);
                last_was_space = false;
            }
            _ if !last_was_space => {
                out.push(' ');
                last_was_space = true;
            }
            _ => {}
        }
    }
    // Kotlin trims; only the one space after the last word can be there to trim.
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// `TextMatching.tokenize`: the words of [`normalize`].
#[must_use]
pub fn tokenize(input: &str) -> Vec<String> {
    kotlin::split(&normalize(input), ' ').filter(|word| !word.is_empty()).map(String::from).collect()
}
