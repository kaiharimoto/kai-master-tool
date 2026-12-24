//! Ai beside every page (`neue/ai`): the panel, the conversation in it and what an answer is drawn as, the box, the queue and
//! what is behind More. What answers is a [`run::Run`], and nothing here is one.

pub mod ablation;
pub mod answer;
pub mod cards;
pub mod chart;
mod context;
pub mod course;
pub mod crew;
pub mod crews;
pub mod demo;
mod directory;
pub mod eval_pictures;
pub mod exams;
mod feedback;
pub mod hands;
mod in_world;
pub mod interview;
pub(crate) mod joined;
pub mod lab;
mod lazy;
mod living;
mod memory;
mod offered;
pub mod panel;
pub mod pictures;
mod proposed;
pub mod queue;
mod quick;
pub mod recheck;
pub(crate) mod review;
pub mod rows;
pub mod run;
mod scores;
pub mod seminar;
pub mod setup;
mod state;
pub(crate) mod stored;
pub mod swarm;
mod talk;
mod trust;
pub mod tune;
pub(crate) mod usage;
pub mod video_key;
mod voice;

pub use state::{AiState, Standing};
pub use talk::{SCROLL, marked};
