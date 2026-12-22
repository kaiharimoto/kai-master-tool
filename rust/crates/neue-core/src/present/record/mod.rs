//! `core/present/record`: a take, what happened while a presentation was recorded, and how it becomes a video: its
//! events and their replay ([`take`]), its clock and its log ([`take_clock`], [`take_log`]), the video's frames
//! ([`render_plan`]) and chapters ([`chapters`]), where takes live ([`take_paths`]), the camera's picture and names
//! ([`camera_fit`], [`camera_names`], [`synthetic_camera`]), the encoder and its pixels ([`encoder_pick`], [`yuv420`]),
//! its sound ([`wav`]), and how the emulator's walk judges one ([`take_rate`]).
//!
//! No camera, microphone, encoder or file is here.

pub mod camera_fit;
pub mod camera_names;
pub mod chapters;
pub mod encoder_pick;
pub mod render_plan;
pub mod synthetic_camera;
pub mod take;
pub mod take_clock;
pub mod take_log;
pub mod take_paths;
pub mod take_rate;
pub mod wav;
pub mod yuv420;
