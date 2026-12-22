//! `core/present/edit`: every change to a presentation as a pure function ([`present_edits`], [`editor_edits`]), undo
//! over whole values ([`edit_history`]), styled words edited as plain text ([`rich_text`]), and a box moved, sized,
//! turned, snapped and lined up ([`transform`], [`snap`], [`align`]) in the editor's view ([`slide_zoom`]).

pub mod align;
pub mod edit_history;
pub mod editor_edits;
pub mod present_edits;
pub mod rich_text;
pub mod slide_zoom;
pub mod snap;
pub mod transform;
