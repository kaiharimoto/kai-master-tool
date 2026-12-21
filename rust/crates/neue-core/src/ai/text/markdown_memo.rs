//! `core/ai/text/MarkdownMemo.kt`: [`super::chat_markdown::parse`] for a reply that grows. While it streams only its
//! end changes, so the blocks before the last place a block begins afresh, outside any code fence, are kept and only
//! what follows is read again. The answer is always the whole parse's.
//!
//! Parity lane: `ai-text`.

use crate::ai::{take, units};
use crate::kotlin;

use super::chat_markdown::{self, Block};

/// `MarkdownMemo`.
#[derive(Debug, Clone, Default)]
pub struct MarkdownMemo {
    head: String,
    head_blocks: Vec<Block>,
    head_fenced: bool,
    streamed: bool,
}

impl MarkdownMemo {
    /// `MarkdownMemo()`.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// `parse(text, streaming)`.
    pub fn parse(&mut self, text: &str, streaming: bool) -> Vec<Block> {
        if text.contains('\r') {
            self.reset();
            return chat_markdown::parse(text, streaming);
        }
        if streaming != self.streamed || !text.starts_with(&self.head) {
            self.reset();
            self.streamed = streaming;
        }
        let rest = text[self.head.len()..].to_string();
        let mut marks: Vec<(usize, usize)> = Vec::new();
        let tail = chat_markdown::blocks(&rest, streaming, Some(&mut marks));
        let mut all = self.head_blocks.clone();
        all.extend(tail.iter().cloned());
        if !marks.is_empty() {
            self.advance(&rest, &tail, &marks);
        }
        all
    }

    fn advance(&mut self, rest: &str, tail: &[Block], marks: &[(usize, usize)]) {
        let lines: Vec<&str> = rest.split('\n').collect();
        let mut fenced = self.head_fenced;
        let mut offset = 0usize;
        let mut line = 0usize;
        let mut best: Option<(usize, usize)> = None;
        let mut best_offset = 0usize;
        let mut best_fenced = false;
        for m in marks {
            while line < m.0 {
                if kotlin::trim(lines[line]).starts_with("```") {
                    fenced = !fenced;
                }
                offset += kotlin::length(lines[line]) + 1;
                line += 1;
            }
            if !fenced {
                best = Some(*m);
                best_offset = offset;
                best_fenced = fenced;
            }
        }
        let Some(at) = best else { return };
        self.head.push_str(&take(rest, best_offset.min(units(rest).len())));
        self.head_blocks.extend(tail[..at.1].iter().cloned());
        self.head_fenced = best_fenced;
    }

    fn reset(&mut self) {
        self.head.clear();
        self.head_blocks.clear();
        self.head_fenced = false;
    }
}
