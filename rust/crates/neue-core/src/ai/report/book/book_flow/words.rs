//! What `BookFlow` does to words alone: a running head cut where it still reads whole, a word broken where it reads best,
//! and two titles compared.

use std::sync::LazyLock;

use crate::ai::{text_of, units};
use crate::kotlin::{self, regex::Regex};

/// Words a running head never ends on: a cut there leaves a phrase hanging.
const DANGLING: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "nor", "of", "from", "to", "in", "on", "at", "by", "for", "with", "into",
    "onto", "as", "if", "than", "that", "which", "who", "where", "when", "while", "its", "their", "your", "is", "are",
    "be", "it",
];

static CLAUSE: LazyLock<Regex> = LazyLock::new(|| Regex::new("^(.+?)\\s*(,|:|;| \u{2014} | \u{2013} | - |\\()", false));
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+", false));

const ENDS: [char; 7] = [',', ';', ':', '\u{2014}', '\u{2013}', '-', ' '];

/// `BookFlow.whole(name, fits)`: a running head that fits one line and still reads whole.
#[must_use]
pub fn whole(name: &str, fits: &dyn Fn(&str) -> bool) -> String {
    let text = kotlin::trim(name);
    if fits(text) {
        return text.to_string();
    }
    if let Some(m) = CLAUSE.find(text) {
        let clause = kotlin::trim(m.group(1));
        if !clause.is_empty() && fits(clause) {
            return trimmed(clause);
        }
    }
    let words = SPACES.split(text);
    let mut n = words.len();
    while n > 1 && !fits(&words[..n].join(" ")) {
        n -= 1;
    }
    trimmed(&words[..n].join(" "))
}

fn trimmed(phrase: &str) -> String {
    let mut words: Vec<&str> = phrase.trim_end_matches(ENDS).split(' ').collect();
    while words.len() > 1
        && words.last().is_some_and(|w| DANGLING.contains(&kotlin::lowercase(w).trim_matches([',', ';', ':', '.'])))
    {
        words.pop();
    }
    words.join(" ").trim_end_matches(ENDS).to_string()
}

/// `BookFlow.hyphenAt(word, fits)`: where to break a word so its first part and a hyphen fit, by the unit.
#[must_use]
pub fn hyphen_at(word: &[u16], fits: &dyn Fn(&str) -> bool) -> Option<usize> {
    let n = word.len();
    let cuts: Vec<usize> = (1..n).rev().filter(|k| fits(&format!("{}-", text_of(&word[..*k])))).collect();
    let letter = |u: u16| kotlin::is_letter_code_point(u32::from(u));
    let vowel = |u: u16| "aeiouy".encode_utf16().any(|v| v == kotlin::lowercase_char(u));
    let mut roomy = cuts.iter().copied().filter(|k| *k >= 3 && n - k >= 3);
    let first = roomy.clone().next();
    roomy
        .find(|k| letter(word[k - 1]) && letter(word[*k]) && !vowel(word[*k]))
        .or(first)
        .or_else(|| cuts.iter().copied().find(|k| *k >= 2 && n - k >= 2))
        .or_else(|| cuts.first().copied())
}

/// `wrappedWords(name, room, face, size)`: wrapped between words, a word hyphenated only when it exceeds the room.
pub(super) fn wrapped_words(name: &str, fits: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in name.split(' ').filter(|w| !w.is_empty()) {
        let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if fits(&trial) {
            line = trial;
            continue;
        }
        if !line.is_empty() {
            lines.push(line);
        }
        let mut rest = units(word);
        while !fits(&text_of(&rest)) {
            let Some(cut) = hyphen_at(&rest, fits) else { break };
            lines.push(format!("{}-", text_of(&rest[..cut])));
            rest.drain(..cut);
        }
        line = text_of(&rest);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// `BookFlow.continued(title)`: a title run on to the next page, its own full stop dropped.
#[must_use]
pub fn continued(title: &str) -> String {
    let clean = super::super::pen::clean(title);
    let bare = kotlin::trim_end(&clean).trim_end_matches(['.', ':', ';', '!', '?']);
    format!("{}, continued", kotlin::trim_end(bare))
}

/// `BookFlow.same(a, b)`: two titles the same, case, spaces and punctuation aside.
#[must_use]
pub fn same(a: &str, b: &str) -> bool {
    let key = |t: &str| -> Vec<u16> {
        units(&kotlin::lowercase(t)).into_iter().filter(|u| kotlin::is_letter_or_digit(*u)).collect()
    };
    key(a) == key(b)
}

/// A number of copies in words: "three".
pub(super) fn number_word(n: i32) -> String {
    const WORDS: [&str; 7] = ["none", "one", "two", "three", "four", "five", "six"];
    usize::try_from(n).ok().and_then(|i| WORDS.get(i)).map_or_else(|| n.to_string(), ToString::to_string)
}
