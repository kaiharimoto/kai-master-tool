//! The chat's markdown as the World draws it (`ai/AiChat.kt`'s `MarkdownBlock`): in Thoughts, an app's words, a document of the
//! Library's and a page of the Browser's, each drawn as an answer of Ai's is. **What Ai wrote, and what came from outside, is
//! words alone**: a card named in it opens by a press, and nothing else in it is pressed or done.

use neue_core::ai::text::chat_markdown;
use neue_kit::kit::Kit;
use neue_kit::layout::Node;

use super::view::View;
use crate::ai::answer::Sheet;
use crate::ai::cards::Names;
use crate::shell::App;

/// `text`'s blocks one under another, in `width` pixels; `names` are the cards the page's words have named.
pub(super) fn markdown((kit, app, names): (&Kit, &App, &Names), text: &str, width: i32) -> Node {
    let corner = |card: &_| app.builder.listed(card);
    let (pool, phone) = (&app.builder.cards, app.builder.form.phone());
    let sheet = Sheet { kit, pool, names, faces: &app.faces, corner: &corner, phone, pictured: true };
    sheet.blocks(&chat_markdown::parse(text, false), width.max(0))
}

impl View<'_> {
    /// The same as this page has it.
    pub(super) fn markdown(&self, text: &str, width: i32) -> Node {
        markdown((self.kit, self.app, &self.page.pictures.names), text, width)
    }
}
