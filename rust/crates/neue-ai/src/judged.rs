//! What Shootout asks of a model, on the desk (`AiShootout.kt`'s `shootoutRequest`): each question is a task of a crew of
//! Shootout's own, seen among the crews, stopped by its Stop and kept in their history. The question itself is put as it is
//! anywhere else ([`Reaching`]).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::chat::Usage;
use neue_core::ai::code::admission::Admission;
use neue_core::ai::code::code_critic::Verdict;
use neue_core::ai::code::code_package::CodePackage;
use neue_core::ai::crew::agent_role;
use neue_core::ai::helping::{Asker, Ending, Models, Plain, Question, Takes, Watched};
use neue_net::live::Stop;

use crate::crews::running::Crews;
use crate::helping::Reaching;

/// `SHOOTOUT_CREW`: a crew holds a few hundred tasks at the most, so it is a new one after this many questions.
const A_CREW: usize = 300;

/// Whoever reaches a model, with Shootout's questions the crews' to run.
#[derive(Debug)]
pub struct Judged {
    reaching: Arc<Reaching>,
    crews: Crews,
    /// When this run of the app began, by which its crews are called.
    began: i64,
    asked: AtomicUsize,
}

impl Judged {
    /// `reaching`, its questions run by `crews`.
    #[must_use]
    pub fn new(reaching: Arc<Reaching>, crews: Crews, began: i64) -> Self {
        Self { reaching, crews, began, asked: AtomicUsize::new(0) }
    }

    /// `shootoutCrew()`: the crew the next question is a task of.
    fn crew(&self) -> String {
        format!("shootout-{}-{}", self.began, self.asked.fetch_add(1, Ordering::Relaxed) / A_CREW)
    }
}

impl Models for Judged {
    fn question(&self, by: &Asker, asks: &Question, takes: Takes, ending: &Ending) -> Option<Result<(), String>> {
        type Said = Arc<Mutex<Option<Result<(), String>>>>;
        let (stop, said) = (Stop::new(), Said::default());
        let ends = stop.clone();
        ending.also(Box::new(move || ends.stop()));
        let brief = format!("Shootout: {}", asks.traced.0);
        let work = {
            let (reaching, by, asks, said) = (Arc::clone(&self.reaching), by.clone(), asks.clone(), Arc::clone(&said));
            move |task: &crate::crews::hosted::Task| {
                // Stopped from its block or with whoever asked, the task's own stop ends the question.
                let own = Ending::default();
                let held = {
                    let own = own.clone();
                    task.stop.also(move || own.end())
                };
                let came = reaching.question(&by, &asks, takes, &own);
                drop(held);
                let words = came.as_ref().and_then(|came| came.clone().err()).unwrap_or_default();
                *said.lock().unwrap_or_else(PoisonError::into_inner) = came;
                Ok(words)
            }
        };
        let ran = self.crews.code_task((&self.crew(), None), (&agent_role::judge(), &brief), work, &stop);
        if ending.over() {
            return None;
        }
        // An answer that was kept stands, whatever became of its task after it.
        let came = said.lock().unwrap_or_else(PoisonError::into_inner).take();
        Some(came.unwrap_or_else(|| Err(ran.err().unwrap_or_else(|| asks.silent.to_string()))))
    }

    fn writes(&self, by: &Asker, asks: &Plain, ending: &Ending) -> Option<Result<String, String>> {
        self.reaching.writes(by, asks, ending)
    }

    fn reflect(
        &self,
        by: &Asker,
        asks: (&str, &str),
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<(Usage, Result<(), String>)> {
        self.reaching.reflect(by, asks, runner, ending)
    }

    fn delegate(
        &self,
        by: &Asker,
        job: (&str, usize),
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<Result<String, String>> {
        self.reaching.delegate(by, job, runner, ending)
    }

    fn consult(
        &self,
        by: &Asker,
        question: (&str, &[String]),
        asked: &mut i32,
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<Result<String, String>> {
        self.reaching.consult(by, question, asked, runner, ending)
    }

    fn critic(&self, by: &Asker, package: (&CodePackage, &Admission), ending: &Ending) -> Option<Verdict> {
        self.reaching.critic(by, package, ending)
    }

    fn watch(&self, by: &Asker, id: &str, focus: Option<&str>, ending: &Ending) -> Option<Watched> {
        self.reaching.watch(by, id, focus, ending)
    }
}
