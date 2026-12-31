//! `CrewSeat.kt` (O.5c): an Ai vs Ai seat whose every cue runs as a `match-seat` task of its match's crew: seen in the crew's
//! block, stopped by its Stop, on its clock. Only the running is the crew's: the seat is as it was, handed exactly its own
//! cue's words and its own seat's tools, and nothing else. The task claims nothing, runs under no profile, and a match's crew
//! is never kept as history, so a seat's reasoning reaches neither the other seat nor another device.

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::chat::Usage;
use neue_core::ai::crew::agent_role;
use neue_core::duel::matches::ai_match::{CueResult, Cut, MatchPlayer};
use neue_net::live::Stop;

use super::running::Crews;

/// A seat run under its match's crew.
pub struct CrewSeat {
    inner: Box<dyn MatchPlayer>,
    crews: Crews,
    crew: String,
    seat: usize,
    ends: Arc<dyn Fn() + Send + Sync>,
}

impl std::fmt::Debug for CrewSeat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CrewSeat").field("crew", &self.crew).field("seat", &self.seat).finish_non_exhaustive()
    }
}

/// `CrewSeat.crewOf(match)`: a match's crew.
#[must_use]
pub fn crew_of(of: &str) -> String {
    format!("{}{of}", agent_role::MATCH_CREW)
}

impl CrewSeat {
    /// `inner`, the seat `seat` of the match called `of`; `ends` cuts short the cue it is in, as its crew's Stop does.
    #[must_use]
    pub fn new(
        inner: Box<dyn MatchPlayer>,
        crews: Crews,
        of: &str,
        seat: usize,
        ends: Arc<dyn Fn() + Send + Sync>,
    ) -> Self {
        Self { inner, crews, crew: crew_of(of), seat, ends }
    }
}

impl MatchPlayer for CrewSeat {
    /// The cue is played here, on the thread that asks, since the seat's own table is this thread's; the task stands for it,
    /// from its turn in the lane to its end.
    fn cue(&mut self, text: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut> {
        let (began, begins) = channel::<Stop>();
        let (over, ends) = channel::<Option<Result<String, String>>>();
        let (crews, crew, until) = (self.crews.clone(), self.crew.clone(), Stop::new());
        let (brief, stop, cut) = (format!("Seat {}: its move", self.seat + 1), until.clone(), over.clone());
        let task = thread::spawn(move || {
            crews.code_task(
                (&crew, None),
                (&agent_role::seat(), &brief),
                move |task| {
                    let _also = task.stop.also(move || drop(cut.send(None)));
                    let _ = began.send(task.stop.clone());
                    ends.recv().ok().flatten().unwrap_or_else(|| Err("The check was stopped.".to_string()))
                },
                &stop,
            )
        });
        let ran = || task.join().unwrap_or_else(|_| Err("the seat's task did not run".to_string()));
        let failed = |why: String| Ok(CueResult { failed: Some(why), ..CueResult::default() });
        // Let go of unused, it was never begun: refused, or stopped while it waited its turn.
        let Ok(stopped) = begins.recv() else {
            return failed(ran().err().unwrap_or_else(|| "the seat's task did not run".to_string()));
        };
        // The crew's Stop may come as this cue ends by itself: it then ends nothing, and above all not the next one.
        let plays = Arc::new(Mutex::new(true));
        let (end, still) = (self.ends.clone(), plays.clone());
        let also = stopped.also(move || {
            let still = still.lock().unwrap_or_else(PoisonError::into_inner);
            if *still {
                end();
            }
        });
        let result = self.inner.cue(text, tools);
        *plays.lock().unwrap_or_else(PoisonError::into_inner) = false;
        drop(also);
        if stopped.stopped() {
            return failed(ran().err().unwrap_or_else(|| "The check was stopped.".to_string()));
        }
        match result {
            Ok(result) => {
                let _ = over.send(Some(Ok(result.failed.clone().unwrap_or_else(|| "played".to_string()))));
                let _ = ran();
                Ok(result)
            }
            Err(Cut::Threw(why)) => {
                let _ = over.send(Some(Err(why.clone())));
                failed(ran().err().unwrap_or(why))
            }
            // Cut short from outside: its task stops with it.
            Err(cut) => {
                until.stop();
                let _ = ran();
                Err(cut)
            }
        }
    }

    fn spent_in_cue(&self) -> Usage {
        self.inner.spent_in_cue()
    }
}
