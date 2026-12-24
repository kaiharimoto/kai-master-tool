//! Studying a course someone wrote, on screen (`ai/course`): the strip under the panel's head, what a study reads beside what
//! it writes, and the replays kept. The study itself is another part's, not here yet: what it keeps is read from its files,
//! and each thing that would start or stop one says so.

pub mod monitor;
pub mod replays;
pub mod strip;
pub mod studies;

pub use monitor::Monitor;
pub use studies::{Exam, Studies};
