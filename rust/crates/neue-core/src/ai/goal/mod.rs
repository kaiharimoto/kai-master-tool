//! The goal record (`docs/IMPROVEMENTS.md` 127): what is being worked towards for a deck, kept on disk and read by everybody who
//! works for it: a crew, a campaign, a schedule, Claude at the desk and the phone.
//!
//! - [`record`]: the shape, `ai/goals/<deck>.json`, how it is read and written, and who may write what of it.
//! - [`asked`]: which goals were set on this device.
//! - [`judge`]: whether a piece of work moved a goal, and what comes next. Code alone, from what was proven; never from what
//!   a model says of its own work.
//! - [`chapters`]: when a chapter of the guide says something new.
//! - [`manager`]: a run that goes from goal to goal, and what its orchestrator is told after each piece of work.
//! - [`merge`]: two devices' records made one.
//!
//! The Kotlin app has none of it, and leaves the file as it is.

pub mod asked;
pub mod chapters;
pub mod judge;
pub mod manager;
pub mod merge;
pub mod needs;
pub mod record;
