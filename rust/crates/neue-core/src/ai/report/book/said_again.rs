//! What a guide says again in another chapter (`docs/improve/what-a-guide-says-again.md`): a list for whoever mends it,
//! made by code. Not Kotlin's, which looks for a sentence said twice inside one chapter alone, word for word.
//!
//! It is never a verdict: nothing is refused for it, no mark is given, and no model's opinion is asked. Two sentences that
//! differ in a number, a name, an order or a "not" say different things however alike they read, and are never called a
//! repeat: a guide's matchups are built of such pairs.

use std::collections::{HashMap, HashSet};

use super::guide_book::{self, Block, Chapter, GuideBook};
use super::{book_checks, pen};
use crate::kotlin;

/// The most findings a list holds.
pub const MOST: usize = 20;
/// The fewest words of a sentence that is looked at.
const WORDS: usize = 8;
/// The most words of one: comparing two takes room by the words of the one times those of the other.
const LONGEST: usize = 200;
/// How much of the longer sentence the two must have in common, word for word and in order. Less would take two sentences
/// that begin alike and end apart.
const ALIKE: f64 = 0.8;
/// The fewest runs of three words two sentences share before they are compared at all.
const SHARED: usize = 2;
/// The fewest sentences of a chapter that can be called said already as a whole.
const CHAPTER: usize = 4;

/// Where a sentence stands, and the sentence as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// Its chapter's title.
    pub chapter: String,
    /// Its block's id.
    pub block: String,
    /// The sentence.
    pub words: String,
}

/// One thing a guide says again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Again {
    /// A sentence of a later chapter, and the one of an earlier chapter that says it.
    Sentence {
        /// Where it was said first.
        first: Said,
        /// Where it is said again: the one to mend.
        again: Said,
    },
    /// A chapter half of which or more was said before. Its sentences are not listed one by one.
    Chapter {
        /// Its title.
        chapter: String,
        /// How many of its sentences were said before.
        said: usize,
        /// Of how many.
        of: usize,
        /// The chapters that say them, in the book's order.
        in_chapters: Vec<String>,
    },
}

/// A sentence taken apart.
struct Sentence {
    chapter: usize,
    said: Said,
    /// Its words, in small letters.
    words: Vec<String>,
    /// The same, each by its number.
    ids: Vec<u32>,
    /// The names in it, in their order: a word that stands with a capital inside a sentence somewhere in the book.
    names: Vec<String>,
    /// Its numbers, and the words that turn a sentence round, sorted.
    turns: Vec<String>,
}

/// What a guide says again, and how much of it the list has no room for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct List {
    /// Chapters first and then the sentences most alike, at most [`MOST`].
    pub found: Vec<Again>,
    /// How many more there were.
    pub more: usize,
}

/// What `book` says again across its chapters. The chapters the app writes itself are not read, nor the blocks that say
/// things over on purpose.
#[must_use]
pub fn of(book: &GuideBook) -> List {
    let chapters: Vec<&Chapter> = book.chapters.iter().filter(|c| guide_book::kept(c)).collect();
    let all = sentences(&chapters);
    // Only sentences that share a run are compared.
    let mut holding: HashMap<[u32; 3], Vec<usize>> = HashMap::new();
    // Each sentence said before: the earlier one most like it, the first of those as like.
    let mut found: Vec<(usize, usize, f64)> = Vec::new();
    for (i, s) in all.iter().enumerate() {
        let mut shared: HashMap<usize, usize> = HashMap::new();
        for run in runs(s) {
            for j in holding.get(&run).into_iter().flatten().filter(|j| all[**j].chapter < s.chapter) {
                *shared.entry(*j).or_default() += 1;
            }
        }
        let same = |(j, n): &(usize, usize)| *n >= SHARED && all[*j].names == s.names && all[*j].turns == s.turns;
        let like = |(j, _): (usize, usize)| (j, alike(s, &all[j]));
        let near = |(_, alike): &(usize, f64)| *alike >= ALIKE;
        let best = shared
            .into_iter()
            .filter(same)
            .map(like)
            .filter(near)
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        found.extend(best.map(|(j, alike)| (j, i, alike)));
        for run in runs(s) {
            holding.entry(run).or_default().push(i);
        }
    }
    let mut out = Vec::new();
    for (c, chapter) in chapters.iter().enumerate() {
        let of = all.iter().filter(|s| s.chapter == c).count();
        let mut from: Vec<usize> =
            found.iter().filter(|(_, i, _)| all[*i].chapter == c).map(|(j, _, _)| all[*j].chapter).collect();
        let said = from.len();
        if of >= CHAPTER && said * 2 >= of {
            from.sort_unstable();
            from.dedup();
            let in_chapters = from.into_iter().map(|c| chapters[c].title.clone()).collect();
            out.push(Again::Chapter { chapter: chapter.title.clone(), said, of, in_chapters });
            found.retain(|(_, i, _)| all[*i].chapter != c);
        }
    }
    // The most alike first, and the longer of two as like: it is more to have said twice.
    found.sort_by(|a, b| b.2.total_cmp(&a.2).then(all[b.1].words.len().cmp(&all[a.1].words.len())).then(a.1.cmp(&b.1)));
    out.extend(
        found.iter().map(|(j, i, _)| Again::Sentence { first: all[*j].said.clone(), again: all[*i].said.clone() }),
    );
    let more = out.len().saturating_sub(MOST);
    out.truncate(MOST);
    List { found: out, more }
}

