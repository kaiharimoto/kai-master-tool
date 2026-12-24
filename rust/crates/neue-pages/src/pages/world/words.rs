//! The chat's markdown as the World draws it (`ai/ChatBlocks.kt`'s `MarkdownBlock`): in an app's words, a document of the
//! Library's and a page of the Browser's. **What Ai wrote, and what came from outside, is words alone.** Its headings, lists,
//! quotes and code are said here; the chat's own tables, charts and cards are drawn with an answer of Ai's (R7.8b), whose
//! drawing takes this one's place when it is brought over.

use neue_core::ai::text::chat_markdown::{self, Block, Inline};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::tokens::tokens;

use super::view::View;
use crate::shell::not_here;

/// What a line says, without how it is set.
fn plain(inlines: &[Inline]) -> String {
    let of = |inline: &Inline| match inline {
        Inline::Text(t) | Inline::Bold(t) | Inline::Italic(t) | Inline::Code(t) | Inline::Card(t) => t.clone(),
    };
    inlines.iter().map(of).collect()
}

impl View<'_> {
    /// `text`'s blocks, each a node.
    pub(super) fn markdown(&self, text: &str) -> Vec<Node> {
        chat_markdown::parse(text, false).iter().map(|block| self.block(block)).collect()
    }

    fn block(&self, block: &Block) -> Node {
        let kit = self.kit;
        let said = |inlines: &[Inline]| kit.words(&plain(inlines), false, false);
        let list = |items: Vec<(String, &Vec<Inline>)>| {
            let row = |(mark, words): (String, &Vec<Inline>)| {
                Node::row(self.px(8.0), Bias::START, vec![kit.words(&mark, false, true), said(words)])
            };
            Node::column(self.px(4.0), Bias::START, items.into_iter().map(row).collect())
        };
        let grid = &tokens().grid;
        match block {
            Block::Heading(_, words) => kit.words(&plain(words), true, false),
            Block::Paragraph(words) => said(words),
            Block::Quote(words) => said(words).with(Modifier::Padding(self.px(grid.gutter as f32), 0, 0, 0)),
            Block::Bullets(items) => list(items.iter().map(|item| ("\u{2013}".to_string(), item)).collect()),
            Block::Numbered(items, start) => {
                list(items.iter().zip(*start..).map(|(item, n)| (format!("{n:02}"), item)).collect())
            }
            Block::Code(text, _) => {
                let down = self.px((grid.unit * 2) as f32);
                kit.words(text, false, false).outside(vec![Modifier::FillMaxWidth, Modifier::Padding(0, down, 0, down)])
            }
            Block::Rule => Node::space().with(Modifier::Height(self.px(grid.line as f32 / 2.0))),
            _ => kit.words(&not_here("A table, a chart or cards among words"), false, true),
        }
    }
}
