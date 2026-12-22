//! `core/duel/text/Phonetic.kt`: how a card name sounds: a small key of a word's first vowel and its consonants by
//! sound, so what a transcriber heard finds the card it sounds like when its spelling does not. Only ever run over the
//! names in reach, after the spelling found nothing.
//!
//! Parity lane: `duel-names`.

use super::letter_or_digit;
use crate::ai::count;
use crate::ai::vision::name_match;
use crate::kotlin;

const QUIET: [&str; 4] = ["and", "the", "of", "n"];
const DIGITS: [&str; 11] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten"];

/// `wordKeys(text)`: the words, each as its key, the quiet ones left out.
#[must_use]
pub fn word_keys(text: &str) -> Vec<String> {
    let normal = name_match::normal(&text.replace('&', " and "));
    let words = normal.split(' ').filter(|w| !w.is_empty() && !QUIET.contains(w));
    let said = words.map(|w| {
        let digit = kotlin::to_int_or_null(w).and_then(|n| usize::try_from(n).ok()).and_then(|n| DIGITS.get(n));
        word(digit.copied().unwrap_or(w))
    });
    said.filter(|k| !k.is_empty()).collect()
}

/// `key(text)`: the key of the whole of it.
#[must_use]
pub fn key(text: &str) -> String {
    word_keys(text).concat()
}

fn vowel(c: Option<char>) -> bool {
    matches!(c, Some('a' | 'e' | 'i' | 'o' | 'u'))
}

/// The word as it is sounded: its silent first letter gone, its doubled letters once ("cc" can be two sounds: kept).
fn sounded(w: &str) -> Vec<char> {
    let begun = if ["kn", "gn", "pn", "wr", "ae"].iter().any(|s| w.starts_with(s)) {
        w.chars().skip(1).collect()
    } else if let Some(rest) = w.strip_prefix("wh") {
        format!("w{rest}")
    } else if let Some(rest) = w.strip_prefix('x') {
        format!("s{rest}")
    } else {
        w.to_string()
    };
    let mut out = Vec::new();
    let mut last = None;
    for c in begun.chars() {
        if last != Some(c) || c == 'c' {
            out.push(c);
        }
        last = Some(c);
    }
    out
}

/// `word(raw)`: one word's key.
#[must_use]
#[allow(clippy::too_many_lines)] // One letter after another, as Kotlin has them.
pub fn word(raw: &str) -> String {
    let w: String = kotlin::lowercase(raw).chars().filter(|c| letter_or_digit(*c)).collect();
    if w.encode_utf16().any(kotlin::is_digit) {
        return kotlin::uppercase(&w);
    }
    let w = sounded(&w);
    let at = |i: usize| w.get(i).copied();
    let mut out = String::new();
    let mut i = 0;
    while let Some(c) = at(i) {
        let before = i.checked_sub(1).and_then(at);
        let next = at(i + 1);
        let third = at(i + 2);
        match c {
            'a' | 'e' | 'i' | 'o' | 'u' => {
                if i == 0 {
                    out.push('A');
                }
            }
            'b' => {
                if !(next.is_none() && before == Some('m')) {
                    out.push('B');
                }
            }
            'c' => match next {
                Some('i') if third == Some('a') => out.push('X'),
                Some('h') => {
                    out.push(if before == Some('s') { 'K' } else { 'X' });
                    i += 1;
                }
                Some('i' | 'e' | 'y') => {
                    if before != Some('s') {
                        out.push('S');
                    }
                }
                Some('k') => {
                    out.push('K');
                    i += 1;
                }
                _ => out.push('K'),
            },
            'd' => {
                if next == Some('g') && matches!(third, Some('e' | 'i' | 'y')) {
                    out.push('J');
                    i += 1;
                } else {
                    out.push('T');
                }
            }
            'g' => match next {
                Some('h') if !vowel(third) => i += 1,
                Some('n') if third.is_none() || (third == Some('e') && at(i + 3) == Some('d')) => {}
                Some('i' | 'e' | 'y') => out.push('J'),
                _ => out.push('K'),
            },
            'h' => {
                if vowel(next) && !matches!(before, Some('c' | 's' | 'p' | 't' | 'g')) {
                    out.push('H');
                }
            }
            'k' | 'q' => out.push('K'),
            'p' => {
                if next == Some('h') {
                    out.push('F');
                    i += 1;
                } else {
                    out.push('P');
                }
            }
            's' => match next {
                Some('h') => {
                    out.push('X');
                    i += 1;
                }
                Some('i') if matches!(third, Some('o' | 'a')) => out.push('X'),
                _ => out.push('S'),
            },
            't' => match next {
                Some('i') if matches!(third, Some('o' | 'a')) => out.push('X'),
                Some('h') => {
                    out.push('0');
                    i += 1;
                }
                Some('c') if third == Some('h') => {}
                _ => out.push('T'),
            },
            'v' => out.push('F'),
            'w' | 'y' => {
                if vowel(next) {
                    out.push(c.to_ascii_uppercase());
                }
            }
            'x' => out.push_str("KS"),
            'z' => out.push('S'),
            _ => out.push(raised(c)),
        }
        i += 1;
    }
    out
}

/// `Char.uppercaseChar()`, of a letter that is one UTF-16 unit.
fn raised(c: char) -> char {
    let unit = u16::try_from(u32::from(c)).ok().map(kotlin::uppercase_char);
    unit.and_then(|u| char::from_u32(u32::from(u))).unwrap_or(c)
}

/// `score(heard, name)`: how surely `heard` sounds like `name`, 0 to 1.
#[must_use]
pub fn score(heard: &str, name: &str) -> f64 {
    sounds_like(&key(heard), name)
}

/// [`score`], of something heard whose key is already made: a lookup asks the same words of every name in reach.
pub(crate) fn sounds_like(hk: &str, name: &str) -> f64 {
    let n = word_keys(name);
    if hk.is_empty() || n.is_empty() {
        return 0.0;
    }
    let nk = n.concat();
    if hk == nk {
        return 1.0;
    }
    let long = kotlin::length(hk);
    if long >= 2 {
        // A run of the name's words, sounded together.
        for from in 0..n.len() {
            let mut run = String::new();
            for part in &n[from..] {
                run.push_str(part);
                if kotlin::length(&run) > long {
                    break;
                }
                if run == hk {
                    return if from == 0 { 0.92 } else { 0.88 };
                }
            }
        }
    }
    let near = |k: &str| 1.0 - count(name_match::distance(hk, k)) / count(long.max(kotlin::length(k)));
    let whole = near(&nk);
    // Near a run of the name's words: a choice to offer, never sure.
    let mut part = 0.0_f64;
    for from in 0..n.len() {
        let mut run = String::new();
        for word in &n[from..] {
            run.push_str(word);
            part = part.max(near(&run));
            if kotlin::length(&run) > long * 2 {
                break;
            }
        }
    }
    (whole * 0.9).max(part * 0.85)
}
