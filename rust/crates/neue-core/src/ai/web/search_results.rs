//! `core/ai/web/SearchResults.kt`, borrowed: a hit, which Yugipedia's own search answers with. Reading `DuckDuckGo`'s
//! page is the web tools' slice.
//!
//! Parity lane: `ai-rules`.

/// `SearchResults.Hit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// `title`.
    pub title: String,
    /// `url`.
    pub url: String,
    /// `snippet`, as plain text.
    pub snippet: String,
}
