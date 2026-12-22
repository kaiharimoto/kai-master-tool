//! `core/world`: Ai World is R7.6's. Only what other slices read is here: the exact hand counter the Mapper's starter
//! odds count with ([`hand_math`]), what a matchup's games can say ([`match_math`]) and the normal curve
//! ([`world_stats`]).
//!
//! Parity lanes: `mapper-library`, `prep-odds`, `shootout-results`.

pub mod goals;
pub mod hand_math;
pub mod instruments;
pub mod match_math;
pub mod world_stats;
