//! The chat's markdown as the World draws it (`ai/AiChat.kt`'s `MarkdownBlock`): in Thoughts, an app's words, a document of the
//! Library's and a page of the Browser's, each drawn as an answer of Ai's is. **What Ai wrote, and what came from outside, is
//! words alone**: a card named in it opens by a press, and nothing else in it is pressed or done.

use neue_core::ai::text::chat_markdown;
use neue_kit::layout::Node;

use super::view::View;
use crate::ai::answer::Sheet;

impl View<'_> {
    /// `text`'s blocks one under another, in `width` pixels.
    pub(super) fn markdown(&self, text: &str, width: i32) -> Node {
        let sheet = Sheet {
            kit: self.kit,
            pool: &self.app.builder.cards,
            names: &self.page.names,
            faces: &self.app.faces,
            corner: &|card| self.app.builder.listed(card),
            phone: self.phone(),
        };
        sheet.blocks(&chat_markdown::parse(text, false), width.max(0))
    }
}
