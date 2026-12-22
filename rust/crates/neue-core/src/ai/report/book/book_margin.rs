//! `core/ai/report/book/BookMargin.kt`: what a mode of the reader's margin shows beside each block: its number, its state
//! and the marks the person steers with. Heavy Swarm fills it from its stores and the painters only read it; nothing of it
//! is kept in the book.

/// `BookMargin.State`: where a block stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Kept in the book.
    Kept,
    /// A draft waiting for the person.
    Draft,
    /// Written by code rather than by Ai.
    Code,
}

/// `BookMargin.Entry`: one block's margin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its number as the swarm counts it, "3.2.4".
    pub number: String,
    /// Where it stands.
    pub state: State,
    /// The marks the person left on it.
    pub steers: Vec<String>,
}

/// `BookMargin`: with neither function given, `BookMargin.None`, every reader's until there is a feed.
pub trait BookMargin {
    /// `of(blockId)`: the margin beside a block.
    fn of(&self, _block_id: &str) -> Option<Entry> {
        None
    }

    /// `present`: whether there is anything to show, and so whether the mode is offered.
    fn present(&self) -> bool {
        false
    }
}

/// `BookMargin.None`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoMargin;

impl BookMargin for NoMargin {}
