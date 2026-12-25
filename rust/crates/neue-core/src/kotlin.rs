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

mod categories;
pub(crate) mod floats;
pub mod hypot;
pub mod java_hash_map;
pub mod random;
pub(crate) mod regex;
mod tables;
mod upper_special;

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

/// The unit as one of the first 128, where no table need be asked.
fn ascii(unit: u16) -> Option<u8> {
    u8::try_from(unit).ok().filter(u8::is_ascii)
}

/// `Char.isLetterOrDigit()`: a letter or a decimal digit of any script, as JDK 21 knows them. Not
/// `char::is_alphanumeric`, whose Unicode is newer and which also counts numerals that are not digits (`Ⅻ`).
#[must_use]
pub fn is_letter_or_digit(unit: u16) -> bool {
    // A search reads every card's text a letter at a time, and nearly all of them are these.
    if let Some(ascii) = ascii(unit) {
        return ascii.is_ascii_alphanumeric();
    }
    let after = tables::LETTER_OR_DIGIT.partition_point(|(first, _)| *first <= unit);
    after.checked_sub(1).and_then(|i| tables::LETTER_OR_DIGIT.get(i)).is_some_and(|(_, last)| unit <= *last)
}

/// Whether a code point is in one of `table`'s ranges.
fn in_ranges(table: &[(u32, u32)], code_point: u32) -> bool {
    let after = table.partition_point(|(first, _)| *first <= code_point);
    after.checked_sub(1).and_then(|i| table.get(i)).is_some_and(|(_, last)| code_point <= *last)
}

/// Whether regex's `\p{L}` takes a code point: a letter as JDK 21 knows them, past U+FFFF too.
#[must_use]
pub fn is_letter_code_point(code_point: u32) -> bool {
    in_ranges(&categories::LETTERS, code_point)
}

/// Whether regex's `\p{N}` takes a code point: a decimal digit, a letter number or another number, as JDK 21 knows
/// them, past U+FFFF too.
#[must_use]
pub fn is_number_code_point(code_point: u32) -> bool {
    in_ranges(&categories::NUMBERS, code_point)
}

/// `String.uppercase()`: `toUpperCase(Locale.ROOT)`, each character's full upper case (a sharp s is `SS`), past
/// U+FFFF too.
#[must_use]
pub fn uppercase(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let cp = u32::from(c);
        match upper_special::UPPER_SPECIAL.binary_search_by_key(&cp, |(from, _)| *from) {
            Ok(at) => out.push_str(upper_special::UPPER_SPECIAL[at].1),
            Err(_) => out.push(char::from_u32(uppercase_code_point(cp)).unwrap_or(c)),
        }
    }
    out
}

/// What `table` maps `unit` to: itself when it is not there.
fn mapped(table: &[(u16, u16)], unit: u16) -> u16 {
    table.binary_search_by_key(&unit, |(from, _)| *from).ok().and_then(|i| table.get(i)).map_or(unit, |(_, to)| *to)
}

/// `Char.lowercaseChar()`: `Character.toLowerCase(char)`, the simple one-unit mapping. A unit whose full lower case is
/// longer keeps a one-unit answer (`İ` is `i`); half of a pair keeps itself.
#[must_use]
pub fn lowercase_char(unit: u16) -> u16 {
    if let Some(ascii) = ascii(unit) {
        return u16::from(ascii.to_ascii_lowercase());
    }
    mapped(&tables::LOWER, unit)
}

/// `Char.uppercaseChar()`: `Character.toUpperCase(char)`, the simple one-unit mapping (`ß` stays itself).
#[must_use]
pub fn uppercase_char(unit: u16) -> u16 {
    mapped(&tables::UPPER, unit)
}

/// What a table of code points maps `code_point` to: itself when it is not there.
fn mapped_wide(table: &[(u32, u32)], code_point: u32) -> u32 {
    table
        .binary_search_by_key(&code_point, |(from, _)| *from)
        .ok()
        .and_then(|i| table.get(i))
        .map_or(code_point, |(_, to)| *to)
}

