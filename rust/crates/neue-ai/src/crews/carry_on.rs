//! Crews that keep going (`AiCarryOn.kt`, G1): when a profiled crew's root ends an answer with budget left, the supervisor, the
//! app's code, cues it again while its plan or its profile's parts are open, or when it ran out of rounds in the middle of its
//! work: bounded by the budget, a stop after cues that change nothing, and a cap on cues. The cue is the app's turn, never the
//! person's words. And what a crew's root is told as the person starts it (`AiState.startCrew`).

use std::thread;
use std::time::Duration;

use neue_core::ai::ai_tools;
use neue_core::ai::chat::{AiSession, ChatTurn, Role};
use neue_core::ai::crew::crew_carry_on::{self as core, Ended, Next};
use neue_core::ai::crew::crew_review::{KEPT, UNDONE};
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::crew::schedules;
use neue_core::ai::tool_tiers::{self, ToolTier};
use neue_core::kotlin;

use super::running::{Crews, Panel, held, kind};

/// `CUE_DELAY_MS`: a moment after the answer lands, so that it is read before the next turn.
const CUE_DELAY: Duration = Duration::from_millis(1_500);

/// `ChannelThread.writes(turns)`: the writes they made that went through: a tool of Changes or Deleting whose result was no
/// error.
fn writes(turns: &[ChatTurn]) -> i64 {
    let results = || turns.iter().flat_map(ChatTurn::tool_results);
    let calls = turns.iter().flat_map(ChatTurn::tool_uses).filter(|call| {
        let changes = |tier: ToolTier| matches!(tier, ToolTier::Write | ToolTier::Destructive);
        ai_tools::named(&call.name)
            .is_some_and(|spec| tool_tiers::tiers_of(spec, Some(&call.input)).into_iter().any(changes))
            && !results().any(|r| r.is_error && r.id == call.id)
    });
    i64::try_from(calls.count()).unwrap_or(i64::MAX)
}

/// How a root's answer ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Answered {
    /// It ran out of rounds.
    pub out_of_steps: bool,
    /// The person stopped it.
    pub stopped: bool,
    /// It ended in an error.
    pub failed: bool,
}

impl Crews {
    /// `workDone(s)`: the changes that landed in a conversation so far, counted by code: its own writes that went through and
    /// its crew's not undone. Never agents started or ended: one that only looks would count as progress for ever.
    #[must_use]
    pub fn work_done(&self, session: &AiSession) -> i64 {
        let crew = self.reviews().of(&session.id).iter().filter(|w| w.state != UNDONE).count();
        writes(&session.turns).saturating_add(i64::try_from(crew).unwrap_or(i64::MAX))
    }

    /// `keptWork(s)`: its crew's writes kept, and nothing else.
    #[must_use]
    pub fn kept_work(&self, conversation: &str) -> i64 {
        let kept = self.reviews().of(conversation).iter().filter(|w| w.state == KEPT).count();
        i64::try_from(kept).unwrap_or(i64::MAX)
    }

    /// `finish`'s end for a crew's root: cued to carry on (`carryOn`), or its run over once no agent works, and why.
    pub fn root_answered(&self, session: &AiSession, how: Answered) {
        if let Some(why) = self.carry_on(session, how) {
            self.root_done(&session.id, Some(&why));
        }
    }

    /// None when the supervisor cued the root to carry on; else why the crew's run ends, which its log keeps.
    fn carry_on(&self, session: &AiSession, how: Answered) -> Option<String> {
        let (app, conversation) = (&self.0.app, session.id.as_str());
        let Some(crew) = self.budgeted(conversation) else { return Some(core::DONE.to_string()) };
        // One refused as it began is over before the window has said that its conversation is the panel's: it ended in its error.
        if !how.failed && app.panel_is(conversation) == Panel::Elsewhere {
            return Some("its conversation was no longer the one in the panel".to_string());
        }
        let parts = self.profile_of(conversation).map(|profile| profile.sanitised().parts).unwrap_or_default();
        let ended = Ended {
            out_of_steps: how.out_of_steps,
            budget_left: !crew.is_over() && crew.limited().is_none(),
            stopped: how.stopped,
            failed: how.failed,
        };
        let memo = held(&self.0.memos).get(conversation).copied().unwrap_or_default();
        let about = [format!("crew:{conversation}")];
        match core::next(&parts, &app.plan(conversation), ended, self.work_done(session), memo) {
            Next::End { why, reason } => {
                held(&self.0.memos).remove(conversation);
                if let Some(why) = why {
                    let line = format!("crew {conversation}: {why}");
                    app.event(&line);
                    app.tell(kind::NOTICE, &line, &about);
                }
                Some(reason)
            }
            Next::Cue { words, memo } => {
                held(&self.0.memos).insert(conversation.to_string(), memo);
                app.event(&format!(
                    "crew {conversation}: the supervisor cued its root to carry on (cue {})",
                    memo.cues
                ));
                let (crews, to) = (self.clone(), conversation.to_string());
                let cue = move || {
                    thread::sleep(CUE_DELAY);
                    // Nothing is cued past a stop meanwhile.
                    let still = crews.0.app.panel_is(&to) == Panel::Idle && crews.budgeted(&to).is_some();
                    if !still {
                        let why = "the supervisor's cue found the crew stopped or another conversation open";
                        crews.root_done(&to, Some(why));
                    } else if !crews.0.app.cue(&to, &words) {
                        crews.root_done(&to, Some("the supervisor's cue could not be sent"));
                    }
                };
                match thread::Builder::new().name("neue-crew-cue".into()).spawn(cue) {
                    Ok(_) => None,
                    Err(_) => Some("the supervisor's cue could not be sent".to_string()),
                }
            }
        }
    }

