//! `core/ai/lab/LabStart.kt`: where a trial's runs start. What a run wrote over the book it was handed (`own`, `added`,
//! `before`) waits for the book, R6.2's.
//!
//! Parity lane: `harness-lab`.

/// `LabStart.BOOK`: a read-only copy of the deck's own book.
pub const BOOK: &str = "book";
/// `LabStart.EMPTY`: an empty book.
pub const EMPTY: &str = "empty";
/// `LabStart.ALL`.
pub const ALL: &[&str] = &[BOOK, EMPTY];
