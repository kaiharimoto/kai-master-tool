//! `core/audio`: sound made in code, no audio files shipped: the building blocks and the takeover's sounds ([`synth`]), the
//! petting mode's ([`pet_sounds`]) and the takeover's whole soundtrack ([`takeover_sound`]). Samples in, samples out; nothing
//! here reaches a speaker.
//!
//! Every sound is worked out in doubles through `sin`, `exp`, `pow` and `tanh`, whose last place is each system's own, so
//! samples are held near Kotlin's rather than bit for bit. Two things are decided from such a sample, and a system's maths
//! could turn one that stands on the edge: the step a crushed buzz is cut to ([`synth::Synth::buzz`]), and the whole number a
//! sample becomes in the end ([`synth::pcm16`], [`pet_sounds::PetMix::fill`]).
//!
//! Parity lanes: `sounds` and `soundtrack`.

// Short names are the ones the filters' own formulas use.
#![allow(clippy::many_single_char_names, clippy::similar_names, clippy::manual_midpoint)]

pub mod pet_sounds;
pub mod synth;
pub mod takeover_sound;
