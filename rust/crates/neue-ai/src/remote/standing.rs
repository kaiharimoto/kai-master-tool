//! What a phone reaches of this desk as it stands ([`App`]): the schedules, the reviews and the person's taps by their files,
//! what the window last said of itself, and the crews' own runs by whoever runs them ([`Runs`]: [`super::on_desk::OnDesk`], or [`NoneRuns`] where none run).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::crew::schedules::Schedule;
use neue_core::ai::feedback::{self, Tap};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::remote::remote_feed::Ask;
use neue_core::ai::remote::remote_messages::Decide;

use super::Files;
use super::desk::{App, Live, OpenDeck, Swarm, Waiting};
use crate::crews::reviews::{Follows, Reviews};
use crate::crews::running::Crews;
use crate::crews::schedules::Schedules;
use crate::crews::uuid;

/// What the window says of itself, for the threads that answer a phone.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Now {
    /// Whether Ai is on.
    pub ai_on: bool,
    /// The deck open in the builder, when it is a saved one.
    pub deck: Option<OpenDeck>,
    /// The Lounge's address; empty for none.
    pub address: String,
}

/// The crews' own runs, and what an undone write leaves to do.
pub trait Runs: Follows {
    /// The crews the panel shows.
    fn crews(&self) -> Vec<Live>;

    /// The questions waiting.
    fn waiting(&self) -> Vec<Waiting>;

    /// `TrayRow.reply(yes)`.
    fn reply(&self, question: &str, yes: bool);

    /// `Crews.stop(conversation)`.
    fn stop(&self, conversation: &str);

    /// `Crews.cancel(conversation, task)`.
    fn cancel(&self, conversation: &str, task: &str);

    /// `AiState.startCrew(brief, profile)`.
    ///
    /// # Errors
    ///
    /// Why nothing was started.
    fn start(&self, brief: &str, profile: &RunProfile) -> Result<(), String>;

    /// The tray's questions that wait.
    fn asks(&self) -> Vec<Ask>;

    /// A phone's signed answer to one of them.
    ///
    /// # Errors
    ///
    /// Why it was not taken.
    fn decide(&self, answer: &Decide, device: &str) -> Result<String, String>;

    /// Heavy Swarm, while its switch is on and it was started.
    fn swarm(&self) -> Option<&dyn Swarm>;
}

/// Said to a phone that would start what a window with no crews of its own cannot run.
pub const NOT_YET: &str = "This window was given nothing to run a swarm with.";

/// A desk that was given no crews.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoneRuns;

impl Follows for NoneRuns {
    fn playbook(&self, _: &Playbook) -> Result<(), String> {
        Err(NOT_YET.to_string())
    }

    /// Nothing here writes a book beside the person's own hand, which asks for the undo.
    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }

    fn undone(&self, _: &CrewWrite) {}
}

impl Runs for NoneRuns {
    fn crews(&self) -> Vec<Live> {
        Vec::new()
    }

    fn waiting(&self) -> Vec<Waiting> {
        Vec::new()
    }

    fn reply(&self, _: &str, _: bool) {}

    fn stop(&self, _: &str) {}

    fn cancel(&self, _: &str, _: &str) {}

    fn start(&self, _: &str, _: &RunProfile) -> Result<(), String> {
        Err(NOT_YET.to_string())
    }

    fn asks(&self) -> Vec<Ask> {
        Vec::new()
    }

    fn decide(&self, _: &Decide, _: &str) -> Result<String, String> {
        Err(NOT_YET.to_string())
    }

    fn swarm(&self) -> Option<&dyn Swarm> {
        None
    }
}

/// The desk as it stands.
pub struct Standing {
    files: Arc<dyn Files>,
    schedules: Schedules,
    reviews: Reviews,
    runs: Box<dyn Runs>,
    log: Box<dyn Fn(&str) + Send + Sync>,
    clock: fn() -> i64,
    now: Mutex<Now>,
    /// The crews that run here, whose reviews and schedules are then these: one hand on each of their files.
    crews: Option<Crews>,
}

impl std::fmt::Debug for Standing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Standing")
    }
}

