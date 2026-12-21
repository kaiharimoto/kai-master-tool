//! `core/motion`: what moves a card. A card's face follows how a phone is tipped ([`device_tilt`]) through the pose it
//! leans in ([`lean_pose`]). The deck's lean toward the pointer, a carried card's and zen's are R7's.

pub mod device_tilt;
pub mod lean_pose;