/// `Character.toLowerCase(int)`: a code point's simple lower case, past U+FFFF too.
#[must_use]
pub fn lowercase_code_point(code_point: u32) -> u32 {
    match u16::try_from(code_point) {
        Ok(unit) => u32::from(lowercase_char(unit)),
        Err(_) => mapped_wide(&tables::LOWER_WIDE, code_point),
    }
}

/// `Character.toUpperCase(int)`: a code point's simple upper case, past U+FFFF too.
#[must_use]
pub fn uppercase_code_point(code_point: u32) -> u32 {
    match u16::try_from(code_point) {
        Ok(unit) => u32::from(uppercase_char(unit)),
        Err(_) => mapped_wide(&tables::UPPER_WIDE, code_point),
    }
}

/// `String.lowercase()`: `toLowerCase(Locale.ROOT)`, the full mapping. Each character's simple lower case, except
/// that `İ` is `i` and a combining dot above, and a capital sigma that ends a word is the final `ς`.
///
/// The JDK finds a word's end with its word break iterator. This reads a word as letters, digits and marks joined by
/// `_`, `.`, `'`, `:`, `·`, `’` and a soft hyphen, which is the iterator's answer on every case the
/// `kotlin-strings` lane asks; a sigma beside rarer punctuation may differ.
#[must_use]
pub fn lowercase(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    for (at, c) in chars.iter().enumerate() {
        match *c {
            '\u{130}' => out.push_str("i\u{307}"),
            '\u{3a3}' => out.push(if final_sigma(&chars, at) { '\u{3c2}' } else { '\u{3c3}' }),
            c => out.push(char::from_u32(lowercase_code_point(u32::from(c))).unwrap_or(c)),
        }
    }
    out
}

/// Whether `c` has a case, as the JDK's special casing asks: it changes in one case or the other, or is one of the
/// modifier letters and numerals Unicode calls lower or upper case without a mapping.
fn cased(c: char) -> bool {
    let code = u32::from(c);
    lowercase_code_point(code) != code
        || uppercase_code_point(code) != code
        || matches!(code, 0x02b0..=0x02b8 | 0x02c0..=0x02c1 | 0x02e0..=0x02e4 | 0x0345 | 0x037a | 0x1d2c..=0x1d61)
        || matches!(code, 0x2160..=0x217f | 0x24b6..=0x24e9)
}

/// Whether `c` belongs to a word, for the final sigma.
fn joins_word(c: char) -> bool {
    let letter = match u16::try_from(u32::from(c)) {
        Ok(unit) => is_letter_or_digit(unit),
        Err(_) => c.is_alphanumeric(),
    };
    letter
        || is_non_spacing_mark(u32::from(c))
        || matches!(c, '_' | '.' | '\'' | ':' | '\u{b7}' | '\u{2019}' | '\u{ad}')
}

/// Whether the capital sigma at `at` ends its word: a letter with a case before it in the word, and none after.
fn final_sigma(chars: &[char], at: usize) -> bool {
    let boundary = |i: usize| match (i.checked_sub(1).and_then(|b| chars.get(b)), chars.get(i)) {
        (Some(before), Some(after)) => !joins_word(*before) || !joins_word(*after),
        _ => true,
    };
    let mut i = at;
    while !boundary(i) {
        let Some(before) = i.checked_sub(1).and_then(|b| chars.get(b)) else { break };
        if cased(*before) {
            let mut j = at + 1;
            while !boundary(j) {
                if chars.get(j).is_some_and(|c| cased(*c)) {
                    return false;
                }
                j += 1;
            }
            return true;
        }
        i -= 1;
    }
    false
}

/// `Character.getType(codePoint) == Character.NON_SPACING_MARK`: what a regex's word boundary looks through.
#[must_use]
pub fn is_non_spacing_mark(code_point: u32) -> bool {
    let after = tables::NON_SPACING_MARK.partition_point(|(first, _)| *first <= code_point);
    after.checked_sub(1).and_then(|i| tables::NON_SPACING_MARK.get(i)).is_some_and(|(_, last)| code_point <= *last)
}

