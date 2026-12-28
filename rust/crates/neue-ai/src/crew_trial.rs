//! Whether agents together answer better than one (`AiCrewTrial.kt`): every question of the sets asked twice of a connection,
//! once of a lead that may send scouts out at once and once of one loop alone, each question held to the same budget and
//! graded by code, the two read as pairs ([`trials::crew`]). Its reading is kept nowhere: it measures how the app is made.

use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::thread;

use neue_core::ai::agent_loop::{ModelBackend, Thrown, ToolRunner};
use neue_core::ai::chat::Usage;
use neue_core::ai::eval::EvalSet;
use neue_core::ai::providers::prices;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_net::live::Stop;

use crate::scores::{Asker, Ending, Why};
use crate::traces::Traces;
use crate::trials::{self, Scouts};

/// Makes a model of its own, its requests ended by the trial's stop; why there is none to be had.
pub type Models = dyn Fn() -> Result<Box<dyn ModelBackend + Send>, String> + Send + Sync;
/// Makes what runs a loop's tools.
pub type Runners = dyn Fn() -> Box<dyn ToolRunner + Send> + Send + Sync;

/// How a trial is begun.
pub struct Trying {
    /// The sets whose questions are asked.
    pub sets: Vec<EvalSet>,
    /// The connection they are asked of.
    pub connection: AiConnection,
    /// The settings as they stand now.
    pub prefs: AiPrefs,
    /// Ai's name and soul, which each scout is told.
    pub who: (String, String),
    /// Every loop has a model of its own.
    pub models: Box<Models>,
    /// Every tool there is.
    pub tools: Vec<ToolSpec>,
    /// What runs them, one for each loop.
    pub runners: Box<Runners>,
    /// Where each loop is traced.
    pub traces: Traces,
    /// Ends it.
    pub stop: Stop,
    /// Called, from its thread, when it is over.
    pub wake: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for Trying {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Trying").finish_non_exhaustive()
    }
}

/// The two arms, the crew first; or why it did not run.
pub type Arms = Result<trials::Arms, String>;

/// A trial under way. Let go of, it stops.
#[derive(Debug)]
pub struct Trial {
    over: Receiver<Arms>,
    stop: Stop,
}

impl Trial {
    /// One begun on a thread of its own.
    ///
    /// # Errors
    ///
    /// No thread could be had, in words.
    pub fn begin(trying: Trying) -> Result<Self, String> {
        let (to, over) = channel();
        let stop = trying.stop.clone();
        let made = thread::Builder::new().name("neue-ai-trial".into()).stack_size(64 << 20);
        let run = move || {
            if let Some(arms) = trying.arms().transpose() {
                let _ = to.send(arms);
            }
            drop(to);
            (trying.wake)();
        };
        made.spawn(run).map_err(|why| format!("The questions could not be asked: {why}"))?;
        Ok(Self { over, stop })
    }

    /// What it came to, once: none while it goes on.
    pub fn over(&self) -> Option<Arms> {
        match self.over.try_recv() {
            Ok(arms) => Some(arms),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("it ended without a word".into())),
        }
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        self.stop.stop();
    }
}

impl Trying {
    /// `crewTrial`: none once it was stopped.
    fn arms(&self) -> Result<Option<trials::Arms>, String> {
        let gone = Why::default();
        let ending = || -> Result<Ending, String> { Ok(Ending((self.models)()?, self.stop.clone(), gone.clone())) };
        let (mut lead, mut alone, mut runner) = (ending()?, ending()?, (self.runners)());
        let mut asker = Asker {
            connection: &self.connection,
            prefs: &self.prefs,
            tools: &self.tools,
            runner: &mut *runner,
            traces: &self.traces,
            // Its sets have neither an answer to check nor a picture.
            index: &CardIndex::build(Vec::new()),
            draws: &|_| Err("A crew's trial shows no pictures.".into()),
            stop: &self.stop,
        };
        let on = &self.connection;
        let price = prices::of_connection(&on.provider, on.base_url.as_deref(), &on.model);
        let mut broke = None;
        let mut sends = |scouts: &Scouts<'_>, questions: &[String], _: &mut dyn ToolRunner| {
            self.send(scouts, questions).map_err(|why| {
                // Without its scouts it measures nothing: no more is asked, or spent.
                self.stop.stop();
                broke = why;
                trials::stopped()
            })
        };
        let who = (self.who.0.as_str(), self.who.1.as_str());
        let arms = trials::crew(&mut asker, who, &self.sets, (&mut lead, &mut alone), &mut sends, price);
        broke.or_else(|| gone.take()).map_or(Ok(arms), Err)
    }

    /// The scouts out all at once, a thread, a model and a runner each. Why one could not go, or nothing when it was stopped.
    fn send(&self, scouts: &Scouts<'_>, questions: &[String]) -> Result<Vec<(String, Usage)>, Option<String>> {
        let one = |question: &str| -> Result<(String, Usage), Option<String>> {
            let (mut model, mut runner) = ((self.models)().map_err(Some)?, (self.runners)());
            scouts.ask(&mut *model, &mut *runner, question).map_err(|_: Thrown| None)
        };
        let one = &one;
        thread::scope(|all| {
            let sent: Vec<_> = questions
                .iter()
                .map(|question| {
                    let made = thread::Builder::new().name("neue-ai-scout".into()).stack_size(64 << 20);
                    made.spawn_scoped(all, move || one(question))
                })
                .collect();
            let came: Vec<_> = sent
                .into_iter()
                .map(|scout| match scout {
                    Ok(scout) => scout.join().unwrap_or_else(|_| Err(Some("a scout broke down".into()))),
                    Err(why) => Err(Some(format!("a scout could not be sent: {why}"))),
                })
                .collect();
            came.into_iter().collect()
        })
    }
}
