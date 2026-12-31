//! `core/duel`: the duel simulator's model, physics and log (R4.1, `docs/perf/RUST-PLAN.md` §2).
//!
//! The table is [`state::DuelState`]; what can be done to it is [`action::DuelAction`]; the physics, which refuses only
//! what the table itself cannot hold, is [`rules`]; the log, a fold over actions with undo, redo and chance stamped in
//! on commit, is [`log`]. What each seat may see is [`view`], what it may do to a card it cannot see [`reach`].
//!
//! The pieces of later slices this needs are here as small as they go, each saying why: a seat's name in words
//! ([`text::words`]), how Ai's knowledge names a viewer ([`ai::brief`]), the engine's tag on an entry
//! ([`effects::card_script`]), what the table knows of a card ([`verbs`]), and the dice the log stores ([`dice`]). A
//! finished duel's record as it is stored is [`record`].
//!
//! Where Kotlin throws (a seat or a card a file names and the table does not hold), the port returns [`Thrown`].

pub mod action;
pub mod ai;
pub mod battle;
pub mod battle_sent;
pub mod card_map;
pub mod coach;
pub mod dice;
pub mod drop;
pub mod effects;
pub mod folds;
pub mod fork;
pub mod house_rulings;
pub mod ids;
#[cfg(test)]
mod kept;
pub mod log;
pub mod lounge;
pub mod mapper;
pub mod matches;
pub mod net;
pub mod opening;
pub mod provenance;
pub(crate) mod quick;
pub mod reach;
pub mod record;
pub mod replay;
pub mod rules;
pub mod search;
pub mod seats;
pub mod selection;
pub mod shared;
pub mod shortcut_asking;
pub mod shortcuts;
pub mod state;
pub mod tally;
pub mod text;
pub mod turn_start;
#[cfg(test)]
mod verb_lists;
pub mod verbs;
pub mod view;
pub mod voice;
pub mod word;

/// What Kotlin threw where the port returns an error: an index past a list's end, a card `getValue` did not find, or
/// a card that is its own material, which recursed until the stack ran out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thrown {
    /// What was thrown, in words.
    pub what: &'static str,
}

impl Thrown {
    /// `IndexOutOfBoundsException`.
    pub const INDEX: Self = Self { what: "an index out of bounds" };
    /// `NoSuchElementException`.
    pub const NO_SUCH_ELEMENT: Self = Self { what: "no such element" };
    /// `IllegalArgumentException`, of a number of cards below nought.
    pub const COUNT: Self = Self { what: "a count below nought" };
    /// `StackOverflowError`.
    pub const STACK: Self = Self { what: "the stack overflowed" };
    /// `IllegalArgumentException`: fewer than none taken of a list.
    pub const NEGATIVE: Self = Self { what: "a count below 0" };
    /// `NumberFormatException`.
    pub const NUMBER: Self = Self { what: "a number past an Int" };
}

impl std::fmt::Display for Thrown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.what)
    }
}

impl std::error::Error for Thrown {}