/// `ByteArray.decodeToString()`: UTF-8, with one U+FFFD for each malformed run as Java's `String` counts them. It counts
/// as Rust's own reading does, but for half a surrogate pair written as three bytes, which Java takes as one run.
#[must_use]
pub fn decode_to_string(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    loop {
        match std::str::from_utf8(rest) {
            Ok(text) => {
                out.push_str(text);
                return out;
            }
            Err(e) => {
                let (whole, broken) = rest.split_at(e.valid_up_to());
                out.push_str(&String::from_utf8_lossy(whole));
                out.push('\u{FFFD}');
                let run = match broken {
                    [0xED, 0xA0..=0xBF, 0x80..=0xBF, ..] => 3,
                    [0xED, 0xA0..=0xBF, ..] => 2,
                    _ => e.error_len().unwrap_or(broken.len()),
                };
                rest = &broken[run..];
            }
        }
    }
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

/// `String.trimIndent()`: the lines (split as [`lines`] splits them) with their common indent taken off and a blank
/// first or last line dropped, joined with `\n`. The indent is counted over the lines that are not blank; a blank line
/// loses as much as it has of it. Whitespace is never past U+FFFF, so counting `char`s counts Kotlin's units.
#[must_use]
pub fn trim_indent(text: &str) -> String {
    let all = lines(text);
    let indent = |line: &str| line.chars().take_while(|c| is_whitespace_char(*c)).count();
    let common = all.iter().filter(|l| !is_blank(l)).map(|l| indent(l)).min().unwrap_or(0);
    let last = all.len() - 1;
    all.iter()
        .enumerate()
        .filter(|(i, l)| !((*i == 0 || *i == last) && is_blank(l)))
        .map(|(_, l)| l.chars().skip(common).collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

/// `String.trimMargin()`: each line cut to what follows its first `|` when nothing but white space stands before that, and
/// left as it is otherwise; a blank first or last line dropped; joined with `\n`.
#[must_use]
pub fn trim_margin(text: &str) -> String {
    let all = lines(text);
    let last = all.len() - 1;
    all.iter()
        .enumerate()
        .filter(|(at, line)| !((*at == 0 || *at == last) && is_blank(line)))
        .map(|(_, line)| trim_start(line).strip_prefix('|').unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `String.compareTo(other)`: the order of the UTF-16 units.
///
/// Not `str::cmp`, which orders by code point: U+E000 sorts after an emoji in Kotlin (0xE000 is above the emoji's
/// first unit, 0xD83D) and before it in Rust.
#[must_use]
pub fn compare(left: &str, right: &str) -> Ordering {
    // ASCII on both sides: a unit is a byte.
    if left.is_ascii() && right.is_ascii() {
        return left.as_bytes().cmp(right.as_bytes());
    }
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
    to_int_radix(text, 10)
}

/// `Character.digit(char, radix)`: a decimal digit of any script, or a Latin letter (ASCII or full-width) past nine,
/// worth less than `radix`.
fn digit_in(unit: u16, radix: u32) -> Option<u32> {
    let letter = |first: u16, last: u16| (first..=last).contains(&unit).then(|| u32::from(unit - first) + 10);
    let value = digit(unit)
        .or_else(|| letter(0x0041, 0x005a))
        .or_else(|| letter(0x0061, 0x007a))
        .or_else(|| letter(0xff21, 0xff3a))
        .or_else(|| letter(0xff41, 0xff5a))?;
    (value < radix).then_some(value)
}

/// `String.toInt(radix)`: [`to_int`] in another base, each digit read by `Character.digit`.
fn to_int_radix(text: &str, radix: u32) -> Result<i32, NumberFormatError> {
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
        let value = digit_in(unit, radix).ok_or(NumberFormatError)?;
        result = result * i64::from(radix) - i64::from(value);
        if result < limit {
            return Err(NumberFormatError);
        }
    }
    i32::try_from(if negative { result } else { -result }).map_err(|_| NumberFormatError)
}

/// `String.toIntOrNull(radix)`: [`to_int_radix`], with `None` where it is an error.
pub(crate) fn to_int_or_null_radix(text: &str, radix: u32) -> Option<i32> {
    to_int_radix(text, radix).ok()
}

/// `String.toLongOrNull(radix)`: an optional `+` or `-`, then digits of `radix` as [`digit_in`] reads them.
pub(crate) fn to_long_or_null_radix(text: &str, radix: u32) -> Option<i64> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (negative, digits) = match units.split_first()? {
        (0x002d, rest) => (true, rest),
        (0x002b, rest) => (false, rest),
        _ => (false, units.as_slice()),
    };
    if digits.is_empty() {
        return None;
    }
    // Counted downward, so that the least Long is reached without overflow.
    let mut value: i64 = 0;
    for unit in digits {
        value = value.checked_mul(i64::from(radix))?.checked_sub(i64::from(digit_in(*unit, radix)?))?;
    }
    if negative { Some(value) } else { value.checked_neg() }
}

/// `String.toIntOrNull()`: [`to_int`], with `None` where it is an error.
#[must_use]
pub fn to_int_or_null(text: &str) -> Option<i32> {
    to_int(text).ok()
}

/// `Char.equals(other, ignoreCase = true)`: the same unit, or the same in upper case, or the same lowered from upper.
pub(crate) fn unit_equals_ignore_case(a: u16, b: u16) -> bool {
    if a == b {
        return true;
    }
    let (a, b) = (uppercase_char(a), uppercase_char(b));
    a == b || lowercase_char(a) == lowercase_char(b)
}

/// `String.equals(other, ignoreCase = true)`: unit by unit, Java's way. `dıvıne` is `DIVINE`; `straße` is not `STRASSE`.
#[must_use]
pub fn equals_ignore_case(a: &str, b: &str) -> bool {
    // ASCII on both sides, as nearly every word is: the same answer without the units written out.
    if a.is_ascii() && b.is_ascii() {
        return a.eq_ignore_ascii_case(b);
    }
    let (a, b): (Vec<u16>, Vec<u16>) = (a.encode_utf16().collect(), b.encode_utf16().collect());
    a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| unit_equals_ignore_case(*x, *y))
}

/// `CharSequence.contains(other, ignoreCase = true)`: some run of `text`'s units equal to `part`'s, unit by unit.
#[must_use]
pub fn contains_ignore_case(text: &str, part: &str) -> bool {
    let (text, part): (Vec<u16>, Vec<u16>) = (text.encode_utf16().collect(), part.encode_utf16().collect());
    part.is_empty()
        || text.windows(part.len()).any(|run| run.iter().zip(&part).all(|(x, y)| unit_equals_ignore_case(*x, *y)))
}

/// `String.lines()`: split at `\r\n`, `\n` or `\r`, an empty line after a last line end included.
pub fn lines(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\n' => {
                out.push(text.get(start..i).unwrap_or_default());
                start = i + 1;
            }
            b'\r' => {
                out.push(text.get(start..i).unwrap_or_default());
                if bytes.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(text.get(start..).unwrap_or_default());
    out
}

/// The value of a whole number's digits of any script ([`digit`]), with an optional sign, as Kotlin's own
/// `toLongOrNull` and `toULongOrNull` read them: anything below `'0'` first is a sign or a refusal.
fn whole(text: &str, signed: bool) -> Option<(bool, u128)> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let (&first, _) = units.split_first()?;
    let mut negative = false;
    let mut start = 0;
    if first < u16::from(b'0') {
        if units.len() == 1 {
            return None;
        }
        match first {
            0x002d if signed => negative = true,
            0x002b => {}
            _ => return None,
        }
        start = 1;
    }
    let mut value: u128 = 0;
    for &unit in units.get(start..)? {
        value = value.checked_mul(10)?.checked_add(u128::from(digit(unit)?))?;
        // Past every Long and ULong: the answer is already none, and the sum must not grow without end.
        if value > u128::from(u64::MAX) + 1 {
            return None;
        }
    }
    Some((negative, value))
}

/// `String.toLongOrNull()`: an optional `+` or `-`, then decimal digits of any script.
#[must_use]
pub fn to_long_or_null(text: &str) -> Option<i64> {
    let (negative, value) = whole(text, true)?;
    let value = i128::try_from(value).ok()?;
    i64::try_from(if negative { -value } else { value }).ok()
}

/// `String.toULongOrNull()`: an optional `+`, then decimal digits of any script.
#[must_use]
pub fn to_ulong_or_null(text: &str) -> Option<u64> {
    let (_, value) = whole(text, false)?;
    u64::try_from(value).ok()
}

/// The decimal digit an ASCII byte is, and nothing else: Java's floating-point grammar is ASCII only.
fn ascii_digits(bytes: &[u8]) -> usize {
    bytes.iter().take_while(|b| b.is_ascii_digit()).count()
}

/// `String.toDoubleOrNull()` on the JVM: the text screened against `Double.valueOf`'s grammar, then read.
///
/// Characters up to U+0020 are ignored at either end; then an optional sign and `NaN`, `Infinity`, a decimal with an
/// optional exponent, or a hexadecimal with a binary exponent (`0x1.8p1`), each of the last two with an optional
/// `f`, `F`, `d` or `D`. Digits are ASCII only. The value is the nearest double, ties to even.
#[must_use]
pub fn to_double_or_null(text: &str) -> Option<f64> {
    let text = text.trim_matches(|c: char| c <= ' ');
    let (negative, body) = match text.as_bytes().first() {
        Some(b'-') => (true, text.get(1..)?),
        Some(b'+') => (false, text.get(1..)?),
        _ => (false, text),
    };
    let value = match body {
        // Java's NaN has no sign: "-NaN" reads as the one NaN, its sign bit clear.
        "NaN" => return Some(f64::NAN),
        "Infinity" => f64::INFINITY,
        _ => {
            let body = body.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(body);
            if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
                hexadecimal(hex)?
            } else {
                decimal(body)?
            }
        }
    };
    Some(if negative { -value } else { value })
}

