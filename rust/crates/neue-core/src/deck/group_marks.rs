//! `core/deck/GroupMarks.kt`: two letters a group, `EN`, `ST`, `EX`, `NE`, `BR`, `HA`, distinct within a deck, so
//! which group a piece is can be read and not guessed from its colour.
//!
//! Kotlin cuts a name by UTF-16 unit, and so does this: a word's first unit may be half of an emoji, and two marks
//! that differ only in such halves are two marks. A mark is handed out as text with each half pair as U+FFFD, the
//! one place a Rust string cannot follow Kotlin's; which marks are taken is decided on Kotlin's units.
//!
//! When every candidate of a name is taken, Kotlin's counter never ends: its suffix has 36 values. That takes more
//! than 37 groups of one initial. Here the counter stops after all 36 and the name keeps its first candidate,
//! taken or not.

use super::deck_groups::DeckGroup;
use crate::kotlin;

/// `SEPARATORS`: what splits a name into words.
const SEPARATORS: [char; 8] = [' ', '-', '_', '/', '&', '+', '.', ','];

/// The mark for a group with no word in its name.
const NO_WORD: u16 = 0x47;

/// The counter's suffixes: one character each, `n.toString(36).uppercase().last()`.
const SUFFIXES: u32 = 36;

/// `Char.isLetter()`: a letter of any script, as JDK 21 knows them, one unit at a time.
fn is_letter(unit: u16) -> bool {
    kotlin::is_letter_or_digit(unit) && !kotlin::is_digit(unit)
}

/// `String.uppercase()`: `toUpperCase(Locale.ROOT)`, the full mapping. Each character's simple upper case from the
/// JDK's tables, except where Unicode's special casing writes more than one character (`ß` is `SS`); half a pair
/// stays itself.
fn uppercase(units: &[u16]) -> Vec<u16> {
    let mut out = Vec::new();
    for decoded in char::decode_utf16(units.iter().copied()) {
        match decoded {
            Ok(c) => {
                let special = c.to_uppercase();
                let mut buffer = [0_u16; 2];
                if special.len() > 1 {
                    for upper in special {
                        out.extend_from_slice(upper.encode_utf16(&mut buffer));
                    }
                } else {
                    let upper = char::from_u32(kotlin::uppercase_code_point(u32::from(c))).unwrap_or(c);
                    out.extend_from_slice(upper.encode_utf16(&mut buffer));
                }
            }
            Err(half) => out.push(half.unpaired_surrogate()),
        }
    }
    out
}

/// `mark` in UTF-16 units: two words give their initials, one word its first two units, none `G`.
fn mark_units(name: &str) -> Vec<u16> {
    let units: Vec<u16> = name.encode_utf16().collect();
    let separators: Vec<u16> = SEPARATORS.iter().map(|c| u16::try_from(u32::from(*c)).unwrap_or_default()).collect();
    let words: Vec<&[u16]> = units
        .split(|unit| separators.contains(unit))
        .filter(|word| !word.iter().all(|unit| kotlin::is_whitespace(*unit)))
        .collect();
    match words.as_slice() {
        [] => vec![NO_WORD],
        [first, second, ..] => uppercase(&[first[0], second[0]]),
        [only] if only.len() == 1 => uppercase(only),
        [only] => uppercase(&only[..2]),
    }
}

/// The last character of `n` in base 36, upper case.
fn suffix(n: usize) -> u16 {
    let digit = u32::try_from(n % 36).unwrap_or_default();
    let c = char::from_digit(digit, 36).unwrap_or('0').to_ascii_uppercase();
    u16::try_from(u32::from(c)).unwrap_or_default()
}

/// `candidates(name, index).first { it !in taken }`: the mark itself, then its initial with each later letter of the
/// name, then its first unit with a counter from the group's place plus one.
fn first_free(name: &str, index: usize, taken: &[Vec<u16>]) -> Vec<u16> {
    let base = mark_units(name);
    if !taken.contains(&base) {
        return base;
    }
    let letters: Vec<u16> = name.encode_utf16().filter(|unit| is_letter(*unit)).collect();
    if letters.len() > 2 {
        let initial = kotlin::uppercase_char(letters[0]);
        for letter in &letters[2..] {
            let candidate = vec![initial, kotlin::uppercase_char(*letter)];
            if !taken.contains(&candidate) {
                return candidate;
            }
        }
    }
    let initial = base[0];
    for n in (index + 1..).take(usize::try_from(SUFFIXES).unwrap_or(36)) {
        let candidate = vec![initial, suffix(n)];
        if !taken.contains(&candidate) {
            return candidate;
        }
    }
    // The initial has no more to give: a counter alone, two characters wide while it can be (B8).
    let mut n = 0_usize;
    loop {
        let candidate = counted(n);
        if !taken.contains(&candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// `n` in base 36, upper case, two characters wide at least.
fn counted(mut n: usize) -> Vec<u16> {
    let mut out = Vec::new();
    while n > 0 || out.len() < 2 {
        out.insert(0, suffix(n));
        n /= 36;
    }
    out
}

/// `mark`: one group's mark, before collisions are resolved. `Non-engine` is `NE`, `Starter` is `ST`.
#[must_use]
pub fn mark(name: &str) -> String {
    String::from_utf16_lossy(&mark_units(name))
}

/// `marksFor`: marks for `(id, name)` entries, distinct within the list, by id in the order first given. An id given
/// twice keeps its first place and its last mark, as a `LinkedHashMap` does.
#[must_use]
pub fn marks_for(entries: &[(String, String)]) -> Vec<(String, String)> {
    let mut taken: Vec<Vec<u16>> = Vec::new();
    let mut marks: Vec<(String, String)> = Vec::new();
    for (index, (id, name)) in entries.iter().enumerate() {
        let unique = first_free(name, index, &taken);
        let shown = String::from_utf16_lossy(&unique);
        taken.push(unique);
        match marks.iter_mut().find(|(seen, _)| seen == id) {
            Some((_, kept)) => *kept = shown,
            None => marks.push((id.clone(), shown)),
        }
    }
    marks
}

/// `marks`: the groups' marks, by id.
#[must_use]
pub fn marks(groups: &[DeckGroup]) -> Vec<(String, String)> {
    let entries: Vec<(String, String)> = groups.iter().map(|g| (g.id.clone(), g.name.clone())).collect();
    marks_for(&entries)
}
