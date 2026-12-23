//! `core/world`: Ai World, without its window and without an engine for its scripts. The world and its boards ([`world`],
//! [`world_show`], [`world_graph`]), the maths ([`hand_math`], [`match_math`], [`world_stats`]) and the
//! studies over it ([`instruments`]), what a script may ask ([`world_api`]), the desktop ([`desk`]) and
//! the apps Ai makes for it ([`apps`]).

pub mod apps;
pub mod card_text;
pub mod deck_instruments;
pub mod desk;
pub mod goals;
pub mod goldfish_instrument;
pub mod graph_layout;
pub mod hand_instruments;
pub mod hand_math;
pub mod instrument_form;
pub mod instruments;
pub mod match_math;
pub mod matchup_instrument;
mod study;
pub mod terminal_command;
#[allow(clippy::module_inception)]
pub mod world;
pub mod world_api;
pub mod world_codec;
pub mod world_graph;
pub mod world_limits;
pub mod world_prelude;
pub mod world_show;
pub mod world_stats;