/// `String.toFloatOrNull()`: [`to_double_or_null`]'s grammar, rounded once, to the nearest float, as Java's
/// `Float.parseFloat` rounds. A hexadecimal number goes through the double first, which differs only on a mantissa
/// longer than a double's.
#[must_use]
#[allow(clippy::as_conversions, clippy::cast_possible_truncation)]
pub fn to_float_or_null(text: &str) -> Option<f32> {
    let text = text.trim_matches(|c: char| c <= ' ');
    let (negative, body) = match text.as_bytes().first() {
        Some(b'-') => (true, text.get(1..)?),
        Some(b'+') => (false, text.get(1..)?),
        _ => (false, text),
    };
    let value = match body {
        // Java's NaN has no sign: "-NaN" reads as the one NaN, its sign bit clear.
        "NaN" => return Some(f32::NAN),
        "Infinity" => f32::INFINITY,
        _ => {
            let body = body.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(body);
            if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
                // The one narrowing in the crate: a double to the float nearest it.
                hexadecimal(hex)? as f32
            } else {
                decimal(body)?;
                body.parse().ok()?
            }
        }
    };
    Some(if negative { -value } else { value })
}

/// A decimal by Java's grammar: digits, a point, digits (one side at least), then `e` or `E`, a sign and digits.
fn decimal(body: &str) -> Option<f64> {
    let bytes = body.as_bytes();
    let whole = ascii_digits(bytes);
    let mut at = whole;
    let mut fraction = 0;
    if bytes.get(at) == Some(&b'.') {
        fraction = ascii_digits(bytes.get(at + 1..)?);
        at += 1 + fraction;
    }
    if whole + fraction == 0 {
        return None;
    }
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at += 1;
        if matches!(bytes.get(at), Some(b'+' | b'-')) {
            at += 1;
        }
        let digits = ascii_digits(bytes.get(at..)?);
        if digits == 0 {
            return None;
        }
        at += digits;
    }
    if at != bytes.len() {
        return None;
    }
    // Rust reads this grammar exactly and rounds to the nearest double, as Java does.
    body.parse().ok()
}

