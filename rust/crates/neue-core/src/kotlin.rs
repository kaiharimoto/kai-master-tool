//! Kotlin's and the JVM's rules for text, where they are not Rust's.
//!
//! The Kotlin app is the behavioural reference, and it was written against these rules: a `String` is UTF-16, so its
//! length and its order count 16-bit units; `trim` strips the JVM's whitespace; a digit is any Unicode decimal digit;
//! `toInt` reads those digits too. Rust's `str::trim`, `char::is_whitespace`, `char::is_numeric`, `str::len`,
//! `Ord for str` and `str::parse::<i32>` each answer differently on some input, and the difference is silent.
//!
//! Ported code calls the functions here. `rust/clippy.toml` refuses the std methods that have a twin in this module,
//! and the `kotlin-chars`, `kotlin-strings` and `kotlin-int-parse` lanes hold every function to the JVM's answers:
//! the character tables over all 65,536 units, not a sample.
//!
//! The reference runtime is JDK 21, whose tables are Unicode 15.0. Android answers from its own ICU, which can
//! differ on characters newer than the device; the Rust port has one table everywhere.

use std::cmp::Ordering;
use std::fmt;

/// The digit zero of every run of decimal digits (Unicode `Nd`) in the Basic Multilingual Plane. Each run is ten
/// units long, zero to nine in order. A decimal digit beyond U+FFFF is two UTF-16 units, neither of them a digit,
/// so the JVM's `Char` functions never see one.
const DIGIT_ZEROS: [u16; 37] = [
    0x0030, 0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66, 0x0ce6, 0x0d66, 0x0de6,
    0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40,
    0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0, 0xa9f0, 0xaa50, 0xabf0, 0xff10,
];

/// `Char.isWhitespace()`: on the JVM, `Character.isWhitespace(c) || Character.isSpaceChar(c)`.
///
/// Not `char::is_whitespace`: the JVM counts the four separators U+001C to U+001F and does not count U+0085.
#[must_use]
pub const fn is_whitespace(unit: u16) -> bool {
    matches!(
        unit,
        0x0009..=0x000d
            | 0x001c..=0x0020
            | 0x00a0
            | 0x1680
            | 0x2000..=0x200a
            | 0x2028
            | 0x2029
            | 0x202f
            | 0x205f
            | 0x3000
    )
}

/// [`is_whitespace`] for a `char`: nothing beyond U+FFFF is whitespace to Kotlin, whose `Char` is one UTF-16 unit.
#[must_use]
pub fn is_whitespace_char(c: char) -> bool {
    u16::try_from(u32::from(c)).is_ok_and(is_whitespace)
}

/// `Char.digitToIntOrNull()` and `Character.digit(c, 10)`: the value of a decimal digit of any script.
#[must_use]
pub fn digit(unit: u16) -> Option<u32> {
    let run = DIGIT_ZEROS.partition_point(|zero| *zero <= unit);
    let zero = *DIGIT_ZEROS.get(run.checked_sub(1)?)?;
    let value = u32::from(unit - zero);
    (value <= 9).then_some(value)
}

/// `Char.isDigit()`: a decimal digit of any script. Not `char::is_numeric`, which also counts fractions, Roman
/// numerals and superscripts.
#[must_use]
pub fn is_digit(unit: u16) -> bool {
    digit(unit).is_some()
}

/// `String.length`: UTF-16 units. An emoji is two.
#[must_use]
pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `String.trim()`: without the JVM's whitespace at either end.
#[must_use]
pub fn trim(text: &str) -> &str {
    text.trim_matches(is_whitespace_char)
}

/// `String.trimStart()`.
#[must_use]
pub fn trim_start(text: &str) -> &str {
    text.trim_start_matches(is_whitespace_char)
}

/// `String.trimEnd()`.
#[must_use]
pub fn trim_end(text: &str) -> &str {
    text.trim_end_matches(is_whitespace_char)
}

/// `String.isBlank()`: empty, or the JVM's whitespace throughout.
#[must_use]
pub fn is_blank(text: &str) -> bool {
    text.chars().all(is_whitespace_char)
}

/// `String.compareTo(other)`: the order of the UTF-16 units.
///
/// Not `str::cmp`, which orders by code point: U+E000 sorts after an emoji in Kotlin (0xE000 is above the emoji's
/// first unit, 0xD83D) and before it in Rust.
#[must_use]
pub fn compare(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

/// `String.split(Char)`: the parts between each `delimiter`, the empty ones kept, at the ends too.
///
/// Rust's own `split` on a `char` answers the same, and `split_terminator` and `split_whitespace` read as well and
/// do not. Ported code splits here, so that there is one way and the lane holds it.
pub fn split(text: &str, delimiter: char) -> impl Iterator<Item = &str> {
    text.split(delimiter)
}

/// `NumberFormatException`: what Kotlin throws where [`to_int`] returns this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumberFormatError;

impl fmt::Display for NumberFormatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the text is not a whole number an Int holds")
    }
}