/// The list as the outline carries it: what it is, so that nobody takes it for a list of faults, and then each finding.
/// Nothing where the guide says nothing over.
#[must_use]
pub fn listed(book: &GuideBook) -> String {
    let List { found, more } = of(book);
    if found.is_empty() {
        return String::new();
    }
    let mut lines = vec![
        "Said in two places (found by code: some are meant to be, a rule said again where it is needed. Read both before you \
         change either):"
            .to_string(),
    ];
    lines.extend(found.iter().map(|again| format!("- {}", words(again))));
    if more > 0 {
        lines.push(format!("- and {more} more."));
    }
    lines.join("\n")
}

/// A finding in words, both places named and both sentences quoted, so that a reader can judge it without opening either.
#[must_use]
pub fn words(again: &Again) -> String {
    match again {
        Again::Sentence { first, again } => format!(
            "\u{201c}{}\u{201d} says \u{201c}{}\u{201d}, and \u{201c}{}\u{201d} had said \u{201c}{}\u{201d}.",
            again.chapter, again.words, first.chapter, first.words
        ),
        Again::Chapter { chapter, said, of, in_chapters } => format!(
            "{said} of the {of} longer sentences of \u{201c}{chapter}\u{201d} are said before, in {}.",
            in_chapters.iter().map(|c| format!("\u{201c}{c}\u{201d}")).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// A sentence's runs of three words, each once.
fn runs(s: &Sentence) -> HashSet<[u32; 3]> {
    s.ids.windows(3).map(|w| [w[0], w[1], w[2]]).collect()
}

/// How much of the longer of two sentences they have in common, word for word and in order; nothing when one of them says
/// another thing in the same place ([`swapped`]).
fn alike(one: &Sentence, other: &Sentence) -> f64 {
    let (rows, columns) = (one.ids.len(), other.ids.len());
    // How many words the two have in common from each place to their ends.
    let mut left = vec![vec![0_usize; columns + 1]; rows + 1];
    for r in (0..rows).rev() {
        for c in (0..columns).rev() {
            let both = one.ids[r] == other.ids[c];
            left[r][c] = if both { left[r + 1][c + 1] + 1 } else { left[r + 1][c].max(left[r][c + 1]) };
        }
    }
    // Between two words they share stands what each says there alone.
    let (mut at, mut from) = ((0, 0), (0, 0));
    while at.0 < rows && at.1 < columns {
        if one.ids[at.0] == other.ids[at.1] {
            if swapped(&one.words[from.0..at.0], &other.words[from.1..at.1]) {
                return 0.0;
            }
            at = (at.0 + 1, at.1 + 1);
            from = at;
        } else if left[at.0 + 1][at.1] >= left[at.0][at.1 + 1] {
            at.0 += 1;
        } else {
            at.1 += 1;
        }
    }
    if swapped(&one.words[from.0..], &other.words[from.1..]) {
        return 0.0;
    }
    count(left[0][0]) / count(rows.max(columns))
}

/// Whether two sentences say different things in one place: a word that carries something against another that does ("draw"
/// and "discard"), or your side against theirs. A word in another form ("hold", "holding") is the same one.
fn swapped(a: &[String], b: &[String]) -> bool {
    const YOURS: [&str; 4] = ["you", "your", "yours", "you're"];
    const THEIRS: [&str; 7] = ["they", "them", "their", "theirs", "opponent", "opponent's", "they're"];
    let has = |words: &[String], side: &[&str]| words.iter().any(|w| side.contains(&w.as_str()));
    if (has(a, &YOURS) && has(b, &THEIRS)) || (has(a, &THEIRS) && has(b, &YOURS)) {
        return true;
    }
    let carries = |words: &[String]| -> Vec<String> {
        words.iter().filter(|w| !SMALL.contains(&w.as_str())).map(|w| w.chars().take(STEM).collect()).collect()
    };
    let (a, b) = (carries(a), carries(b));
    !a.is_empty() && !b.is_empty() && !a.iter().any(|w| b.contains(w))
}

/// How many of a word's first letters are read when it is asked whether two are forms of one.
const STEM: usize = 4;
/// Words that carry nothing by themselves: another in their place says the same.
const SMALL: [&str; 72] = [
    "a", "an", "the", "this", "that", "these", "those", "it", "its", "it's", "he", "she", "you", "your", "yours",
    "you're", "they", "them", "their", "theirs", "they're", "we", "our", "us", "i", "is", "are", "was", "were", "be",
    "been", "being", "am", "do", "does", "did", "has", "have", "had", "will", "would", "can", "may", "might", "should",
    "gets", "get", "and", "but", "so", "or", "as", "of", "to", "in", "on", "at", "for", "with", "by", "from", "here",
    "there", "when", "which", "who", "because", "since", "really", "just", "very", "then",
];

fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// A word as it stands, and whether it is the first of its sentence.
struct Word<'a> {
    text: &'a str,
    first: bool,
}

fn split(sentence: &str) -> Vec<Word<'_>> {
    let mark = |c: char| !(c.is_alphanumeric() || matches!(c, '\'' | '\u{2019}' | '%' | '.' | ','));
    sentence
        .split(mark)
        .map(|w| w.trim_matches(['.', ',', '\'', '\u{2019}']))
        .filter(|w| !w.is_empty())
        .enumerate()
        .map(|(i, text)| Word { text, first: i == 0 })
        .collect()
}

/// Every sentence of [`WORDS`] words or more, in the book's order.
fn sentences(chapters: &[&Chapter]) -> Vec<Sentence> {
    let mut written: Vec<(usize, Said)> = Vec::new();
    for (chapter, c) in chapters.iter().enumerate() {
        for b in c.blocks().filter(|b| !matches!(b, Block::Abstract(_))) {
            let block = b.id();
            for text in book_checks::prose(b) {
                for s in book_checks::SENTENCE.split(&pen::clean(text)) {
                    let words = kotlin::trim(&s).to_string();
                    written.push((chapter, Said { chapter: c.title.clone(), block: block.clone(), words }));
                }
            }
        }
    }
    let capital = |w: &str| w.chars().next().is_some_and(char::is_uppercase);
    // "I" stands with a capital and is nobody's name.
    let names: HashSet<String> = written
        .iter()
        .flat_map(|(_, s)| split(&s.words).into_iter().filter(|w| !w.first && capital(w.text) && w.text != "I"))
        .map(|w| kotlin::lowercase(w.text))
        .collect();
    let mut known: HashMap<String, u32> = HashMap::new();
    let mut out = Vec::new();
    for (chapter, said) in written {
        let words = split(&said.words);
        if !(WORDS..=LONGEST).contains(&words.len()) {
            continue;
        }
        let low: Vec<String> = words.iter().map(|w| kotlin::lowercase(w.text)).collect();
        let is_name = |(w, low): &(&Word, &String)| capital(w.text) && names.contains(*low);
        let called: Vec<String> = words.iter().zip(&low).filter(is_name).map(|(_, low)| low.clone()).collect();
        let mut turns: Vec<String> = low.iter().filter_map(|w| turn(w)).collect();
        turns.sort_unstable();
        let mut id = |w: &String| {
            let next = u32::try_from(known.len()).unwrap_or(u32::MAX);
            *known.entry(w.clone()).or_insert(next)
        };
        let ids = low.iter().map(&mut id).collect();
        out.push(Sentence { chapter, said, words: low, ids, names: called, turns });
    }
    out
}

/// A word that changes what a sentence says though every other is the same: a number, by its value, or one of the words that
/// turn it round. None for any other.
fn turn(word: &str) -> Option<String> {
    const NUMBERS: [&str; 13] =
        ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    const ROUND: [&str; 37] = [
        "first", "second", "third", "last", "once", "twice", "half", "no", "not", "never", "none", "nothing",
        "neither", "nor", "without", "unless", "except", "before", "after", "out", "off", "more", "less", "fewer",
        "most", "least", "above", "below", "always", "rarely", "often", "only", "both", "either", "worse", "better",
        "against",
    ];
    if let Some(n) = NUMBERS.iter().position(|n| *n == word) {
        return Some(n.to_string());
    }
    if word.starts_with(|c: char| c.is_ascii_digit()) {
        return Some(word.to_string());
    }
    let no = word.ends_with("n't") || word.ends_with("n\u{2019}t") || word == "cannot";
    if no { Some("not".to_string()) } else { ROUND.contains(&word).then(|| word.to_string()) }
}
