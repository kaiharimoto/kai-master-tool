//! Studying a course someone wrote, on screen (`ai/course`): the strip under the panel's head, what a study reads beside what
//! it writes, and the replays kept. The study itself is [`crate::study`]: what a press asks of it is asked there.

pub mod monitor;
pub mod replays;
pub mod strip;
pub mod studies;

pub use studies::Studies;
