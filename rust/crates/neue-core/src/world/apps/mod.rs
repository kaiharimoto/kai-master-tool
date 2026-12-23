//! `core/world/apps`: the apps Ai makes for its World, without the engine that runs them. An app's manifest and state
//! ([`app_codec`]), the tree its screen is drawn from ([`ui_tree`]), the events it is sent ([`app_events`]), what bounds
//! it ([`app_limits`]) and what an engine must answer ([`app_runner`]).
//!
//! Parity lanes: `world-apps`, `world-ui`, `world-prelude`.

pub mod app_codec;
pub mod app_events;
pub mod app_limits;
pub mod app_manifest;
pub mod app_prelude;
pub mod app_runner;
pub mod ui_node;
pub mod ui_tree;
