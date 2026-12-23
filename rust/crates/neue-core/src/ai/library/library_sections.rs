//! `core/ai/library/LibrarySections.kt`: a document drawn lazily, split at its headings and then into blocks at paragraph
//! breaks. Every offset is in Kotlin's characters.
//!
//! Parity lane: `ai-library`.

use crate::ai::{text_of, units};
use crate::kotlin;

/// `LibrarySections.BLOCK`: a block's most characters.
pub const BLOCK: usize = 4 * 1024;

const LINE: u16 = 0x0a;
const RETURN: u16 = 0x0d;
const HASH: u16 = 0x23;
const SPACE: u16 = 0x20;

/// `LibrarySections.Section`: a heading and the blocks under it; the text before the first heading has level 0 and no title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The heading's words.
    pub title: String,
    /// How deep it is.
    pub level: usize,
    /// Where it starts.
    pub offset: usize,
    /// What is under it.
    pub blocks: Vec<Block>,
}

/// `LibrarySections.Block`: where a block starts in the document, and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Where it starts.
    pub offset: usize,
    /// Its text, at most [`BLOCK`] characters.
    pub text: String,
}

/// `LibrarySections.split(text)`.
#[must_use]
pub fn split(text: &str) -> Vec<Section> {
    let text = units(text);
    let mut out = Vec::new();
    let mut open = (String::new(), 0, 0);
    let mut body = 0;
    let mut close = |(title, level, offset): (String, usize, usize), from: usize, to: usize| {
        let blocks = blocks_of(&text, from, to);
        if !title.is_empty() || !blocks.is_empty() {
            out.push(Section { title, level, offset, blocks });
        }
    };
    let mut i = 0;
    loop {
        let end = text[i..].iter().position(|u| *u == LINE).map_or(text.len(), |n| i + n);
        if let Some((level, title)) = heading(&text[i..end]) {
            close(std::mem::replace(&mut open, (title, level, i)), body, i);
            body = text.len().min(end + 1);
        }
        if end >= text.len() {
            break;
        }
        i = end + 1;
    }
    close(open, body, text.len());
    out
}

/// A markdown heading: its level and its words, or none.
fn heading(line: &[u16]) -> Option<(usize, String)> {
    let level = line.iter().take_while(|u| **u == HASH).count();
    if level == 0 || level > 6 || line.get(level) != Some(&SPACE) {
        return None;
    }
    let words = text_of(&line[level + 1..]);
    Some((level, kotlin::trim(kotlin::trim(&words).trim_end_matches('#')).to_string()))
}

/// `LibrarySections.blocks(text, from, to)`: blocks of at most [`BLOCK`], broken at a blank line, else a line break, else cut.
#[must_use]
pub fn blocks(text: &str, from: usize, to: usize) -> Vec<Block> {
    blocks_of(&units(text), from, to)
}

fn blocks_of(text: &[u16], from: usize, to: usize) -> Vec<Block> {
    let breaks = |u: u16| u == LINE || u == RETURN;
    let mut out = Vec::new();
    let mut s = from;
    while s < to {
        // Blank lines between blocks are the breaks, not content.
        while s < to && breaks(text[s]) {
            s += 1;
        }
        if s >= to {
            break;
        }
        let mut e = to.min(s + BLOCK);
        if e < to {
            let line = |at: &usize| text[*at] == LINE;
            let blank = |at: &usize| line(at) && text.get(at + 1) == Some(&LINE);
            if let Some(at) = (s + 1..e).rev().find(blank).or_else(|| (s + 1..e).rev().find(line)) {
                e = at + 1;
            }
        }
        let kept = text[s..e].iter().rposition(|u| !breaks(*u)).map_or(s, |n| s + n + 1);
        if kept > s {
            out.push(Block { offset: s, text: text_of(&text[s..kept]) });
        }
        s = e;
    }
    out
}
