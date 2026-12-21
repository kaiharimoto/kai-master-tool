//! `core/ai/report`: the session report and the reader's guide are later slices. Borrowed: what `reader_guide`'s
//! schema offers and what the evidence ledger reads of its answers ([`book`]), and the guide sorted by its labels
//! ([`session_report`]), which memory reads.
//!
//! Parity lanes: `ai-catalogue`, `ai-evidence`, `ai-memory`.

pub mod book;
pub mod session_report;
