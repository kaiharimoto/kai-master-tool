//! `core/ydk/FileNames.kt`: a person's words made a name a file may have, on every system.
//!
//! Parity lane: `file-names`.

/// `MOST_BYTES`: the most of a name, in bytes.
const MOST_BYTES: usize = 180;
/// `ENDING`: the longest ending kept whole, in UTF-16 units.
const ENDING: usize = 12;
const REFUSED: &str = "\\/:*?\"<>|";
const ENDS: [char; 2] = [' ', '.'];

fn clean(words: &str) -> String {
    words.chars().map(|c| if REFUSED.contains(c) || c.is_control() { ' ' } else { c }).collect()
}

/// `FileNames.safe`: `name` with a space for each character a file's name may not have, no space or dot at its ends, and no
/// longer than 180 bytes: cut before its ending (`.ydkx`), never inside a character. One with nothing left is `deck`.
#[must_use]
pub fn safe(name: &str) -> String {
    let dot = name.rfind('.').filter(|dot| name[*dot..].encode_utf16().count() <= ENDING).unwrap_or(name.len());
    let ending = clean(&name[dot..]);
    let ending = ending.trim_end_matches(ENDS);
    let own = clean(&name[..dot]);
    let own = fit(own.trim_matches(ENDS), MOST_BYTES - ending.len()).trim_end_matches(ENDS);
    format!("{}{ending}", if own.is_empty() { "deck" } else { own })
}

/// As much of `text` as `bytes` hold, by whole characters.
fn fit(text: &str, bytes: usize) -> &str {
    let mut end = text.len().min(bytes);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
