//! `core/world/desk`: the World's desktop, pure. Its windows and the one reducer that moves them ([`desk_reducer`]), where
//! one opens and snaps, the focus rule, the Browser's tabs and addresses, the notices, the icons, and Ai's avatar: where it
//! goes ([`avatar_pilot`]), how it walks there ([`avatar_path`]) and what it says ([`avatar_status`]).
//!
//! Parity lanes: `world-geometry`, `world-desk`, `world-focus`, `world-tabs`, `world-address`, `world-notices`,
//! `world-avatar`, `world-path`, `world-status`, `world-icons`, `world-home`.

pub mod app_ref;
pub mod avatar_path;
pub mod avatar_pilot;
pub mod avatar_status;
pub mod avatar_target;
pub mod browser_tabs;
pub mod desk_codec;
pub mod desk_grid;
pub mod desk_model;
pub mod desk_placer;
pub mod desk_reducer;
pub mod desk_tidy;
pub mod focus_policy;
pub mod geometry;
pub mod page_lead;
pub mod snap_zones;
pub mod tab_strip;
pub mod tab_titles;
pub mod world_address;
pub mod world_home;
pub mod world_icons;
pub mod world_notices;
