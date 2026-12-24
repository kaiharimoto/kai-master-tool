//! `core/motion`: what moves a card. A card's face follows how a phone is tipped ([`device_tilt`]) through the pose it
//! leans in ([`lean_pose`]). Ai's avatar walks its path on one easing ([`family_ease`]) and follows a caret
//! ([`desk_lean`]). The builder at rest is [`zen`], and its groups' names [`zen_labels`]. The deck's lean toward the pointer
//! and a carried card's are R7.13's. How fast the window draws is [`frame_stats`]'s.

pub mod desk_lean;
pub mod device_tilt;
pub mod family_ease;
pub mod frame_stats;
pub mod lean_pose;
pub mod zen;
pub mod zen_labels;
