//! What a course's study and its exam ask of the crews (`CourseStudies.run`, `CourseExams.start`): the deck's learning is held by
//! one at a time, so an exam, a sleep, a crew's worker and a study never write or read it beside each other; and with "Studies as
//! swarms" on, a study is one task of a crew of its own.

use std::any::Any;
use std::sync::Arc;

use neue_core::ai::chat::Usage;

use crate::tools::Until;
use crate::tools::crews::Agent;

/// What is held of a deck, for as long as this is kept.
pub type Holding = Box<dyn Any + Send>;

/// Where each round's use is told: whether it goes on.
pub type Spends = Arc<dyn Fn(&Usage) -> bool + Send + Sync>;

/// In whose name a study works.
pub struct Works {
    /// The task it is of its crew, which every call of its steps carries beside the study's own rule; none for one that is no
    /// crew's.
    pub agent: Option<Agent>,
    /// Ends whatever it waits for when it is stopped from its crew.
    pub until: Until,
    /// Where its rounds' use is told.
    pub spent: Spends,
}

/// How a study ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Studied {
    /// It ran to its end.
    Ran,
    /// It did not begin, and what it waits for: "The study waits: {why}."
    Waits(String),
    /// Why it broke off, was stopped from its crew or was ended by it, in the words the course is put on hold with: never read
    /// as a study that ran.
    Failed(String),
    /// It was stopped by its own `until`: whoever did it has kept how the course stands.
    Stopped,
}

/// The study itself, from its first step to its last.
pub type Body = Box<dyn FnOnce(Works) -> Result<(), String> + Send>;

/// Whoever holds what is learned.
pub trait Learns: Send + Sync {
    /// The exam of `course`, one at a time, holds what is learned of `deck` until it is let go of.
    ///
    /// # Errors
    ///
    /// What it waits for: "The exam waits: {why}."
    fn sits(&self, course: &str, deck: &str) -> Result<Holding, String>;
    /// `body`, a study of `course`, one of a deck and of a course at a time, called `title`, for `deck`, run to its end on this thread or its crew's; `until` ends it with
    /// whoever began it.
    fn studies(&self, course: &str, title: &str, deck: &str, until: &Until, body: Body) -> Studied;
}
