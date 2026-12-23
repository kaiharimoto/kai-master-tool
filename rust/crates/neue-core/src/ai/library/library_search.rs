//! `core/ai/library/LibrarySearch.kt`: searching the Library by walking it, not by an index. Each document is read in
//! windows, line by line, a hit being a line that holds every term; a line longer than a window is searched in pieces that
//! overlap. Everything is in Kotlin's characters, so an offset is Kotlin's and a pair cut by a window is put together again.
//!
//! Parity lane: `ai-library`.

use std::sync::LazyLock;

use super::library_catalog::LibraryDoc;
use super::{LibraryFiles, LibraryReader};
use crate::ai::{text_of, units};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `LibrarySearch.WINDOW`: characters read at a time.
pub const WINDOW: usize = 64 * 1024;
/// `LibrarySearch.MAX_HITS`.
pub const MAX_HITS: usize = 500;
/// `LibrarySearch.SHOWN`: a hit's line as shown, at most this many characters round its first match.
pub const SHOWN: usize = 240;
/// `LibraryQuery.MIN_LENGTH`.
pub const MIN_LENGTH: usize = 2;

const LINE: u16 = 0x0a;
const SPACE: u16 = 0x20;

static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("\"([^\"]*)\"", false));
static OPEN_QUOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new("\"[^\"]*\"?", false));

/// `LibraryQuery.Term`: lowercase words joined by single spaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    /// The words.
    pub text: String,
    /// Whether the last may be the start of a longer one.
    pub prefix: bool,
    seek: Vec<u16>,
}

impl Term {
    fn new(text: String, prefix: bool) -> Self {
        Self { seek: units(&text), text, prefix }
    }
}

/// `LibraryQuery`: a search as typed: words matched whole, the last one as a prefix, a quoted run of words as one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryQuery {
    /// Its terms, each once.
    pub terms: Vec<Term>,
}

/// A text's words, in small letters: broken at anything that is neither letter nor number to a regular expression.
fn words(text: &str) -> Vec<String> {
    let broken = |c: char| !kotlin::is_letter_code_point(u32::from(c)) && !kotlin::is_number_code_point(u32::from(c));
    text.split(broken).filter(|w| !w.is_empty()).map(kotlin::lowercase).collect()
}

impl LibraryQuery {
    /// `LibraryQuery.parse(q)`: none when it has nothing to look for.
    #[must_use]
    pub fn parse(q: &str) -> Option<Self> {
        let runs = QUOTED.find_all(q).into_iter().map(|m| words(m.group(1)).join(" "));
        let mut all: Vec<Term> = runs.filter(|r| !r.is_empty()).map(|r| Term::new(r, false)).collect();
        let loose = words(&OPEN_QUOTE.replace(q, " "));
        // A pair's second half is no letter, so a query that ends in one is a word finished.
        let typing = q.encode_utf16().last().is_some_and(kotlin::is_letter_or_digit);
        let last = loose.len().wrapping_sub(1);
        all.extend(loose.into_iter().enumerate().map(|(i, w)| Term::new(w, typing && i == last)));
        if all.iter().map(|t| t.seek.len()).sum::<usize>() < MIN_LENGTH {
            return None;
        }
        let mut terms: Vec<Term> = Vec::new();
        for t in all {
            if !terms.contains(&t) {
                terms.push(t);
            }
        }
        Some(Self { terms })
    }

    /// `longest`: the longest term, in characters.
    #[must_use]
    pub fn longest(&self) -> usize {
        self.terms.iter().map(|t| t.seek.len()).max().unwrap_or(0)
    }
}

/// `LibraryHit`: the document, where its line starts, the line as shown, and each term's match in it, from its first
/// character to past its last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryHit {
    /// The document.
    pub doc: LibraryDoc,
    /// Where the line starts in it.
    pub offset: i64,
    /// The line, cut round the match when it is long.
    pub line: String,
    /// Each term's match.
    pub ranges: Vec<(usize, usize)>,
}

/// `LibrarySearch.walk(files, docs, query, limit, cancelled, onHit)`: searches `docs` in order, giving `on_hit` each hit as it
/// is found; the number of hits. `cancelled` is asked between windows, after every hit and every few thousand lines.
pub fn walk(
    files: &dyn LibraryFiles,
    docs: &[LibraryDoc],
    query: &LibraryQuery,
    limit: usize,
    cancelled: &mut dyn FnMut() -> bool,
    on_hit: &mut dyn FnMut(LibraryHit),
) -> usize {
    let mut hits = 0;
    let mut buf = vec![0; WINDOW];
    for doc in docs {
        if hits >= limit || cancelled() {
            break;
        }
        let Some(mut reader) = files.reader(&doc.path) else { continue };
        let mut one = Walk { doc, query, limit: limit - hits, hits: 0, lines: 0, cancelled, on_hit };
        one.read(reader.as_mut(), &mut buf);
        hits += one.hits;
    }
    hits
}

/// One document's walk.
struct Walk<'a> {
    doc: &'a LibraryDoc,
    query: &'a LibraryQuery,
    limit: usize,
    hits: usize,
    lines: usize,
    cancelled: &'a mut dyn FnMut() -> bool,
    on_hit: &'a mut dyn FnMut(LibraryHit),
}

