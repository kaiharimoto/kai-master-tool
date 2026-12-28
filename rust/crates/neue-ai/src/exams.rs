//! Test scores' runs (`AiEval.kt`): a set of questions asked of a connection, one after another ([`crate::scores`]), as often as
//! each is to be.
//!
//! A run has a thread of its own and goes to its end whatever is on show. Stopped, what it had graded stands, marked so.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::thread;

use neue_core::ai::agent_loop::{ModelBackend, ToolRunner};
use neue_core::ai::chat::Usage;
use neue_core::ai::eval::{EvalItem, EvalRun, EvalSet, Graded, ItemOutcome};
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;

use crate::scores::{Asker, Drawing, Ending, Why};
use crate::traces::Traces;

/// How a run is begun.
pub struct Sitting {
    /// The set.
    pub set: EvalSet,
    /// How many times each of its questions is asked.
    pub tries: i32,
    /// The connection it is asked of.
    pub connection: AiConnection,
    /// The settings as they stand now.
    pub prefs: AiPrefs,
    /// The model, its requests ended by [`Self::stop`].
    pub model: Box<dyn ModelBackend + Send>,
    /// Every tool there is.
    pub tools: Vec<ToolSpec>,
    /// What runs them.
    pub runner: Box<dyn ToolRunner + Send>,
    /// Where each question's run is traced.
    pub traces: Traces,
    /// The cards the checker is told of.
    pub cards: Arc<CardIndex>,
    /// What draws a decklist's picture.
    pub draws: Arc<Drawing>,
    /// Ends it.
    pub stop: Stop,
    /// Called, from its thread, when [`Exam::told`] has something.
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for Sitting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sitting").field("set", &self.set.id).finish_non_exhaustive()
    }
}

/// What a run tells, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// So many of its questions are graded.
    Graded(usize),
    /// It is over, and what was graded, to be kept: none when nothing was.
    Over(Option<Box<EvalRun>>),
}

/// A run under way. Let go of, it stops.
#[derive(Debug)]
pub struct Exam {
    told: Receiver<Told>,
    stop: Stop,
    over: bool,
}

impl Exam {
    /// One begun on a thread of its own.
    ///
    /// # Errors
    ///
    /// No thread could be had, in words.
    pub fn begin(sitting: Sitting) -> Result<Self, String> {
        let (to, told) = channel();
        let stop = sitting.stop.clone();
        let made = thread::Builder::new().name("neue-ai-scores".into()).stack_size(64 << 20);
        made.spawn(move || sitting.all(&to)).map_err(|why| format!("The questions could not be asked: {why}"))?;
        Ok(Self { told, stop, over: false })
    }

    /// What it has told since, the oldest first. It never waits.
    pub fn told(&mut self) -> Option<Told> {
        if self.over {
            return None;
        }
        let told = match self.told.try_recv() {
            Ok(told) => told,
            Err(TryRecvError::Empty) => return None,
            // Its thread died: what it had is gone with it, and it is over all the same.
            Err(TryRecvError::Disconnected) => Told::Over(None),
        };
        self.over = matches!(told, Told::Over(_));
        Some(told)
    }

    /// It is to stop: what it graded comes with [`Told::Over`].
    pub fn stop(&self) {
        self.stop.stop();
    }
}

impl Drop for Exam {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

impl Sitting {
    /// `startEval`'s work.
    fn all(mut self, to: &Sender<Told>) {
        self.model = Box::new(Ending(self.model, self.stop.clone(), Why::default()));
        let clock = self.traces.clock();
        let started = clock.now();
        let items = std::mem::take(&mut self.set.items);
        let (mut outcomes, mut usage) = (Vec::new(), Usage::default());
        for item in &items {
            let Some(outcome) = self.item(item, &mut usage) else { break };
            outcomes.push(outcome);
            let _ = to.send(Told::Graded(outcomes.len()));
            (self.wake)();
        }
        let run = (!outcomes.is_empty()).then(|| {
            Box::new(EvalRun {
                set: self.set.id.clone(),
                connection: self.connection.id.clone(),
                model: self.connection.model.clone(),
                at: started,
                tries: self.tries,
                stopped_early: outcomes.len() < items.len(),
                items: outcomes,
                tokens_in: usage.input.wrapping_add(usage.cache_read),
                tokens_out: usage.output,
            })
        });
        let _ = to.send(Told::Over(run));
        (self.wake)();
    }

    /// One question asked as often as it is to be; none once it was stopped.
    fn item(&mut self, item: &EvalItem, usage: &mut Usage) -> Option<ItemOutcome> {
        let clock = self.traces.clock();
        let (begun, mut passes, mut first) = (clock.now(), 0, None);
        let mut asker = Asker {
            connection: &self.connection,
            prefs: &self.prefs,
            tools: &self.tools,
            runner: &mut *self.runner,
            traces: &self.traces,
            index: &self.cards,
            draws: &*self.draws,
            stop: &self.stop,
        };
        for _ in 0..self.tries {
            let (graded, answer, spent) = asker.try_one(&mut *self.model, item, self.set.checker)?;
            *usage = usage.plus(&spent);
            passes += i32::from(graded.pass);
            first.get_or_insert((graded, answer));
        }
        let none = || (Graded { pass: false, read: "not run".into() }, String::new());
        let (graded, answer) = first.unwrap_or_else(none);
        Some(ItemOutcome::new(&item.id, (passes, self.tries), &graded, &answer, clock.now().wrapping_sub(begun)))
    }
}