/// A hexadecimal floating-point number after its `0x`: hex digits with an optional point, then `p` or `P`, a sign and
/// decimal digits, which are required.
fn hexadecimal(body: &str) -> Option<f64> {
    let bytes = body.as_bytes();
    let hex = |slice: &[u8]| slice.iter().take_while(|b| b.is_ascii_hexdigit()).count();
    let whole = hex(bytes);
    let mut at = whole;
    let mut fraction = 0;
    if bytes.get(at) == Some(&b'.') {
        fraction = hex(bytes.get(at + 1..)?);
        at += 1 + fraction;
    }
    if whole + fraction == 0 || !matches!(bytes.get(at), Some(b'p' | b'P')) {
        return None;
    }
    at += 1;
    let mut negative = false;
    if let Some(sign @ (b'+' | b'-')) = bytes.get(at) {
        negative = *sign == b'-';
        at += 1;
    }
    let digits = ascii_digits(bytes.get(at..)?);
    if digits == 0 || at + digits != bytes.len() {
        return None;
    }
    // Saturated: an exponent this far out is infinity or zero whatever the digits are.
    let mut exponent: i64 = 0;
    for b in bytes.get(at..)? {
        exponent = (exponent * 10 + i64::from(b - b'0')).min(1 << 20);
    }
    if negative {
        exponent = -exponent;
    }
    let mantissa: Vec<u8> =
        bytes.get(..whole)?.iter().chain(bytes.get(whole + 1..whole + 1 + fraction).unwrap_or(&[])).copied().collect();
    let fraction = i64::try_from(fraction).ok()?;
    Some(scaled(&mantissa, exponent - 4 * fraction))
}

