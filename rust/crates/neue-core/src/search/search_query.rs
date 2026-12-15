//! `core/search/SearchQuery.kt`: what was typed into the search, taken apart once.
//!
//! Quoted runs are phrases that must appear contiguous; the word still being typed matches as a prefix; and a scope
//! written into the query itself (`text:`, `effect:`, `name:`) outranks the caller's. The words are the pieces between
//! the quotes, normalised ([`text_matching::normalize`]), the longest first, by UTF-16 units as Kotlin counts them.

use std::cmp::Reverse;

use super::text_matching;
use crate::kotlin;

search_enum! {
    /// `SearchScope`: which half of a card the query is looking at.
    pub enum SearchScope {
        /// The names, as search has always read.
        Names = "NAMES",
        /// The printed text alone.
        Text = "TEXT",
        /// Both, the text's hits below every name's.
        All = "ALL",
    }
}

/// `SearchQuery.SCOPES`: the prefixes that name a scope, longest first so `effect:` is not read as `e:`.
const SCOPES: [(&str, SearchScope); 6] = [
    ("effect:", SearchScope::Text),
    ("text:", SearchScope::Text),
    ("name:", SearchScope::Names),
    ("t:", SearchScope::Text),
    ("e:", SearchScope::Text),
    ("n:", SearchScope::Names),
];

/// `SearchQuery`: the query's pieces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchQuery {
    /// The whole query normalised: lower-case words separated by single spaces.
    pub normalized: String,
    /// Every word of [`SearchQuery::normalized`], in order: what a name is scored against.
    pub tokens: Vec<String>,
    /// The quoted runs, each normalised, which must appear contiguous.
    pub phrases: Vec<String>,
    /// The finished words outside quotes, the longest first.
    pub words: Vec<String>,
    /// The word still being typed, or none when the query ends on a break.
    pub partial: Option<String>,
    /// A scope the query names itself.
    pub scope: Option<SearchScope>,
}

/// `startsWith(prefix, ignoreCase = true)` for an ASCII prefix, and what follows it: the text's first units compared
/// with the prefix's one by one, Java's way (`İ` and `ı` match `i`, `ſ` matches `s`).
fn after_prefix<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let wanted = prefix.chars().count();
    let mut ends = text.char_indices().map(|(at, _)| at).chain(std::iter::once(text.len()));
    let end = ends.nth(wanted)?;
    let head = text.get(..end)?;
    kotlin::equals_ignore_case(head, prefix).then(|| text.get(end..)).flatten()
}

impl SearchQuery {
    /// `isEmpty`: no word at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tokens.is_empty()
    }

    /// `termCount`: how many separate things the text has to satisfy.
    #[must_use]
    pub fn term_count(&self) -> usize {
        self.phrases.len() + self.words.len() + usize::from(self.partial.is_some())
    }

    /// `SearchQuery.parse`.
    #[must_use]
    pub fn parse(raw: &str) -> Self {
        let mut rest = kotlin::trim_start(raw);
        let mut scope = None;
        for (prefix, value) in SCOPES {
            if let Some(after) = after_prefix(rest, prefix) {
                scope = Some(value);
                rest = after;
                break;
            }
        }

        // Quoted runs and bare words. An unclosed quote closes at the end, so the query does not go blank the moment
        // the opening one is typed: the pieces between quotes alternate, bare first.
        let mut phrases = Vec::new();
        let mut words: Vec<String> = Vec::new();
        let mut quote_open = false;
        for (at, piece) in rest.split('"').enumerate() {
            quote_open = at % 2 == 1;
            let normalized = text_matching::normalize(piece);
            if normalized.is_empty() {
                continue;
            }
            if quote_open {
                phrases.push(normalized);
            } else {
                words.extend(kotlin::split(&normalized, ' ').map(String::from));
            }
        }

        // The trailing word is still being typed only when nothing closed it: no space, no quote, no punctuation.
        let open_ended = !quote_open && rest.encode_utf16().last().is_some_and(kotlin::is_letter_or_digit);
        let partial = if open_ended { words.pop() } else { None };

        let normalized = text_matching::normalize(rest);
        let tokens = kotlin::split(&normalized, ' ').filter(|word| !word.is_empty()).map(String::from).collect();
        // Longest first, stable: the most selective term rejects a card before the others cost a pass.
        words.sort_by_key(|word| Reverse(kotlin::length(word)));
        Self { normalized, tokens, phrases, words, partial, scope }
    }
}
