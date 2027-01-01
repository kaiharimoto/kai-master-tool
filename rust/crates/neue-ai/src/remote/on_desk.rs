//! What runs on this desk, as a paired phone reaches it ([`Runs`]): the crews at work, the questions that wait, and Heavy Swarm
//! while its switch is on and it was started. A crew is begun by the window, which has the panel's conversation ([`Begins`]).

use std::sync::{Arc, OnceLock};

use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::remote::remote_feed::Ask;
use neue_core::ai::remote::remote_messages::Decide;
use neue_core::ai::swarm::keep::keep_journal::{JournalEntry, JournalOutcome};
use neue_core::ai::swarm::swarm_feed::SwarmFeed;
use neue_core::kotlin;
use neue_net::live::Stop;

use super::desk::{Go, Live, Reversed, Swarm, Waiting};
use super::standing::Runs;
use crate::crews::hosted::Stopped;
use crate::crews::reviews::Follows;
use crate::crews::running::Crews;
use crate::swarm::Swarms;
use crate::swarm::review::Said;

/// What the window does of it.
pub trait Begins: Follows {
    /// `AiState.startCrew(brief, profile)`: a new conversation whose first turn is the person's brief, its crew begun under
    /// `profile`.
    ///
    /// # Errors
    ///
    /// Why nothing was started: Ai answers now, or is off.
    fn begin(&self, brief: &str, profile: &RunProfile) -> Result<(), String>;

    /// `AiState.stopCrew(conversation)`'s first half: its orchestrator stopped where that is answering in the panel, which would else
    /// go on and start others (B1399). Come back from once it was.
    fn stops(&self, conversation: &str);

    /// The tray's questions, as the window last read them.
    fn asks(&self) -> Vec<Ask>;

    /// A phone's signed answer to one, taken by the window: come back from once it was, and what it does is done.
    ///
    /// # Errors
    ///
    /// Why it was not taken.
    fn decide(&self, answer: &Decide, device: &str) -> Result<String, String>;
}

/// This desk's own runs.
#[derive(Clone)]
pub struct OnDesk {
    crews: Crews,
    /// `h.swarm`, once it was started.
    swarms: Arc<OnceLock<Swarms>>,
    window: Arc<dyn Begins>,
}

impl std::fmt::Debug for OnDesk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OnDesk")
    }
}

impl OnDesk {
    /// `swarms` is given its value when Heavy Swarm is first started.
    #[must_use]
    pub fn new(crews: Crews, swarms: Arc<OnceLock<Swarms>>, window: Arc<dyn Begins>) -> Self {
        Self { crews, swarms, window }
    }
}

impl Follows for OnDesk {
    fn playbook(&self, book: &Playbook) -> Result<(), String> {
        self.window.playbook(book)
    }

    fn with_book(&self, deck: &str, step: &mut dyn FnMut()) {
        self.window.with_book(deck, step);
    }

    fn undone(&self, write: &CrewWrite) {
        self.window.undone(write);
    }
}

impl Runs for OnDesk {
    fn crews(&self) -> Vec<Live> {
        let app = self.crews.desk().0;
        let title = |conversation: &str| {
            let kept = app.session(conversation).map(|s| s.title);
            kept.filter(|title| !kotlin::is_blank(title))
        };
        let shown = self.crews.all_shown().into_iter();
        shown.map(|(conversation, crew)| Live { title: title(&conversation), conversation, crew }).collect()
    }

    fn waiting(&self) -> Vec<Waiting> {
        let rows = self.crews.tray().rows().into_iter();
        rows.map(|r| Waiting {
            cut: i32::try_from(kotlin::length(&r.whole)).unwrap_or(i32::MAX),
            conversation: r.conversation,
            id: r.id,
            who: r.who,
            title: r.title,
            detail: r.detail,
        })
        .collect()
    }

    fn reply(&self, question: &str, yes: bool) {
        self.crews.tray().reply(question, yes);
    }

    fn stop(&self, conversation: &str) {
        self.window.stops(conversation);
        self.crews.stop(conversation);
    }

    fn cancel(&self, conversation: &str, task: &str) {
        self.crews.cancel(conversation, task);
    }

    fn start(&self, brief: &str, profile: &RunProfile) -> Result<(), String> {
        self.window.begin(brief, profile)
    }

    fn asks(&self) -> Vec<Ask> {
        self.window.asks()
    }

    fn decide(&self, answer: &Decide, device: &str) -> Result<String, String> {
        self.window.decide(answer, device)
    }

    fn swarm(&self) -> Option<&dyn Swarm> {
        let on = self.crews.desk().0.prefs().heavy_swarm;
        self.swarms.get().filter(|_| on).map(|swarms| swarms as &dyn Swarm)
    }
}

/// A phone's word on a decision. It is never stopped: a phone waits for its answer.
fn outcome(keep: bool) -> JournalOutcome {
    if keep { JournalOutcome::Kept } else { JournalOutcome::Undone }
}

fn told(said: Result<String, Stopped>) -> String {
    said.unwrap_or_else(|Stopped| "Stopped.".to_string())
}

impl Swarm for Swarms {
    fn shown(&self) -> SwarmFeed {
        self.shown_feed().unwrap_or_default()
    }

    fn feed(&self) -> SwarmFeed {
        Self::feed(self)
    }

    fn journals(&self) -> Vec<(String, Vec<JournalEntry>)> {
        self.campaign_ids().into_iter().map(|id| (id.clone(), self.journal(&id))).collect()
    }

    fn has(&self, campaign: &str) -> bool {
        self.campaign(campaign).is_some()
    }

    fn agree(&self, (campaign, n): (&str, i32), device: &str, sampled: bool, print: &str) -> Result<String, String> {
        self.agree_signed(campaign, n, (device, sampled), print, &Stop::new())
    }

    fn reverse(&self, row: (&str, i32), keep: bool, by: Reversed<'_>) -> String {
        let said = Said { device: by.device, why: by.why, sampled: by.sampled };
        told(Self::reverse(self, row, outcome(keep), said, Some(by.print), &Stop::new()))
    }

    fn reverse_batch(&self, (campaign, ns): (&str, &[i32]), keep: bool, sampled: &[i32], by: Reversed<'_>) -> String {
        let who = (by.device, by.why);
        told(Self::reverse_batch(self, campaign, ns, outcome(keep), who, (by.print, sampled), &Stop::new()))
    }

    fn steer(&self, campaign: &str, deck: &str, target: &str, mark: &str, words: &str) -> String {
        Self::steer(self, campaign, deck, target, mark, words)
    }

    fn route(&self, campaign: &str, order: &str) -> String {
        Self::route(self, campaign, order)
    }

    fn class(&self, campaign: &str, class: &str, op: &str) -> String {
        Self::class(self, campaign, class, op)
    }

    fn go(&self, campaign: &str, to: Go) -> Result<(), String> {
        match to {
            Go::On => self.go_on(campaign),
            Go::Pause => self.pause(campaign),
            Go::Stop => self.stop(campaign),
        }
    }
}