impl std::error::Error for NumberFormatError {}

/// `String.toInt()`: `Integer.parseInt`, as the JDK writes it.
///
/// An optional `+` or `-`, then one or more decimal digits of any script ([`digit`]); no spaces, no separators.
/// Out of an `Int`'s range is an error, as it is an exception in Kotlin, and so is a sign alone.
pub fn to_int(text: &str) -> Result<i32, NumberFormatError> {
    let mut units = text.encode_utf16().peekable();
    let first = *units.peek().ok_or(NumberFormatError)?;
    let mut negative = false;
    // The JDK takes anything below '0' as a possible sign, and then only '+' and '-' as one.
    if first < u16::from(b'0') {
        match first {
            0x002d => negative = true,
            0x002b => {}
            _ => return Err(NumberFormatError),
        }
        units.next();
        if units.peek().is_none() {
            return Err(NumberFormatError);
        }
    }
    // Counted downward, as the JDK does, so that the least Int is reached without overflow.
    let limit = if negative { i64::from(i32::MIN) } else { -i64::from(i32::MAX) };
    let mut result: i64 = 0;
    for unit in units {
        let value = digit(unit).ok_or(NumberFormatError)?;
        result = result * 10 - i64::from(value);
        if result < limit {
            return Err(NumberFormatError);
        }
    }
    i32::try_from(if negative { result } else { -result }).map_err(|_| NumberFormatError)
}

/// `String.toIntOrNull()`: [`to_int`], with `None` where it is an error.
#[must_use]
pub fn to_int_or_null(text: &str) -> Option<i32> {
    to_int(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digit_runs_are_in_order_and_apart() {
        assert!(
            DIGIT_ZEROS.windows(2).all(|pair| pair[0] + 9 < pair[1]),
            "the search in `digit` needs sorted, separate runs"
        );
        assert!(DIGIT_ZEROS.iter().all(|zero| zero.checked_add(9).is_some()));
    }

    #[test]
    fn digits_of_other_scripts_have_their_values() {
        assert_eq!(digit(u16::from(b'7')), Some(7));
        assert_eq!(digit(0x0663), Some(3), "Arabic-Indic three");
        assert_eq!(digit(0xff19), Some(9), "fullwidth nine");
        assert_eq!(digit(0x00b2), None, "superscript two is not a decimal digit");
        assert_eq!(digit(0x2167), None, "nor is a Roman numeral");
        assert_eq!(digit(0x002f), None);
        assert_eq!(digit(0x003a), None);
        assert_eq!(digit(0), None);
        assert_eq!(digit(0xffff), None);
    }

    #[test]
    fn whitespace_is_the_jvms_and_not_rusts() {
        assert!(is_whitespace(0x001c) && !'\u{1c}'.is_ascii_whitespace());
        assert!(!is_whitespace(0x0085), "NEL is whitespace to Rust and not to the JVM");
        assert!(is_whitespace(0x00a0) && is_whitespace(0x3000));
        assert!(!is_whitespace(0x200b) && !is_whitespace(0xfeff) && !is_whitespace(0x180e));
        assert_eq!(trim("\u{1c} a \u{a0}"), "a");
        assert_eq!(trim("\u{85}a\u{85}"), "\u{85}a\u{85}");
        assert!(is_blank("") && is_blank(" \t\u{2003}") && !is_blank("\u{85}"));
    }

    #[test]
    fn length_and_order_count_utf16_units() {
        assert_eq!(length("a\u{1f600}b"), 4);
        assert_eq!("a\u{1f600}b".len(), 6);
        assert_eq!(compare("\u{e000}", "\u{1f600}"), Ordering::Greater);
        assert_eq!("\u{e000}".cmp("\u{1f600}"), Ordering::Less, "which is why str's own order is not used");
        assert_eq!(compare("a", "ab"), Ordering::Less);
        assert_eq!(compare("", ""), Ordering::Equal);
    }

    #[test]
    fn to_int_is_parse_int() {
        assert_eq!(to_int("0"), Ok(0));
        assert_eq!(to_int("-0"), Ok(0));
        assert_eq!(to_int("+17"), Ok(17));
        assert_eq!(to_int("2147483647"), Ok(i32::MAX));
        assert_eq!(to_int("-2147483648"), Ok(i32::MIN));
        assert_eq!(to_int("2147483648"), Err(NumberFormatError));
        assert_eq!(to_int("-2147483649"), Err(NumberFormatError));
        assert_eq!(to_int("0000000000000000000000000000000000000012"), Ok(12));
        assert_eq!(to_int("99999999999999999999999999999999999999"), Err(NumberFormatError));
        assert_eq!(to_int("\u{0661}\u{0662}"), Ok(12));
        for refused in ["", "+", "-", " 1", "1 ", "1_0", "--1", "1.0", "0x1", "\u{1d7ce}"] {
            assert_eq!(to_int(refused), Err(NumberFormatError), "{refused:?}");
            assert_eq!(to_int_or_null(refused), None);
        }
    }
}