/// The nearest double to the hex digits `digits` as a whole number, times two to `power`; ties to even.
fn scaled(digits: &[u8], power: i64) -> f64 {
    let values: Vec<u64> = digits.iter().filter_map(|b| char::from(*b).to_digit(16)).map(u64::from).collect();
    let Some(first) = values.iter().position(|v| *v != 0) else {
        return 0.0;
    };
    // The first sixty-four significant bits, left-aligned, and whether any bit after them is set.
    let mut top: u64 = 0;
    let mut filled: i64 = 0;
    let mut sticky = false;
    let mut length: i64 = 0;
    for &value in values.get(first..).unwrap_or(&[]) {
        for bit in (0..4).rev() {
            let one = (value >> bit) & 1;
            if length == 0 && one == 0 {
                continue;
            }
            length += 1;
            if filled < 64 {
                top |= one << (63 - filled);
                filled += 1;
            } else {
                sticky |= one == 1;
            }
        }
    }
    // The leading bit is worth two to `high`; a double keeps it and the 52 after it, fewer below the normal range.
    let high = length - 1 + power;
    if high > 1023 {
        return f64::INFINITY;
    }
    let keep = (high + 1075).min(53);
    if keep < 0 {
        return 0.0;
    }
    let drop = 64 - keep;
    let (mantissa, rest, half) =
        if drop == 64 { (0, top, 1 << 63) } else { (top >> drop, top & ((1 << drop) - 1), 1 << (drop - 1)) };
    let up = rest > half || (rest == half && (sticky || mantissa & 1 == 1));
    let mantissa = mantissa + u64::from(up);
    if keep < 53 {
        // Below the normal range the bits are the mantissa itself, and a carry into the exponent is the right number.
        return f64::from_bits(mantissa);
    }
    let (mantissa, high) = if mantissa == 1 << 53 { (1 << 52, high + 1) } else { (mantissa, high) };
    if high > 1023 {
        return f64::INFINITY;
    }
    let biased = u64::try_from(high + 1023).unwrap_or(0);
    f64::from_bits((biased << 52) | (mantissa & ((1 << 52) - 1)))
}

/// `Double.roundToLong()`: Java's `Math.round`, `floor(x + 1/2)` taken exactly; past either end of a `Long` the end,
/// a NaN 0 (Kotlin throws on a NaN, which no caller passes).
#[must_use]
pub fn round_to_long(x: f64) -> i64 {
    let bits = x.to_bits().cast_signed();
    let biased = (bits & 0x7ff0_0000_0000_0000) >> 52;
    let shift = 1074 - biased;
    if shift & -64 == 0 {
        let magnitude = (bits & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000;
        let signed = if bits < 0 { -magnitude } else { magnitude };
        return ((signed >> shift) + 1) >> 1;
    }
    // `(long) x`: whole already, or under a half, or past a `Long`.
    if x.is_nan() {
        0
    } else if x >= 9_223_372_036_854_775_807.0 {
        i64::MAX
    } else if x <= -9_223_372_036_854_775_808.0 {
        i64::MIN
    } else if x.abs() < 1.0 {
        0
    } else {
        // Whole and within a `Long`: its bits read off.
        let exponent = biased - 1075;
        let magnitude = ((bits & 0x000f_ffff_ffff_ffff) | 0x0010_0000_0000_0000) << exponent;
        if bits < 0 { -magnitude } else { magnitude }
    }
}

/// `Double.toString()` on the JVM since JDK 19: the shortest decimal that reads back as the double, at least two
/// significant digits when one would do, the closest of those; between 10^-3 and 10^7 as a plain decimal with at
/// least one digit after the point, otherwise as `d.dddE<n>`.
#[must_use]
pub fn double_to_string(value: f64) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }
    // Rust's shortest digits, and how many: Java takes the closest decimal of that length, which Rust does not
    // promise, and two digits where one would do (`4.9E-324`, not `5E-324`).
    let shortest = format!("{:e}", value.abs());
    let closest = format!("{:.*e}", shortest_length(&shortest) - 1, value.abs());
    let scientific = if closest.parse::<f64>().is_ok_and(|read: f64| read.to_bits() == value.abs().to_bits()) {
        closest
    } else {
        shortest
    };
    java_decimal(value < 0.0, &scientific)
}