/// Characters as an offset.
fn offset(n: usize) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

impl Walk<'_> {
    /// Tests a line; whether to go on. A match that starts at `before` or past it waits for the piece it is whole in.
    fn test(&mut self, line: &[u16], at: i64, before: Option<usize>) -> bool {
        // Asked every few thousand lines too, not only between windows: short lines that never hit would otherwise run on.
        self.lines += 1;
        if self.lines.is_multiple_of(0x1000) && (self.cancelled)() {
            return false;
        }
        let Some(ranges) = match_line(line, self.query) else { return true };
        if before.is_some_and(|b| ranges[0].0 >= b) {
            return true;
        }
        (self.on_hit)(hit(self.doc, at, line, ranges));
        self.hits += 1;
        self.hits < self.limit && !(self.cancelled)()
    }

    fn read(&mut self, reader: &mut dyn LibraryReader, buf: &mut [u16]) {
        let overlap = self.query.longest() * 2 + 16;
        let mut carry: Vec<u16> = Vec::new();
        let mut carry_at = 0;
        let mut at = 0;
        loop {
            if (self.cancelled)() {
                return;
            }
            let Some(n) = reader.read(buf) else { break };
            let mut s = 0;
            while s < n {
                let Some(e) = buf[s..n].iter().position(|u| *u == LINE).map(|i| s + i) else {
                    if carry.is_empty() {
                        carry_at = at + offset(s);
                    }
                    carry.extend_from_slice(&buf[s..n]);
                    if carry.len() > WINDOW {
                        // Longer than a window: search what is held, and keep its end for a match across the cut.
                        let done = carry.len() - overlap.min(carry.len());
                        if !self.test(&carry, carry_at, Some(done)) {
                            return;
                        }
                        carry_at += offset(done);
                        carry.drain(..done);
                    }
                    break;
                };
                if carry.is_empty() {
                    if !self.test(&buf[s..e], at + offset(s), None) {
                        return;
                    }
                } else {
                    carry.extend_from_slice(&buf[s..e]);
                    if !self.test(&carry, carry_at, None) {
                        return;
                    }
                    carry.clear();
                }
                s = e + 1;
            }
            at += offset(n);
        }
        if !carry.is_empty() {
            self.test(&carry, carry_at, None);
        }
    }
}

fn hit(doc: &LibraryDoc, offset: i64, line: &[u16], ranges: Vec<(usize, usize)>) -> LibraryHit {
    if line.len() <= SHOWN {
        return LibraryHit { doc: doc.clone(), offset, line: text_of(line), ranges };
    }
    let first = ranges.iter().map(|r| r.0).min().unwrap_or(0);
    let start = first.saturating_sub(SHOWN / 3).min(line.len() - SHOWN);
    let shifted = ranges.into_iter().filter(|r| r.0 >= start && r.1 <= start + SHOWN);
    LibraryHit {
        doc: doc.clone(),
        offset,
        line: text_of(&line[start..start + SHOWN]),
        ranges: shifted.map(|r| (r.0 - start, r.1 - start)).collect(),
    }
}

/// `LibrarySearch.matchLine`: each term's first match in `line`, or none when a term is not there.
fn match_line(line: &[u16], query: &LibraryQuery) -> Option<Vec<(usize, usize)>> {
    query.terms.iter().map(|t| find(line, t)).collect()
}

/// `LibrarySearch.find`: a term as a run of whole words in `line`: from where to past where, or none.
fn find(line: &[u16], term: &Term) -> Option<(usize, usize)> {
    let first = *term.seek.first()?;
    let mut s = 0;
    while s < line.len() {
        if !word(line[s]) {
            s += 1;
            continue;
        }
        if small(line[s]) == first
            && let Some(end) = match_at(line, s, term)
        {
            return Some((s, end));
        }
        while s < line.len() && word(line[s]) {
            s += 1;
        }
    }
    None
}

/// Where a term matched at `from` ends, or none.
fn match_at(line: &[u16], from: usize, term: &Term) -> Option<usize> {
    let mut t = from;
    for wanted in &term.seek {
        if *wanted == SPACE {
            if word(*line.get(t)?) {
                return None;
            }
            while !word(*line.get(t)?) {
                t += 1;
            }
        } else {
            let unit = *line.get(t)?;
            if !word(unit) || small(unit) != *wanted {
                return None;
            }
            t += 1;
        }
    }
    let goes_on = !term.prefix && line.get(t).is_some_and(|u| word(*u));
    (!goes_on).then_some(t)
}

/// Whether a unit is part of a word. The plain ones are answered without the table: every character of a library is asked.
fn word(unit: u16) -> bool {
    match u8::try_from(unit) {
        Ok(b) if b.is_ascii() => b.is_ascii_alphanumeric(),
        _ => kotlin::is_letter_or_digit(unit),
    }
}

/// A unit in small letters.
fn small(unit: u16) -> u16 {
    match u8::try_from(unit) {
        Ok(b) if b.is_ascii() => u16::from(b.to_ascii_lowercase()),
        _ => kotlin::lowercase_char(unit),
    }
}