impl Standing {
    /// The desk whose files are `files`, with what `runs` its crews; `log` is `DiagnosticLog.event`.
    #[must_use]
    pub fn new(
        files: Arc<dyn Files>,
        runs: Box<dyn Runs>,
        log: Box<dyn Fn(&str) + Send + Sync>,
        clock: fn() -> i64,
    ) -> Self {
        let (schedules, reviews) = (Schedules::new(Arc::clone(&files)), Reviews::new(Arc::clone(&files)));
        Self { files, schedules, reviews, runs, log, clock, now: Mutex::default(), crews: None }
    }

    /// The same, where `crews` run.
    #[must_use]
    pub fn over(mut self, crews: Crews) -> Self {
        self.crews = Some(crews);
        self
    }

    fn its_reviews(&self) -> &Reviews {
        self.crews.as_ref().map_or(&self.reviews, Crews::reviews)
    }

    fn its_schedules(&self) -> &Schedules {
        self.crews.as_ref().map_or(&self.schedules, Crews::schedules)
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The crews' writes, as this desk and its phones decide them: one keeper, so that no two decide one write at once.
    #[must_use]
    pub fn writes(&self) -> &Reviews {
        self.its_reviews()
    }

    /// `undo(conversation, n)`, whoever asks: `by`, when it was not the person's own hand.
    ///
    /// # Errors
    ///
    /// Why it stays as it is.
    pub fn take_back(&self, conversation: &str, n: i32, by: &str) -> Result<(), String> {
        self.its_reviews().undo_by(conversation, n, by, (&*self.runs, (self.clock)()))
    }

    /// What the window says of itself from now on.
    pub fn told(&self, now: Now) {
        *self.now() = now;
    }
}

impl App for Standing {
    fn ai_on(&self) -> bool {
        self.now().ai_on
    }

    fn crews(&self) -> Vec<Live> {
        self.runs.crews()
    }

    fn waiting(&self) -> Vec<Waiting> {
        self.runs.waiting()
    }

    fn reply(&self, question: &str, yes: bool) {
        self.runs.reply(question, yes);
    }

    fn schedules(&self) -> Vec<(Schedule, bool)> {
        self.its_schedules().standing()
    }

    fn pause(&self, schedule: &str, paused: bool) -> Result<(), String> {
        self.its_schedules().pause(schedule, paused)
    }

    fn confirm(&self, schedule: &str, print: &str) -> Result<(), String> {
        self.its_schedules().confirm_from_remote(schedule, print)?;
        (self.log)(&format!("Schedule {schedule} confirmed by the person, from a paired phone."));
        Ok(())
    }

    fn deck(&self) -> Option<OpenDeck> {
        self.now().deck.clone()
    }

    fn address(&self) -> String {
        self.now().address.clone()
    }

    fn stop(&self, conversation: &str) {
        self.runs.stop(conversation);
    }

    fn cancel(&self, conversation: &str, task: &str) {
        self.runs.cancel(conversation, task);
    }

    fn start(&self, brief: &str, profile: &RunProfile) -> Result<(), String> {
        self.runs.start(brief, profile)
    }

    fn reviews(&self, conversation: &str) -> Vec<CrewWrite> {
        self.its_reviews().of(conversation)
    }

    fn keep(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.its_reviews().keep(conversation, n, "")
    }

    fn undo(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.take_back(conversation, n, "")
    }

    /// `FeedbackStore.tap(target, kind, via)`.
    fn tap(&self, target: &str, kind: &str, via: &str) -> bool {
        if !feedback::KINDS.contains(&kind) || !feedback::known(target) {
            return false;
        }
        let Ok(id) = uuid() else { return false };
        let via = String::from_utf16_lossy(&via.encode_utf16().take(80).collect::<Vec<_>>());
        let tap = Tap { id, at: (self.clock)(), target: target.to_string(), kind: kind.to_string(), via };
        self.files.append(feedback::FILE, &format!("{}\n", feedback::line(&tap))).is_ok()
    }

    fn asks(&self) -> Vec<Ask> {
        self.runs.asks()
    }

    fn decide(&self, answer: &Decide, device: &str) -> Result<String, String> {
        self.runs.decide(answer, device)
    }

    fn swarm(&self) -> Option<&dyn Swarm> {
        self.runs.swarm()
    }
}
