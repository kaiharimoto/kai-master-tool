//! `core/duel/dice/DiceSim.kt`'s constants: the arena a throw is made in. The simulation itself is a later slice.

/// `ARENA_W`: the seat's arena across, in die edges.
pub(crate) const ARENA_W: f64 = 20.0;
/// `ARENA_D`: the seat's arena deep, in die edges.
pub(crate) const ARENA_D: f64 = 8.0;
/// `INNER`: how far past the field's far edge the far wall stands for a throw from before 1.1.9.
pub(crate) const INNER: f64 = 4.5;
/// `ACROSS`: the far wall of a throw across a two-seat table.
pub(crate) const ACROSS: f64 = 12.3;
