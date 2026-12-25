//! `core/deck/GroupMarks.kt`: two letters a group, `EN`, `ST`, `EX`, `NE`, `BR`, `HA`, distinct within a deck, so
//! which group a piece is can be read and not guessed from its colour.
//!
//! Kotlin cuts a name by UTF-16 unit, and so does this: a word's first unit may be half of an emoji, and two marks
//! that differ only in such halves are two marks. A mark is handed out as text with each half pair as U+FFFD, the
//! one place a Rust string cannot follow Kotlin's; which marks are taken is decided on Kotlin's units.
//!
//! One initial has 36 marks of two characters. Past them the counter goes on, `G10`, `G11`, so the search for a free one
//! ends whatever number of groups a deck has.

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

/// The first `n` signs of `units`, an emoji's two halves one sign (B45).
fn signs(units: &[u16], n: usize) -> &[u16] {
    let mut end = 0;
    for _ in 0..n {
        end += match units.get(end..).unwrap_or_default() {
            [0xD800..=0xDBFF, 0xDC00..=0xDFFF, ..] => 2,
            [] => 0,
            _ => 1,
        };
    }
    &units[..end]
}

/// `mark` in UTF-16 units: two words give their initials, one word its first two signs, none `G`.
fn mark_units(name: &str) -> Vec<u16> {
    let units: Vec<u16> = name.encode_utf16().collect();
    let separators: Vec<u16> = SEPARATORS.iter().map(|c| u16::try_from(u32::from(*c)).unwrap_or_default()).collect();
    let words: Vec<&[u16]> = units
        .split(|unit| separators.contains(unit))
        .filter(|word| !word.iter().all(|unit| kotlin::is_whitespace(*unit)))
        .collect();
    match words.as_slice() {
        [] => vec![NO_WORD],
        [first, second, ..] => uppercase(&[signs(first, 1), signs(second, 1)].concat()),
        [only] => uppercase(signs(only, 2)),
    }
}

/// The last character of `n` in base 36, upper case.
fn suffix(n: usize) -> u16 {
    let digit = u32::try_from(n % 36).unwrap_or_default();
    let c = char::from_digit(digit, 36).unwrap_or('0').to_ascii_uppercase();
    u16::try_from(u32::from(c)).unwrap_or_default()
}

/// `candidates(name, index).first { it !in taken }`: the mark itself, then its initial with each later letter of the
/// name, then its first unit with a counter from the group's place plus one, and past those the same with a number.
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
    let initial = signs(&base, 1);
    for n in (index + 1..).take(usize::try_from(SUFFIXES).unwrap_or(36)) {
        let candidate = [initial, &[suffix(n)]].concat();
        if !taken.contains(&candidate) {
            return candidate;
        }
    }
    let numbered = |n: usize| initial.iter().copied().chain(n.to_string().encode_utf16()).collect::<Vec<u16>>();
    // Of one more than are taken, one is free.
    (10..=10 + taken.len()).map(numbered).find(|mark| !taken.contains(mark)).unwrap_or(base)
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
