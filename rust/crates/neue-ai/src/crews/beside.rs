//! What a crew asks a model beside its conversations: the check of a run's last answer, and what a tool asks of a model of its own (B1631,
//! B1632). Each call is in the crew's log as it is over, so that its budget has it when it is next read.

use std::ops::ControlFlow;
use std::sync::Arc;

use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Spent, TurnRequest};
use neue_core::ai::chat::Usage;
use neue_core::ai::crew::crew_log;
use neue_core::ai::queued::Queued;
use neue_core::stored::generated::AiConnection;

use super::cut_calls::{BESIDE, UNPRICED};
use super::running::{Crews, held, priced};
use crate::counted::{Calls, Counted};
use crate::traces::Clock;

/// A model whose calls are a crew's.
struct Beside {
    model: Box<dyn ModelBackend>,
    crews: Crews,
    conversation: String,
    /// The task it is asked for, or the root.
    from: String,
    on: AiConnection,
    clock: Arc<dyn Clock>,
}

impl ModelBackend for Beside {
    fn runs_own_loop(&self) -> bool {
        self.model.runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.model.takes_queue_mid_run()
    }

    fn held_to(&mut self, spent: &Spent) {
        self.model.held_to(spent);
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let (crews, conversation, from, on) = (&self.crews, &self.conversation, &self.from, &self.on);
        let whole = |used: &Usage| crews.beside_spent(conversation, from, &priced(used, on));
        // One nobody takes to its end is written by what counts it, a whole one that nobody heard among them.
        let cut = |used: &Usage, words: &str| {
            crews.logs(conversation, from, used, if words.is_empty() { BESIDE } else { words });
        };
        let model = Counted::new(&mut *self.model, on, self.clock.clone(), Calls::default());
        model.for_a_crew(cut).turn(request, inbox, &mut |event| {
            let (used, handed) = match &event {
                BackendEvent::Finished { usage, .. } => (usage.clone(), false),
                BackendEvent::Spent(used) | BackendEvent::Lost { usage: Some(used), .. } => (Some(used.clone()), true),
                _ => (None, false),
            };
            let goes_on = emit(event);
            if let Some(used) = used.filter(|_| handed || goes_on.is_continue()) {
                whole(&used);
            }
            goes_on
        })
    }
}

/// A run whose last answer is looked at, or is being put right: for as long as this is held it goes on, and nothing is told of it yet.
pub struct LookedAt {
    crews: Crews,
    conversation: String,
}

impl Drop for LookedAt {
    fn drop(&mut self) {
        let mut all = held(&self.crews.0.looked_at);
        if let Some(by) = all.get_mut(&self.conversation) {
            *by -= 1;
            if *by == 0 {
                all.remove(&self.conversation);
            }
        }
    }
}

impl Crews {
    /// The last answer of `conversation`'s run is looked at from here on, and what that and the answer put right by it cost is the run's: its
    /// report waits for it, or each call of theirs would be a report of its own.
    #[must_use]
    pub fn looked_at(&self, conversation: &str) -> LookedAt {
        *held(&self.0.looked_at).entry(conversation.to_string()).or_default() += 1;
        LookedAt { crews: self.clone(), conversation: conversation.to_string() }
    }

    /// `model` on `on`, each of its calls counted as one that `from` of `conversation`'s crew asked beside its own conversation; as it is where
    /// that has no crew to count for.
    #[must_use]
    pub fn beside(
        &self,
        (conversation, from): (&str, &str),
        on: &AiConnection,
        model: Box<dyn ModelBackend>,
        clock: Arc<dyn Clock>,
    ) -> Box<dyn ModelBackend> {
        if !self.counts(conversation, from) {
            return model;
        }
        let (conversation, from, on) = (conversation.to_string(), from.to_string(), on.clone());
        Box::new(Beside { model, crews: self.clone(), conversation, from, on, clock })
    }

    /// What a call asked beside `conversation`'s own used, by `from` of its crew.
    pub fn beside_spent(&self, conversation: &str, from: &str, used: &Usage) {
        self.logs(conversation, from, used, BESIDE);
    }

    /// The same of a video, `price` its list price where there is one: one that has none costs nothing there, as a plan's call does, since a
    /// budget in dollars could not be read any more, and one video would end a night's run. The log says so, and so does the crew's line.
    pub fn watched(&self, conversation: &str, from: &str, used: &Usage, price: Option<f64>) {
        let used = Usage { cost_usd: Some(price.unwrap_or(0.0)), ..used.clone() };
        self.logs(conversation, from, &used, if price.is_some() { BESIDE } else { UNPRICED });
    }

    /// Whether what `from` spends is a crew's: an agent's always, the root's in one the person started.
    fn counts(&self, conversation: &str, from: &str) -> bool {
        self.opened(conversation).is_some_and(|open| from != crew_log::ROOT || open.profile.is_some())
    }

    fn logs(&self, conversation: &str, from: &str, used: &Usage, words: &str) {
        if let Some(open) = self.opened(conversation).filter(|_| self.counts(conversation, from)) {
            open.crew.cut_call(from, used, words);
        }
    }

    /// Whether nothing is left of the budget of `conversation`'s crew, its run over or not. A plan's share is read as it is asked for, and is
    /// known here only once it is spent.
    #[must_use]
    pub fn is_spent(&self, conversation: &str) -> bool {
        self.opened(conversation)
            .filter(|open| open.profile.is_some())
            .is_some_and(|open| open.crew.limited().is_some() || open.crew.shown_used().is_some_and(|used| used >= 1.0))
    }

    /// The last answer of `conversation`'s run is looked at, and what comes of that is the run's too: an answer that puts it right is counted
    /// though the run is over. Until the conversation goes on ([`Self::goes_its_own_way`]).
    pub fn settles_with(&self, conversation: &str) {
        held(&self.0.settling).insert(conversation.to_string());
    }

    /// An answer is asked for that is no part of the run any more.
    pub fn goes_its_own_way(&self, conversation: &str) {
        held(&self.0.settling).remove(conversation);
    }

    /// Whether what the root of `conversation` answers now is its run's: that goes on, or the last answer of it is put right.
    #[must_use]
    pub(crate) fn of_a_run(&self, conversation: &str) -> bool {
        self.budgeted(conversation).is_some() || held(&self.0.settling).contains(conversation)
    }

    /// What the root spends once its run is over, where it is still that run's.
    pub(super) fn settled_with(&self, conversation: &str, used: &Usage) {
        if held(&self.0.settling).contains(conversation) {
            self.beside_spent(conversation, crew_log::ROOT, used);
        }
    }
}