    /// Whether a conversation stands in the middle of an answer: its last turn is words or results nobody answered yet, or calls
    /// nobody ran. None for one that is not kept.
    pub(super) fn root_cut_off(&self, conversation: &str) -> Option<bool> {
        let session = self.0.app.session(conversation)?;
        let last = session.turns.last()?;
        // A scheduled run's brief is answered by nobody there: its agent's report is all that comes.
        if last.by == schedules::BY {
            return Some(false);
        }
        Some(last.role != Role::Assistant || !last.tool_uses().is_empty())
    }

    /// `resumeRoot(conversation)`: a crew taken up again after the app closed under it: its root's own answer was cut off too.
    /// Cued to carry on when its profile goes on by itself and its conversation is the panel's and idle; else Claude is told,
    /// and it waits for the conversation to be opened.
    pub(super) fn resume_root(&self, conversation: &str) {
        let app = &self.0.app;
        if !self.profile_of(conversation).is_some_and(|profile| profile.sanitised().resume) {
            return;
        }
        if self.root_cut_off(conversation) != Some(true) {
            return;
        }
        if app.panel_is(conversation) != Panel::Idle {
            let words = format!(
                "swarm {conversation}'s root was cut off when the app closed: open its conversation in the panel to carry it on"
            );
            app.tell(kind::NOTICE, &words, &[format!("crew:{conversation}")]);
            return;
        }
        let (crews, to) = (self.clone(), conversation.to_string());
        let _ = thread::Builder::new().name("neue-crew-cue".into()).spawn(move || {
            thread::sleep(CUE_DELAY);
            if crews.0.app.panel_is(&to) == Panel::Idle {
                let words = "The app closed while you were answering, and your swarm was taken up again: carry on where you were.";
                crews.0.app.cue(&to, &core::lead(words));
            }
        });
    }
}

/// `startCrew(brief, profile, by)`: what the root of a crew the person starts is told: what it is, what it may change, and that
/// its writes are reviewed. `deck` names a deck by its id; `by` is who started it when it was not the person's own hand.
#[must_use]
pub fn opening(brief: &str, profile: &RunProfile, by: Option<&str>, deck: &dyn Fn(&str) -> Option<String>) -> String {
    // Who asked: the person's own Start, or Claude at their desk acting for them.
    let asker = by.map_or("the person started".to_string(), |by| format!("Claude started for the person ({by})"));
    let sane = profile.sanitised();
    let plan = if sane.parts.is_empty() {
        String::new()
    } else {
        let parts: Vec<String> = sane.parts.iter().enumerate().map(|(n, p)| format!("{}. {p}", n + 1)).collect();
        format!(
            " Its parts: {} Keep your plan with todo_write and mark each part [x], in its own words, once it is done: the run goes on while one is open.",
            parts.join(" ")
        )
    };
    // Said so that the root plans for it: the host and the engine hold it.
    let inside = if sane.inside_only {
        " It reads nothing from outside the app: no web, rulings, community lists, course pages or provider search; work from the app and the person's words."
    } else {
        ""
    };
    format!(
        "{}\n\n(A swarm run {asker}, under '{}' with a budget of {}. It may change {}; your writes and your agents' are kept for the person's review (Keep or Undo), and one made after reading outside the app waits for a Keep.{inside} Split the work among agents with agent_spawn where parts can go at once, join their reports, and answer.{plan})",
        kotlin::trim(brief),
        profile.name,
        profile.budget.words(),
        profile.may_change(deck),
    )
}
