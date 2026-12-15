//! `core/search/TextMatching.kt`: names as the pool, its search and the banlists match them, and the typo-tolerant
//! score the pool's search gives each name for what was typed.
//!
//! Card names are full of punctuation players do not type ("Ash Blossom & Joyous Spring", "D/D/D Wave King"), so a
//! name is matched as its lower-case letters and digits, one space between words. Unit by unit, as Kotlin reads a
//! `String`: a character past U+FFFF is two units that are neither letters nor digits, so it is a space; and the
//! letters are JDK 21's ([`kotlin::is_letter_or_digit`]), not Rust's newer Unicode.

use crate::kotlin;

/// `TextMatching.normalize`: lower case, and every run of what is not a letter or a digit one space; no space at
/// either end.
#[must_use]
pub fn normalize(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut last_was_space = true;
    for unit in input.encode_utf16() {
        let lowered = kotlin::lowercase_char(unit);
        match char::from_u32(u32::from(lowered)) {
            Some(c) if kotlin::is_letter_or_digit(lowered) => {
                out.push(c);
                last_was_space = false;
            }
            _ if !last_was_space => {
                out.push(' ');
                last_was_space = true;
            }
            _ => {}
        }
    }
    // Kotlin trims; only the one space after the last word can be there to trim.
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// `TextMatching.tokenize`: the words of [`normalize`].
#[must_use]
pub fn tokenize(input: &str) -> Vec<String> {
    kotlin::split(&normalize(input), ' ').filter(|word| !word.is_empty()).map(String::from).collect()
}

/// `ArrayIndexOutOfBoundsException`: what Kotlin throws where [`edit_distance_at_most`] returns this. With a bound
/// near `Int.MAX_VALUE`, `i + max` wraps negative and the band's edge is written outside the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexOutOfBounds;

impl std::fmt::Display for IndexOutOfBounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the band's edge falls outside the row")
    }
}

impl std::error::Error for IndexOutOfBounds {}

/// `TextMatching.editDistanceAtMost`: the Levenshtein distance of `a` and `b` in UTF-16 units, given up as soon as it
/// is known to exceed `max`, and then `max + 1`. A negative `max` is 1.
///
/// Only the band within `max` of the diagonal is filled, as Kotlin fills it, cells outside it read as `max + 1`; the
/// arithmetic is an `Int`'s, wrapping.
pub fn edit_distance_at_most(a: &str, b: &str, max: i32) -> Result<i32, IndexOutOfBounds> {
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    banded(&a, &b, max)
}

/// A count of units as Kotlin's `Int` length.
fn int(len: usize) -> i32 {
    i32::try_from(len).unwrap_or(i32::MAX)
}

/// The cell at Kotlin's index `at` of `row`: an index below zero or past the end throws there.
fn cell(row: &mut [i32], at: i32) -> Result<&mut i32, IndexOutOfBounds> {
    usize::try_from(at).ok().and_then(|at| row.get_mut(at)).ok_or(IndexOutOfBounds)
}

/// [`edit_distance_at_most`] over units already taken apart.
fn banded(a: &[u16], b: &[u16], max: i32) -> Result<i32, IndexOutOfBounds> {
    if max < 0 {
        return Ok(1);
    }
    let (a_len, b_len) = (int(a.len()), int(b.len()));
    let gap = if a_len > b_len { a_len.wrapping_sub(b_len) } else { b_len.wrapping_sub(a_len) };
    if gap > max {
        return Ok(max.wrapping_add(1));
    }
    if a == b {
        return Ok(0);
    }
    if a.is_empty() {
        return Ok(b_len);
    }
    if b.is_empty() {
        return Ok(a_len);
    }
    let mut previous: Vec<i32> = (0..=b_len).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, unit) in (1..=a_len).zip(a) {
        *cell(&mut current, 0)? = i;
        let mut row_min = i;
        // Only the band within `max` of the diagonal can produce a result <= max.
        let from = 1.max(i.wrapping_sub(max));
        let to = b_len.min(i.wrapping_add(max));
        if from > 1 {
            *cell(&mut current, from - 1)? = max.wrapping_add(1);
        }
        let mut j = from;
        while j <= to {
            let same = usize::try_from(j - 1).ok().and_then(|at| b.get(at)) == Some(unit);
            let substitution = cell(&mut previous, j - 1)?.wrapping_add(i32::from(!same));
            let deletion = cell(&mut previous, j)?.wrapping_add(1);
            let insertion = cell(&mut current, j - 1)?.wrapping_add(1);
            let best = substitution.min(deletion).min(insertion);
            *cell(&mut current, j)? = best;
            row_min = row_min.min(best);
            j += 1;
        }
        if to < b_len {
            *cell(&mut current, to.wrapping_add(1))? = max.wrapping_add(1);
        }
        if row_min > max {
            return Ok(max.wrapping_add(1));
        }
        std::mem::swap(&mut previous, &mut current);
    }
    let result = *cell(&mut previous, b_len)?;
    Ok(if result > max { max.wrapping_add(1) } else { result })
}

