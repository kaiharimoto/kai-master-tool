//! `core/ai/text`: how Ai's words are drawn. Its markdown read into blocks ([`chat_markdown`]) and kept while a reply
//! streams ([`markdown_memo`]), its charts ([`chat_chart`]), a table fitted to the chat ([`table_fit`]), whether the
//! chat follows the reader ([`chat_follow`]), and labels in capitals that keep a name ([`micro_caps`]).
//!
//! Parity lane: `ai-text`.

pub mod chat_chart;
pub mod chat_follow;
pub mod chat_markdown;
pub mod markdown_memo;
pub mod micro_caps;
pub mod table_fit;
