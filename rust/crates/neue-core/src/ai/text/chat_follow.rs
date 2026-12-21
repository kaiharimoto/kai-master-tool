//! `core/ai/text/ChatFollow.kt`: whether the conversation keeps up with Ai as it writes. It follows only a reader who
//! is already at the end.
//!
//! Parity lane: `ai-text`.

/// `ChatFollow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatFollow {
    following: bool,
}

impl ChatFollow {
    /// `ChatFollow(following)`.
    #[must_use]
    pub fn new(following: bool) -> Self {
        Self { following }
    }

    /// `following`.
    #[must_use]
    pub fn following(&self) -> bool {
        self.following
    }

    /// `readerScrolled(atEnd)`: the reader's own scroll came to rest.
    pub fn reader_scrolled(&mut self, at_end: bool) {
        self.following = at_end;
    }

    /// `sent()`: a message was sent.
    pub fn sent(&mut self) {
        self.following = true;
    }

    /// `shouldFollow(readerScrolling)`: only when following, and never under the reader's hand.
    #[must_use]
    pub fn should_follow(&self, reader_scrolling: bool) -> bool {
        self.following && !reader_scrolling
    }
}
