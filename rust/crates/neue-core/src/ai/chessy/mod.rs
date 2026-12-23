//! `core/ai/chessy`: Chessy, the cat girl who takes Ai's place: her pictures' boxes ([`chessy_pack`]), how they move
//! ([`chessy_rig`], [`chessy_warp`], [`chessy_lids`]), her moods ([`chessy_mood`], [`chessy_mood_blend`]), her mouth
//! ([`speech_text`]), how her words are set ([`chessy_type`], [`chessy_line`]) and voiced ([`chessy_voice`]), petting her
//! ([`chessy_amie`], [`toys`], [`gifts`]), her copies ([`chessy_crew`]) and the takeover ([`takeover`], [`takeover_horn`]).
//! Everything is worked out from a clock, a seed or a list of steps; nothing here draws or plays.
//!
//! Parity lanes: `chessy-amie`, `chessy-crew`, `chessy-gifts`, `chessy-moods`, `chessy-pack`, `chessy-rig`, `chessy-room`,
//! `chessy-speech`, `chessy-takeover`, `chessy-toys`, `chessy-warp`, `chessy-words` and `traced-art`.

// Short names are the ones the drawings and the physics use, a float is asked whether it is exactly what was set, and
// the middle of two numbers is half their sum, as Kotlin works it out.
#![allow(clippy::many_single_char_names, clippy::float_cmp, clippy::similar_names, clippy::manual_midpoint)]

#[allow(clippy::module_inception)] // `chessy/Chessy.kt`
pub mod chessy;
pub mod chessy_amie;
pub mod chessy_crew;
pub mod chessy_ears;
pub mod chessy_lids;
pub mod chessy_line;
pub mod chessy_mood;
pub mod chessy_mood_blend;
pub mod chessy_pack;
pub mod chessy_rig;
pub mod chessy_type;
pub mod chessy_voice;
pub mod chessy_warp;
pub mod gifts;
pub mod speech_text;
pub mod takeover;
pub mod takeover_horn;
pub mod toys;
