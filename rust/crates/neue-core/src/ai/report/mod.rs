//! `core/ai/report`: the reader's guide ([`book`]), and the one-page guide it grew from ([`reader_guide`]), whose lines,
//! roles and siding the book still keeps. The session report is a later slice; of it only the guide sorted by its labels
//! ([`session_report`]) stands here, which memory reads.
//!
//! Parity lanes: `guide-book`, `guide-facts`, `guide-home`, `guide-names`, `guide-review`, `guide-style`,
//! `guide-suggestions`, `guide-writer`; `ai-memory` for the labels.

pub mod book;
pub mod reader_guide;
pub mod session_report;
