//! Shares written in words, or over what is counted (B1535): "sixty per cent of hands", "two in three", "two hands in three", "9 of 10 hands". Kotlin
//! reads none of them; what it does read is [`super::numbers`]'.
//!
//! Read a word at a time, so that a long guide costs what its length does. **In doubt it is no share**: how a match is played ("two of three
//! games"), how long a thing takes and what is on the field are told in the same words.
//!
//! Held by `tests/evidence_numbers.rs`.

use crate::kotlin;

/// A share, and where it stands in the text.
pub(super) struct Share {
    pub start: usize,
    pub end: usize,
    /// A fraction of one.
    pub value: f64,
    pub decimals: i32,
}

const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
/// What may stand before what is counted.
const KINDS: [&str; 4] = ["opening", "sample", "test", "dealt"];
/// What a share is a share of.
const HANDS: [&str; 8] = ["hand", "hands", "times", "openings", "deals", "tries", "duels", "games"];
const PLAYED: [&str; 5] = ["game", "games", "matches", "match", "duels"];
/// What a number of is no share when it follows: "one in two turns", "nine hands in ten minutes".
const NO_SHARE: [&str; 32] = [
    "turn", "turns", "card", "cards", "copy", "copies", "zone", "zones", "step", "steps", "phase", "phases", "column",
    "columns", "chain", "chains", "level", "levels", "second", "seconds", "minute", "minutes", "hour", "hours", "day",
    "days", "week", "weeks", "month", "months", "year", "years",
];

struct Word<'a> {
    start: usize,
    end: usize,
    text: &'a str,
    /// Whether nothing but room stands between the word before and this one.
    joined: bool,
}

/// What may stand between two words of one saying: room of any kind, what cannot be seen, marks of emphasis and a hyphen.
fn room(c: char) -> bool {
    kotlin::is_whitespace_char(c)
        || matches!(c, '-' | '*' | '_' | '~' | '`' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{2064}' | '\u{feff}')
}

/// The words of `text`, a number with its decimals and a percent sign each one.
fn words(text: &str) -> Vec<Word<'_>> {
    let mut out: Vec<Word<'_>> = Vec::new();
    let mut at = 0;
    let mut joined = false;
    while let Some(c) = text[at..].chars().next() {
        let start = at;
        if c.is_alphanumeric() {
            loop {
                let mut rest = text[at..].chars();
                let (next, after) = (rest.next(), rest.next());
                let decimal = next == Some('.') && at > start && after.is_some_and(|c| c.is_ascii_digit());
                match next {
                    Some(c) if c.is_alphanumeric() || decimal => at += c.len_utf8(),
                    _ => break,
                }
            }
        } else {
            at += c.len_utf8();
            if !matches!(c, '%' | '\u{ff05}' | '\u{fe6a}' | '\u{66a}') {
                joined &= room(c);
                continue;
            }
        }
        out.push(Word { start, end: at, text: &text[start..at], joined });
        joined = true;
    }
    out
}

/// What is read from a word on: of what is asked, whether it stands there, and which word comes after it.
struct Reader<'a> {
    text: &'a str,
    words: Vec<Word<'a>>,
}

