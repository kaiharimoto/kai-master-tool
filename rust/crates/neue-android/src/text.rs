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

/// What a field holds: its words, and what of them is chosen, in bytes.
pub type Held = (String, (usize, usize));

/// `held` after a key of a keyboard's own, for a field that takes its words whole: what the key types put in, or what its `name`
/// does. None for a key that does nothing there.
pub fn after_key((text, (from, to)): &Held, name: Option<&str>, types: Option<char>) -> Option<Held> {
    let put = |from: usize, to: usize, words: &str| {
        let at = from + words.len();
        (format!("{}{words}{}", &text[..from], &text[to..]), (at, at))
    };
    let before = |at: usize| text[..at].char_indices().next_back().map_or(0, |(i, _)| i);
    let after = |at: usize| text[at..].chars().next().map_or(at, |c| at + c.len_utf8());
    let (from, to) = (*from, *to);
    let stands = |at: usize| Some((text.clone(), (at, at)));
    match name {
        Some("backspace") if from == to => Some(put(before(from), to, "")),
        Some("delete") if from == to => Some(put(from, after(to), "")),
        Some("backspace" | "delete") => Some(put(from, to, "")),
        Some("left") => stands(if from == to { before(from) } else { from }),
        Some("right") => stands(if from == to { after(to) } else { to }),
        Some("home") => stands(0),
        Some("end") => stands(text.len()),
        _ => types.map(|c| put(from, to, c.encode_utf8(&mut [0; 4]))),
    }
}

/// What the input method was told a field holds, of late. It says what it holds each time it is begun anew, which is after
/// each telling, on a thread of its own: what comes back may be an older telling, and taken for the person's it would undo
/// the letters typed since.
#[derive(Default)]
pub struct Told {
    /// Each with when another took its place; the last has none yet.
    all: Vec<(Held, Option<i64>)>,
}

impl Told {
    /// How long an older telling may be on its way back, in milliseconds. After that it is what the person did.
    const LATE: i64 = 500;

    /// The input method is told that the field holds `held`, at `now`.
    pub fn told(&mut self, held: Held, now: i64) {
        self.all.retain(|(_, over)| over.is_none_or(|over| now - over < Self::LATE));
        if let Some((_, over @ None)) = self.all.last_mut() {
            *over = Some(now);
        }
        self.all.push((held, None));
    }

    /// Whether `held`, heard at `now`, undoes what was typed since: an older telling come back, or what was `known` already while the
    /// field `stands` otherwise. A moment's keys are heard before what the input method says, and it was told of none of them yet.
    pub fn undoes(&self, held: &Held, known: &Held, stands: Option<&Held>, now: i64) -> bool {
        self.is_late(held, now) || (held == known && stands.is_some_and(|stands| stands != held))
    }

    /// Whether `held`, heard at `now`, is an older telling come back.
    pub fn is_late(&self, held: &Held, now: i64) -> bool {
        let last = self.all.last().is_some_and(|(told, _)| told == held);
        !last && self.all.iter().any(|(told, over)| told == held && over.is_some_and(|over| now - over < Self::LATE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(text: &str, from: usize, to: usize) -> Held {
        (text.to_string(), (from, to))
    }

    #[test]
    fn a_key_writes_where_the_caret_stands() {
        let key = |of: &Held, name: &str| after_key(of, Some(name), None);
        let types = |of: &Held, c: char| after_key(of, None, Some(c)).expect("written");
        assert_eq!(types(&held("", 0, 0), 'h'), held("h", 1, 1));
        assert_eq!(types(&held("n\u{fc}e", 3, 3), '\u{fc}'), held("n\u{fc}\u{fc}e", 5, 5));
        assert_eq!(types(&held("lantern", 1, 6), 'o'), held("lon", 2, 2), "over what is chosen");
        // A letter by its name too, as every one that a shortcut may have.
        assert_eq!(after_key(&held("a", 1, 1), Some("m"), Some('m')), Some(held("am", 2, 2)));
        assert_eq!(key(&held("n\u{fc}", 3, 3), "backspace"), Some(held("n", 1, 1)));
        assert_eq!(key(&held("n\u{fc}", 1, 1), "delete"), Some(held("n", 1, 1)));
        assert_eq!(key(&held("lantern", 0, 4), "delete"), Some(held("ern", 0, 0)));
        assert_eq!(key(&held("", 0, 0), "backspace"), Some(held("", 0, 0)));
        assert_eq!(key(&held("", 0, 0), "delete"), Some(held("", 0, 0)));
        assert_eq!(key(&held("n\u{fc}e", 3, 3), "left"), Some(held("n\u{fc}e", 1, 1)));
        assert_eq!(key(&held("n\u{fc}e", 1, 1), "right"), Some(held("n\u{fc}e", 3, 3)));
        assert_eq!(key(&held("neue", 1, 3), "right"), Some(held("neue", 3, 3)));
        assert_eq!(
            (key(&held("neue", 2, 2), "home"), key(&held("neue", 2, 2), "end")),
            (Some(held("neue", 0, 0)), Some(held("neue", 4, 4)))
        );
        assert_eq!(key(&held("neue", 2, 2), "enter"), None);
        assert_eq!(
            after_key(&held("neue", 2, 2), Some("enter"), Some('\n')),
            Some(held("ne\nue", 3, 3)),
            "the notes' new line"
        );
    }

    /// Four letters typed at once; the input method says the second, begun anew after it, when the fourth stands.
    #[test]
    fn what_the_input_method_was_told_before_undoes_no_letter() {
        let mut told = Told::default();
        for (at, text) in ["", "h", "ht", "htt", "http"].into_iter().enumerate() {
            told.told(held(text, text.len(), text.len()), 100 + at as i64);
        }
        assert!(told.is_late(&held("h", 1, 1), 110) && told.is_late(&held("", 0, 0), 110));
        assert!(!told.is_late(&held("http", 4, 4), 110), "what stands");
        assert!(!told.is_late(&held("https", 5, 5), 110), "the person's");
        assert!(!told.is_late(&held("htt", 3, 3), 104 + 500), "a letter taken back a moment later is the person's too");
        // The same words come to stand again: not late.
        told.told(held("htt", 3, 3), 120);
        assert!(!told.is_late(&held("htt", 3, 3), 121) && told.is_late(&held("http", 4, 4), 121));
    }

    /// The field is tapped and told of, empty; the next frame hears two letters, and then the input method begun anew with nothing in it.
    #[test]
    fn what_was_known_already_undoes_no_letter_of_the_same_moment() {
        let (nothing, typed) = (held("", 0, 0), held("ht", 2, 2));
        let mut told = Told::default();
        told.told(nothing.clone(), 100);
        assert!(!told.is_late(&nothing, 110), "it is the last telling, and so not an older one");
        assert!(told.undoes(&nothing, &nothing, Some(&typed), 110));
        assert!(!told.undoes(&nothing, &nothing, Some(&nothing), 110), "nothing was typed");
        assert!(!told.undoes(&held("a", 1, 1), &nothing, Some(&nothing), 110), "the person's");
    }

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
