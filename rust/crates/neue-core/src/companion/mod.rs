//! The Duel Companion's logic (`docs/PHONE.md`, `docs/rust/R5.md`), ported from `:neue`'s `neue/companion/`: the match and
//! its round clock as they are kept ([`session`]), what its Cards page shows and finds ([`cards`]), and how a card's face
//! turns with the phone ([`tilt`]).
//!
//! Its Kotlin is not in `:core`, so no parity lane can call it. It is held as the crash journal's writer is
//! (`docs/rust/R5.md`, R5.2): `CompanionSessionTest` and `CompanionCardsTest` transcribed in `tests/companion.rs`, and the
//! Kotlin lines it was read from pinned in `neue-lanes/tests/companion_pins.rs`. What it calls of `:core` has lanes
//! (`card-index`, `device-tilt`, `lean-pose`).

pub mod cards;
pub mod session;
pub mod tilt;