impl Reader<'_> {
    /// The word `at`, which belongs to the one before it.
    fn next(&self, at: usize) -> Option<&str> {
        self.words.get(at).filter(|w| w.joined).map(|w| w.text)
    }

    fn is(&self, at: usize, of: &[&str]) -> bool {
        self.next(at).is_some_and(|w| of.iter().any(|o| w.eq_ignore_ascii_case(o)))
    }

    /// A number that begins at `at`, in words to a hundred or in digits: what it is, the word after it, and whether it is in words.
    fn number(&self, at: usize) -> Option<(f64, usize, bool)> {
        let word = self.words.get(at)?.text;
        if word.starts_with(|c: char| c.is_ascii_digit()) {
            let plain = word.bytes().all(|b| b.is_ascii_digit() || b == b'.');
            return word.parse().ok().filter(|_| plain).map(|n| (n, at + 1, false));
        }
        let place = |of: &[&str], word: &str| of.iter().position(|o| word.eq_ignore_ascii_case(o));
        let worth = |n: usize| u8::try_from(n).ok().map(f64::from);
        if word.eq_ignore_ascii_case("hundred") {
            return Some((100.0, at + 1, true));
        }
        if (word.eq_ignore_ascii_case("a") || word.eq_ignore_ascii_case("one")) && self.is(at + 1, &["hundred"]) {
            return Some((100.0, at + 2, true));
        }
        if let Some(n) = place(&ONES[1..], word) {
            return worth(n + 1).map(|n| (n, at + 1, true));
        }
        let tens = worth(place(&TENS, word)? + 2)? * 10.0;
        let one = self.next(at + 1).and_then(|w| place(&ONES[1..10], w)).and_then(|n| worth(n + 1));
        Some(one.map_or((tens, at + 1, true), |one| (tens + one, at + 2, true)))
    }

    /// The word after a percent sign, or after the words for one.
    fn percent(&self, at: usize) -> Option<usize> {
        if self.is(at, &["%", "\u{ff05}", "\u{fe6a}", "\u{66a}", "percent", "pct"]) {
            Some(at + 1)
        } else {
            (self.is(at, &["per"]) && self.is(at + 1, &["cent"])).then_some(at + 2)
        }
    }

    /// The word after what is counted, and what that is.
    fn counted(&self, at: usize) -> Option<(usize, &str)> {
        let at = at + usize::from(self.is(at, &KINDS));
        let of = self.next(at).filter(|_| self.is(at, &HANDS) || self.is(at, &PLAYED))?;
        Some((at + 1, of))
    }

    /// The second number after "in", "out of" and "every": what it is, the word after it, and whether it is in words.
    fn among(&self, at: usize) -> Option<(f64, usize, bool)> {
        let at = if self.is(at, &["in"]) {
            at + 1
        } else if self.is(at, &["out"]) && self.is(at + 1, &["of"]) {
            at + 2
        } else {
            return None;
        };
        let at = at + usize::from(self.is(at, &["every"]));
        self.next(at)?;
        // "You open one in 85% of hands".
        self.number(at).filter(|(_, after, _)| !self.is(*after, &NO_SHARE) && self.percent(*after).is_none())
    }

    /// The share that begins at `at`: its part, all of it, and the word after it. A percentage is a part of a hundred.
    fn share(&self, at: usize) -> Option<(f64, f64, usize, i32)> {
        let first = self.words.get(at)?;
        // The end of another number, or of a word with a hyphen in it; and "the best two in three".
        let best = at.checked_sub(1).is_some_and(|b| first.joined && self.words[b].text.eq_ignore_ascii_case("best"));
        if best || self.text[..first.start].ends_with(['.', '-']) {
            return None;
        }
        let (part, next, said) = self.number(at)?;
        if let Some(after) = self.percent(next).filter(|_| said) {
            return Some((part, 100.0, after, 2));
        }
        if let Some((all, after, in_words)) = self.among(next) {
            return (said || in_words).then_some((part, all, after, 3));
        }
        // A match is two of three games, or three of five: of what is played a share is one of more.
        let enough =
            |all: f64, of: &str| all > if PLAYED.iter().any(|p| of.eq_ignore_ascii_case(p)) { 5.0 } else { 2.0 };
        if let Some((after, of)) = self.counted(next) {
            // "Two games in three matches" counts both.
            let (all, after, _) = self.among(after).filter(|(_, after, _)| self.counted(*after).is_none())?;
            return enough(all, of).then_some((part, all, after, 3));
        }
        if !self.is(next, &["of"]) {
            return None;
        }
        let from = next + 1 + usize::from(self.is(next + 1, &["the", "every", "all"]));
        self.next(from)?;
        let (all, after, _) = self.number(from)?;
        let (after, of) = self.counted(after)?;
        enough(all, of).then_some((part, all, after, 3))
    }
}

/// The shares of `text`, in the order they stand.
pub(super) fn of(text: &str) -> Vec<Share> {
    let read = Reader { text, words: words(text) };
    let mut out = Vec::new();
    let mut at = 0;
    while at < read.words.len() {
        // "One in one turn" is said of no chance.
        let Some((part, all, after, decimals)) = read.share(at).filter(|(part, all, ..)| *all > 1.0 && part <= all)
        else {
            at += 1;
            continue;
        };
        let end = read.words[after - 1].end;
        out.push(Share { start: read.words[at].start, end, value: part / all, decimals });
        at = after;
    }
    out
}