/// The shortest query that may match with a typo, in UTF-16 units.
const MIN_FUZZY_LENGTH: i32 = 4;

/// `allowanceFor`: the typo budget a text earns by its length in units; short text is too ambiguous to guess at.
fn allowance_for(text: &[u16]) -> i32 {
    let length = int(text.len());
    if length >= 8 { 2 } else { i32::from(length >= MIN_FUZZY_LENGTH) }
}

/// The distance within a typo budget of two at most, which never writes outside a row.
fn distance(a: &[u16], b: &[u16], allowance: i32) -> i32 {
    banded(a, b, allowance).unwrap_or_else(|_| allowance.wrapping_add(1))
}

/// Whether `units` contains `part` as a run.
fn contains(units: &[u16], part: &[u16]) -> bool {
    part.is_empty() || units.windows(part.len()).any(|run| run == part)
}

/// `TextMatching.score`: an already normalised name against an already normalised query and its words; higher is
/// better, none is no match.
///
/// What was typed exactly (1000), what starts with it (900), a word that starts with it (800), what contains it (700),
/// every word of the query starting some word of the name (650); then, from four units on, a typo: the whole name
/// (520 less 40 an edit), one word (500 less 40 an edit), or every word of the query a word of the name (460). Lengths
/// are UTF-16 units, as Kotlin counts them.
#[must_use]
pub fn score(normalized_name: &str, query: &str, query_tokens: &[String]) -> Option<i32> {
    if query.is_empty() {
        return Some(0);
    }
    let name: Vec<u16> = normalized_name.encode_utf16().collect();
    let query: Vec<u16> = query.encode_utf16().collect();
    let tokens: Vec<Vec<u16>> = query_tokens.iter().map(|token| token.encode_utf16().collect()).collect();
    if name == query {
        return Some(1_000);
    }
    if name.starts_with(&query) {
        return Some(900);
    }
    let words: Vec<&[u16]> = name.split(|unit| *unit == u16::from(b' ')).collect();
    if words.iter().any(|word| word.starts_with(&query)) {
        return Some(800);
    }
    if contains(&name, &query) {
        return Some(700);
    }
    // Every word of the query must start some word of the name, in any order.
    if tokens.len() > 1 && tokens.iter().all(|token| words.iter().any(|word| word.starts_with(token))) {
        return Some(650);
    }
    // A typo only once the query is long enough for a fuzzy hit to be meant.
    if int(query.len()) < MIN_FUZZY_LENGTH {
        return None;
    }
    let allowance = allowance_for(&query);
    // The whole name first: it catches a typo in a query of several words.
    let whole_name = distance(&name, &query, allowance);
    if whole_name <= allowance {
        return Some(520 - whole_name * 40);
    }
    if tokens.len() <= 1 {
        // Against each word, not a cut of the name, which would cost an edit for its trailing space.
        let mut best = allowance + 1;
        for word in &words {
            if int(word.len()) + allowance < int(query.len()) {
                continue;
            }
            best = best.min(distance(word, &query, allowance));
            if best == 0 {
                break;
            }
        }
        return (best <= allowance).then(|| 500 - best * 40);
    }
    // Several words: every one must match some word, with its own budget.
    let every_token_matches = tokens.iter().all(|token| {
        let token_allowance = allowance_for(token);
        words.iter().any(|word| {
            if token_allowance == 0 {
                word.starts_with(token)
            } else {
                distance(word, token, token_allowance) <= token_allowance
            }
        })
    });
    every_token_matches.then_some(460)
}
