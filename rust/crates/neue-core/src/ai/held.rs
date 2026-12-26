//! `core/ai/HeldBackend.kt`: a model held to the person's settings as they stand at each step (B1334). A run lasts through a
//! night, and what it began under may have been changed since.

use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, PoisonError};

use super::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use super::queued::Queued;
use super::tool_tiers;
use crate::stored::generated::{AiConnection, AiPrefs, TierCeiling};

/// `AI_OFF`.
pub const AI_OFF: &str = "Ai was turned off.";
/// `REMOVED`.
pub const REMOVED: &str = "The connection it ran on was removed.";
/// `WEB_CLOSED`.
pub const WEB_CLOSED: &str =
    "It reached for the web by itself, which the settings no longer allow, so it was stopped there.";

/// `stopped(name, work)`: what is said as `name` is turned off with `work` going on: one sentence, or none when nothing was.
#[must_use]
pub fn stopped(name: &str, work: &[String]) -> Option<String> {
    let (last, before) = work.split_last()?;
    let and = if before.is_empty() { String::new() } else { format!("{} and ", before.join(", ")) };
    Some(format!("{name} is off, which stopped {and}{last}."))
}

/// `CampaignDecisions.cutOff(failure)`: whether a unit's end is no end of its work: Ai was turned off or its connection removed under it. It is
/// queued again with its draft, as one stopped with its campaign is.
#[must_use]
pub fn cut_off(failure: &str) -> bool {
    failure.starts_with(AI_OFF) || failure.starts_with(REMOVED)
}

/// Ai's settings as they stand now, for whoever works beside the window: told anew at every change of them.
#[derive(Debug, Clone, Default)]
pub struct Standing(Arc<Mutex<Option<Arc<AiPrefs>>>>);

impl Standing {
    /// The settings now; none before any were told.
    #[must_use]
    pub fn now(&self) -> Option<Arc<AiPrefs>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// They are `prefs` from now on.
    pub fn told(&self, prefs: &AiPrefs) {
        let mut now = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if now.as_deref() != Some(prefs) {
            *now = Some(Arc::new(prefs.clone()));
        }
    }
}

/// `TierCeiling.with`: `on` with a ceiling no looser than `more`.
#[must_use]
pub fn limited(mut on: AiConnection, more: &TierCeiling) -> AiConnection {
    let mine = &mut on.ceiling;
    mine.write = tool_tiers::stricter(&mine.write, &more.write);
    mine.outward = tool_tiers::stricter(&mine.outward, &more.outward);
    mine.destructive = tool_tiers::stricter(&mine.destructive, &more.destructive);
    on
}

/// `AiConnection.heldNow(prefs)`: `on` with a limit no looser than the one the person has set on it by now; one no longer kept
/// stays as it was.
#[must_use]
pub fn held_now(on: &AiConnection, prefs: &AiPrefs) -> AiConnection {
    let now = prefs.connections.iter().find(|c| c.id == on.id);
    now.map_or_else(|| on.clone(), |now| limited(on.clone(), &now.ceiling))
}

/// `ended`: why a model may be asked no more; none while it may.
pub type Ended = Box<dyn Fn() -> Option<String> + Send>;
/// `web`: whether the provider may still reach the web on its own side.
pub type Web = Box<dyn Fn() -> bool + Send>;

/// `HeldBackend(inner, ended, web)`: `inner` cut off where `ended` says why, and its own web only ever taken away by `web`.
pub struct HeldBackend<B> {
    /// `inner`.
    pub inner: B,
    /// `ended`.
    pub ended: Ended,
    /// `web`.
    pub web: Web,
    /// `webEnds`: the same, asked of an app that holds its web already and would be ended for it: only what the person
    /// tightened. None is [`Self::web`].
    pub web_ends: Option<Web>,
}

/// `reachesWeb(tool)`.
fn reaches_web(tool: &str) -> bool {
    matches!(tool.to_lowercase().replace('_', "").as_str(), "websearch" | "webfetch")
}

impl<B: ModelBackend> ModelBackend for HeldBackend<B> {
    fn runs_own_loop(&self) -> bool {
        self.inner.runs_own_loop()
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.inner.takes_queue_mid_run()
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let failed = |message: String| BackendEvent::Failed { message, auth: false, retryable: false };
        if let Some(why) = (self.ended)() {
            return emit(failed(why));
        }
        let (own_loop, given) = (self.inner.runs_own_loop(), request.server_web && (self.web)());
        let asked = TurnRequest { server_web: given, ..request.clone() };
        let (ended, web) = (&self.ended, self.web_ends.as_ref().unwrap_or(&self.web));
        let (mut began, mut why) = (false, None);
        let end = self.inner.turn(&asked, inbox, &mut |event| {
            let (mut whole, mut reaches) = (false, false);
            match &event {
                // An answer that is whole, or a failure, is told as it is.
                BackendEvent::Finished { .. }
                | BackendEvent::Failed { .. }
                | BackendEvent::Spent(_)
                | BackendEvent::Lost { usage: Some(_), .. } => whole = true,
                BackendEvent::TextDelta(_) | BackendEvent::ReasoningDelta(_) => began = true,
                // An app with a loop of its own has its web from its launch: it is ended where it reaches for it, and not before.
                BackendEvent::ToolSeen { name, .. } => {
                    (began, reaches) = (true, given && own_loop && reaches_web(name));
                }
                _ => {}
            }
            emit(event)?;
            if whole {
                return ControlFlow::Continue(());
            }
            why = ended().or_else(|| (reaches && !web()).then(|| WEB_CLOSED.to_string()));
            if why.is_some() { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        });
        let Some(why) = why else { return end };
        if began {
            emit(BackendEvent::Lost { usage: None, whole: false })?;
        }
        emit(failed(why))
    }
}
