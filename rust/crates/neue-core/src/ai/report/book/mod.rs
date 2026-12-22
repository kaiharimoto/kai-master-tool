//! `core/ai/report/book`: the book Ai writes and the person reads, without its drawing. Its model ([`guide_book`],
//! [`guide_home`], [`key_tagline`]), the numbers worked out for it ([`guide_facts`], [`lookups`]), the writer's one way in
//! ([`reader_guide_tool`], [`book_writer`], [`book_checks`], [`book_prose`]) and its reading in pages ([`guide_pages`]), what a
//! run changed ([`book_review`]), its names, references and terms, and what the person keeps beside it: marks and
//! decisions ([`book_notes`], [`guide_review`]) and Editor Suggestions ([`book_suggestions`], [`suggestions_tool`]).
//!
//! The layout and the painters are a later slice's: of theirs only what a writer's check reads stands here, [`book_math`]'s
//! reading of a formula, a chart's limits and the names of the visuals ([`book_checks`]), and `Pen.clean`.

pub mod book_checks;
pub mod book_freshness;
pub mod book_glossary;
pub mod book_math;
pub mod book_notes;
pub mod book_prose;
pub mod book_refs;
pub mod book_review;
pub mod book_style;
pub mod book_suggestions;
pub mod book_upgrade;
pub mod book_writer;
pub mod guide_book;
pub mod guide_card_index;
pub mod guide_facts;
pub mod guide_home;
pub mod guide_pages;
pub mod guide_review;
pub mod key_tagline;
pub mod lookups;
mod pen;
pub mod reader_guide_tool;
pub mod review_record;
pub mod suggestions_tool;
pub mod write_brief;