/// `Float.toString()` on the JVM since JDK 19: [`double_to_string`]'s rules for a 32-bit float, whose shortest
/// digits are its own (`1.15`, not the `1.149999976158142` of the same value widened).
#[must_use]
pub fn float_to_string(value: f32) -> String {
    if value.is_nan() {
        return "NaN".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }
    let shortest = format!("{:e}", value.abs());
    let closest = format!("{:.*e}", shortest_length(&shortest) - 1, value.abs());
    let scientific = if closest.parse::<f32>().is_ok_and(|read: f32| read.to_bits() == value.abs().to_bits()) {
        closest
    } else {
        shortest
    };
    java_decimal(value < 0.0, &scientific)
}

/// How many significant digits Rust's shortest form has, and never fewer than two.
fn shortest_length(scientific: &str) -> usize {
    scientific.split('e').next().unwrap_or_default().chars().filter(char::is_ascii_digit).count().max(2)
}

/// Digits in Rust's `d.ddde<n>` written as Java writes a double or a float: plain from 10^-3 up to 10^7 with a digit
/// after the point, otherwise `d.dddE<n>`.
fn java_decimal(negative: bool, scientific: &str) -> String {
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((scientific, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let sign = if negative { "-" } else { "" };
    if (-3..7).contains(&exponent) {
        let point = usize::try_from(exponent + 1).unwrap_or(0);
        if exponent < 0 {
            let zeros = "0".repeat(usize::try_from(-exponent - 1).unwrap_or(0));
            return format!("{sign}0.{zeros}{digits}");
        }
        let (whole, fraction) = if digits.len() > point {
            (digits.get(..point).unwrap_or(digits).to_string(), digits.get(point..).unwrap_or("").to_string())
        } else {
            (format!("{digits}{}", "0".repeat(point - digits.len())), "0".to_string())
        };
        return format!("{sign}{whole}.{fraction}");
    }
    let (first, rest) = digits.split_at(1);
    let rest = if rest.is_empty() { "0" } else { rest };
    format!("{sign}{first}.{rest}E{exponent}")
}

#[cfg(test)]
mod tests {
    /// `String.trimIndent()` of what no lane asks any more: a name in the prompt is one line now.
    #[test]
    fn an_indent_is_counted_in_any_white_space_and_a_blank_line_inside_stays() {
        assert_eq!(trim_indent("\n\u{3000}\u{3000}a\n\u{3000}b\n"), "\u{3000}a\nb");
        assert_eq!(trim_indent("\n  a\n\n   \n  b\n "), "a\n\n \nb");
    }

    #[test]
    fn the_first_128_answer_without_a_table_as_the_tables_do() {
        for unit in 0..128u16 {
            let after = super::tables::LETTER_OR_DIGIT.partition_point(|(first, _)| *first <= unit);
            let listed = after.checked_sub(1).is_some_and(|i| unit <= super::tables::LETTER_OR_DIGIT[i].1);
            assert_eq!(super::is_letter_or_digit(unit), listed, "{unit}");
            assert_eq!(super::lowercase_char(unit), super::mapped(&super::tables::LOWER, unit), "{unit}");
        }
    }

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
