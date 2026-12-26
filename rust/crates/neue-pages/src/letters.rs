//! What a person calls a letter, however many signs it is written with: an emoji joined of several, a flag, a letter with its
//! accent apart. The keys go by them as Compose's do (`WholeLettersTest.kt` has its own answers).

use neue_core::kotlin::is_whitespace_char;
use unicode_segmentation::UnicodeSegmentation as _;

/// How a letter goes with those beside it: a word's, room, a mark, or an emoji, which is a word of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Word,
    Room,
    Mark,
    Emoji,
}

fn is_emoji(letter: &str) -> bool {
    let sign = |c: char| matches!(c, '\u{1f000}'..='\u{1faff}' | '\u{2600}'..='\u{27bf}' | '\u{fe0f}' | '\u{20e3}');
    letter.chars().any(sign)
}

fn kind(letter: &str) -> Kind {
    match letter {
        _ if is_emoji(letter) => Kind::Emoji,
        _ if letter.contains(|c: char| c.is_alphanumeric() || c == '_') => Kind::Word,
        _ if letter.starts_with(is_whitespace_char) => Kind::Room,
        _ => Kind::Mark,
    }
}

/// How many bytes the last letter of `text` is, for an arrow back over it.
pub fn last(text: &str) -> usize {
    text.graphemes(true).next_back().map_or(0, str::len)
}

/// And its first, for an arrow on and for Delete.
pub fn first(text: &str) -> usize {
    text.graphemes(true).next().map_or(0, str::len)
}

/// How many bytes Backspace takes from the end of `text`: an emoji whole, and of any other letter its last sign alone, so that a
/// wrong accent can be typed again.
pub fn taken_back(text: &str) -> usize {
    match text.graphemes(true).next_back() {
        Some(letter) if is_emoji(letter) => letter.len(),
        _ => text.chars().next_back().map_or(0, char::len_utf8),
    }
}

/// Over what is between two words and then over the word, or an emoji, whichever comes first.
fn over<'a>(letters: impl Iterator<Item = &'a str>) -> usize {
    let (mut len, mut inside) = (0, false);
    for letter in letters {
        let kind = kind(letter);
        if inside && kind != Kind::Word {
            break;
        }
        len += letter.len();
        if kind == Kind::Emoji {
            break;
        }
        inside |= kind == Kind::Word;
    }
    len
}

/// How many bytes an arrow with Ctrl held goes back from the end of `text`.
pub fn last_word(text: &str) -> usize {
    over(text.graphemes(true).rev())
}

/// And on from its beginning.
pub fn first_word(text: &str) -> usize {
    over(text.graphemes(true))
}

/// The bytes of the word at `at`, or of the room or the marks between two, or of an emoji: what a double-click takes.
pub fn word_at(text: &str, at: usize) -> (usize, usize) {
    let all: Vec<(usize, &str)> = text.grapheme_indices(true).collect();
    let Some(one) = all.iter().rposition(|(from, _)| *from <= at) else { return (0, 0) };
    let of = kind(all[one].1);
    let alike = |(_, letter): &&(usize, &str)| of != Kind::Emoji && kind(letter) == of;
    let from = all[..one].iter().rev().take_while(alike).last().unwrap_or(&all[one]);
    let to = all[one + 1..].iter().take_while(alike).last().unwrap_or(&all[one]);
    (from.0, to.0 + to.1.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROCKET: &str = "\u{1f469}\u{200d}\u{1f680}";
    const THUMB: &str = "\u{1f44d}\u{1f3fd}";

    /// Compose's own answers (`WholeLettersTest.kt`), in UTF-16 units: where Left goes from the end and Right from the start,
    /// what Backspace leaves at the end and Delete at the start, and where Ctrl Left goes from the end.
    #[test]
    fn the_keys_go_by_letters_as_compose_s_do() {
        let theirs = [
            (format!("ab {ROCKET}"), [3, 1, 3, 1, 3]),
            (THUMB.to_string(), [0, 4, 0, 4, 0]),
            ("a\u{1f1eb}\u{1f1f7}\u{1f1ef}\u{1f1f5}".to_string(), [5, 1, 5, 1, 5]),
            ("\u{2764}\u{fe0f}".to_string(), [0, 2, 0, 2, 0]),
            ("ae\u{301}".to_string(), [1, 1, 2, 1, 0]),
            ("\u{5e9}\u{5c1}\u{5b8}".to_string(), [0, 3, 2, 3, 0]),
            ("cafe\u{301}s".to_string(), [5, 1, 5, 1, 0]),
            (format!("cafe\u{301} {THUMB}"), [6, 1, 6, 1, 6]),
        ];
        for (text, theirs) in theirs {
            let units = |bytes: usize| text[..bytes].encode_utf16().count();
            let back = |by: usize| units(text.len() - by);
            let (on, off) = (units(first(&text)), back(last(&text)));
            assert_eq!([off, on, back(taken_back(&text)), on, back(last_word(&text))], theirs, "{text:?}");
        }
        assert_eq!((last(""), first(""), taken_back(""), last_word(""), first_word("")), (0, 0, 0, 0, 0));
    }

    #[test]
    fn a_double_click_takes_a_word_whole_and_an_emoji_alone() {
        let text = format!("cafe\u{301}s, {ROCKET}{THUMB}");
        let of = |at| {
            let (from, to) = word_at(&text, at);
            &text[from..to]
        };
        assert_eq!((of(0), of(3), of(6), of(7), of(8)), ("cafe\u{301}s", "cafe\u{301}s", "cafe\u{301}s", ",", " "));
        assert_eq!((of(9), of(13), of(text.len())), (ROCKET, ROCKET, THUMB));
        assert_eq!((word_at("", 0), first_word(", one two")), ((0, 0), 5));
    }
}
