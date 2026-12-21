//! An input method's spans as the search's text holds them. `GameTextInput` counts its selection and composing region in
//! UTF-16 code units, as Java's strings do; the search's text is Rust's, in bytes.

/// The byte offsets of the UTF-16 span `start..end` in `text`, or none where an end falls inside a character or past
/// the text.
pub fn byte_span(text: &str, (start, end): (usize, usize)) -> Option<(usize, usize)> {
    let (start, end) = (start.min(end), start.max(end));
    Some((byte_at(text, start)?, byte_at(text, end)?))
}

/// The byte offset a caret at UTF-16 unit `unit` stands at, the end of `text` where it names none.
pub fn byte(text: &str, unit: usize) -> usize {
    byte_at(text, unit).unwrap_or(text.len())
}

/// The byte offset of UTF-16 unit `unit` in `text`.
fn byte_at(text: &str, unit: usize) -> Option<usize> {
    let mut units = 0;
    for (byte, c) in text.char_indices() {
        if units == unit {
            return Some(byte);
        }
        units += c.len_utf16();
        if units > unit {
            return None;
        }
    }
    (units == unit).then_some(text.len())
}

/// `text`'s length in UTF-16 units: where a caret at its end stands for Java.
pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_span_in_utf_16_units_is_found_in_bytes() {
        assert_eq!(byte_span("neue", (1, 4)), Some((1, 4)));
        assert_eq!(byte_span("neue", (4, 1)), Some((1, 4)));
        // An umlaut is one unit and two bytes; an emoji two units and four bytes.
        assert_eq!(byte_span("n\u{fc}e", (1, 2)), Some((1, 3)));
        assert_eq!(byte_span("a\u{1f600}b", (1, 3)), Some((1, 5)));
        assert_eq!(byte_span("a\u{1f600}b", (1, 2)), None, "inside a surrogate pair");
        assert_eq!(byte_span("neue", (2, 9)), None, "past the text");
        assert_eq!(units("a\u{1f600}b"), 4);
        assert_eq!((byte("a\u{1f600}b", 3), byte("neue", 9)), (5, 4));
    }
}
