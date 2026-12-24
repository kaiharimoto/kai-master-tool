//! Ai beside every page (`neue/ai`): the panel, the conversation in it and what an answer is drawn as, the box, the queue and
//! what is behind More. What answers is a [`run::Run`], and nothing here is one.

pub mod answer;
pub mod cards;
pub mod chart;
mod context;
mod directory;
pub mod hands;
mod lazy;
mod living;
mod memory;
pub mod panel;
pub mod queue;
mod quick;
pub mod rows;
pub mod run;
mod scores;
pub mod setup;
mod state;
mod talk;
pub mod tune;
mod voice;

pub use state::{AiState, Standing};
pub use talk::{SCROLL, marked};
