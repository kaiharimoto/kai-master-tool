//! `core/duel/ai`: what Ai reads and may do at a duel. The table in words as a seat may see it ([`brief`]), every move a
//! seat may make now ([`duel_moves`]), the position its playbook is asked about ([`duel_position`]), its guide, combos and
//! playbook cut to size ([`duel_guide`]), what it watches for ([`duel_triggers`]), what it may never say aloud
//! ([`secrets`]), a networked table's refusal ([`ai_table`]), the log's cue ([`cue`]), and a deck's combos recorded
//! ([`combo_recorder`]) and played out ([`combos`]).
//!
//! **Hidden stays hidden.** Every word here comes through its seat's `DuelView` or `DuelSight`: the same table with its
//! hidden cards dealt otherwise gives the same words.

pub mod ai_table;
pub mod brief;
pub mod combo_recorder;
pub mod combos;
pub mod cue;
pub mod duel_guide;
pub mod duel_moves;
pub mod duel_position;
pub mod duel_triggers;
pub mod secrets;
pub mod strength;
