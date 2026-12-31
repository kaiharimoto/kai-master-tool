//! `core/ai/playbook`: what Ai knows about how a deck is played, as data beside its guide. Its stored shape, its prints
//! and what makes an entry checked are in [`playbook`]; how it is written in [`playbook_edits`], what its entries are called in [`playbook_ids`], its card names read in
//! [`playbook_names`], how it is found in [`playbook_search`], what a lesson wrote in it in [`playbook_review`], what it says of a
//! matchup in [`matchup_words`], and its lines as the search reads them in
//! [`line_hints`]. Its numbers are held to what computed them in [`play_numbers`].
//!
//! A line is checked on the effects engine: its words read as cards ([`line_read`]), what a run found and what it does
//! to the entry ([`line_check`], [`line_reach`]), and the Mapper's library as a witness ([`mapper_corroboration`]). The
//! run itself waits for the goldfish's search (R6.6).
//!
//! Parity lanes: `ai-playbook`, `ai-line-read` and `ai-line-check`.

pub mod line_check;
pub mod line_hints;
pub mod line_reach;
pub mod line_read;
pub mod mapper_corroboration;
pub mod matchup_words;
pub mod own_line;
pub mod play_numbers;
#[allow(clippy::module_inception)]
pub mod playbook;
pub mod playbook_edits;
pub mod playbook_ids;
pub mod playbook_names;
pub mod playbook_review;
pub mod playbook_search;
mod siding_words;
mod spoken;
