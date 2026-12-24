//! `core/ai/avatar`: Ai's face. Its shape as traced ([`avatar_geometry`]), its eyes ([`eye_shape`]), its twenty faces
//! ([`expression`]), the manga marks round it ([`avatar_marks`]), the rig that moves it all by a clock ([`avatar_rig`]),
//! which face it wears ([`ai_mood`]) and how it answers a hand ([`avatar_play`]). Nothing here draws.
//!
//! Parity lanes: `traced-art`, `avatar-faces`, `avatar-rig` and `avatar-mood`.

// Short names are the ones the drawings and the physics use, a float is asked whether it is exactly what was set, and
// the middle of two numbers is half their sum, as Kotlin works it out.
#![allow(clippy::many_single_char_names, clippy::float_cmp, clippy::similar_names, clippy::manual_midpoint)]

pub mod ai_mood;
pub mod avatar_geometry;
pub mod avatar_marks;
pub mod avatar_play;
pub mod avatar_rig;
pub mod expression;
pub mod eye_shape;

pub use expression::Expression;
