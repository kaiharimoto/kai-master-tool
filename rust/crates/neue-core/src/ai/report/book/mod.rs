//! `core/ai/report/book`: the book Ai writes and the person reads, without its drawing. Its model ([`guide_book`],
//! [`guide_home`], [`key_tagline`]), the numbers worked out for it ([`guide_facts`], [`lookups`]), the writer's one way in
//! ([`reader_guide_tool`], [`book_writer`], [`book_checks`], [`book_prose`]) and its reading in pages ([`guide_pages`]), what a
//! run changed ([`book_review`]), its names, references and terms, and what the person keeps beside it: marks and
//! decisions ([`book_notes`], [`guide_review`]) and Editor Suggestions ([`book_suggestions`], [`suggestions_tool`]).
//!
//! And its drawing: what a picture is made of ([`ink`]), the grid and the words set on it ([`book_grid`], [`pen`],
//! [`book_marks`]), the charts, formulas and visuals ([`book_charts`], [`book_math`], [`book_visuals`]).

pub mod book_charts;
pub mod book_checks;
pub mod book_flow;
pub mod book_freshness;
pub mod book_glossary;
pub mod book_grid;
pub mod book_html;
pub mod book_kinds;
pub mod book_margin;
pub mod book_marks;
pub mod book_math;
pub mod book_notes;
pub mod book_pdf;
pub mod book_prose;
pub mod book_refs;
pub mod book_review;
pub mod book_slides;
pub mod book_style;
pub mod book_suggestions;
pub mod book_upgrade;
pub mod book_visuals;
pub mod book_writer;
pub mod chapter_past;
pub mod engine_layout;
pub mod glossary_symbols;
pub mod guide_aloud;
pub mod guide_book;
pub mod guide_card_art;
pub mod guide_card_index;
pub mod guide_card_links;
pub mod guide_deck_fit;
pub mod guide_facts;
pub mod guide_home;
pub mod guide_methodology_html;
pub mod guide_over;
pub mod guide_pages;
pub mod guide_quoted;
pub mod guide_reading_html;
pub mod guide_review;
pub mod ink;
pub mod key_tagline;
pub mod lookups;
pub mod own_kept;
pub mod own_words;
pub mod pdf_ink;
pub mod pen;
pub mod read_back;
pub mod reader_guide_tool;
pub mod review_record;
pub mod said_again;
pub mod suggestions_tool;
pub mod svg_ink;
pub mod write_brief;
