//! Ai beside every page (`neue/ai`): so far what an answer is drawn as. The panel, its box and what runs come after it
//! (R7.8b).

pub mod answer;
pub mod cards;
pub mod chart;
mod context;
mod directory;
pub mod hands;
pub mod panel;
pub mod queue;
mod quick;
pub mod rows;
pub mod run;
mod state;
mod talk;

pub use state::{AiState, Standing};
pub use talk::SCROLL;
