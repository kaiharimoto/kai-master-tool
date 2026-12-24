//! Who learns about a deck now: a course's study or its exam, each holding it on the crews' board while it works
//! (`CourseStudies.run`, `CourseExams.start`), and a study as a crew of its own where the person switched that on. Sleep and Heavy
//! Swarm wait for them.

use std::any::Any;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_ai::crews::agent::CrewRun;
use neue_ai::crews::asked;
use neue_ai::crews::running::Crews;
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::study_claims;
use neue_core::kotlin;
use neue_net::live::Stop;
use neue_pages::ai::crews::Wishes;
use neue_pages::ai::crews::learns::{Body, Holding, Learns, Studied, Works};
use neue_pages::tools::crews::Agent;
use neue_pages::tools::{Ends, Until};

/// What is learning: the deck, and whether it is an exam that reads rather than a study that writes.
type Going = (String, bool);

struct Inner {
    crews: Crews,
    wishes: Wishes,
    going: Mutex<Vec<Going>>,
}

/// The studies and the exams that work now.
#[derive(Clone)]
pub struct Learning(Arc<Inner>);

/// One of them, known of until it ends.
struct Known(Learning, Going);

impl Drop for Known {
    fn drop(&mut self) {
        let mut going = self.0.going();
        if let Some(at) = going.iter().position(|one| *one == self.1) {
            going.remove(at);
        }
    }
}

/// What one holds of the board, let go of as it ends.
struct Held {
    crews: Crews,
    holder: String,
    _known: Known,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.crews.release(&self.holder);
        self.crews.job_ended(&self.holder);
    }
}

/// `stop` as whatever waits hears it.
fn ends_with(stop: &Stop) -> Until {
    let stop = stop.clone();
    Box::new(move |ends: Ends| Box::new(stop.also(ends)) as Box<dyn Any>)
}

impl Learning {
    pub fn new(crews: Crews, wishes: Wishes) -> Self {
        Self(Arc::new(Inner { crews, wishes, going: Mutex::default() }))
    }

    fn going(&self) -> MutexGuard<'_, Vec<Going>> {
        self.0.going.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn known(&self, deck: &str, exam: bool) -> Known {
        let one = (deck.to_string(), exam);
        self.going().push(one.clone());
        Known(self.clone(), one)
    }

    /// Whether a study writes what is learned of `deck` now.
    pub fn studies_on(&self, deck: &str) -> bool {
        self.going().iter().any(|(of, exam)| of == deck && !exam)
    }

    /// `exams.sitsOn(deck)`.
    pub fn sits_on(&self, deck: &str) -> bool {
        self.going().iter().any(|(of, exam)| of == deck && *exam)
    }

    /// `holder` given `claims` at once, or told whose they are.
    fn held(&self, holder: String, claims: &[Claim], (deck, exam): (&str, bool)) -> Result<Held, String> {
        let crews = &self.0.crews;
        crews.job_began(&holder);
        let taken = crews.board().lock().unwrap_or_else(PoisonError::into_inner).look(&holder, claims, &[]);
        if let Err(why) = taken {
            crews.job_ended(&holder);
            return Err(why);
        }
        Ok(Held { crews: crews.clone(), holder, _known: self.known(deck, exam) })
    }
}

/// The study as its task of a crew, as the page's own calls say who they are for.
fn works(by: &CrewRun) -> Works {
    let agent = Agent {
        crew: by.crew.clone(),
        task: by.task.clone(),
        role: by.role.clone(),
        mode: by.mode.clone(),
        connection: None,
        turns: Vec::new(),
    };
    let spent = by.spent.clone().unwrap_or_else(|| Arc::new(|_| true));
    Works { agent: Some(agent), until: ends_with(&by.stop), spent }
}

impl Learns for Learning {
    fn sits(&self, course: &str, deck: &str) -> Result<Holding, String> {
        let held = self.held(format!("exam/{course}"), &study_claims::exam(deck), (deck, true))?;
        Ok(Box::new(held))
    }

    fn studies(&self, course: &str, title: &str, deck: &str, until: &Until, body: Body) -> Studied {
        let stop = Stop::new();
        let own = stop.clone();
        let _ends = until(Box::new(move || own.stop()));
        let ended = |ran: Result<(), String>| match ran {
            Ok(()) => Studied::Ran,
            Err(_) if stop.stopped() => Studied::Stopped,
            Err(why) => Studied::Failed(why),
        };
        if !self.0.wishes.seen().prefs.as_ref().is_some_and(|prefs| prefs.study_as_crew) {
            let held = self.held(format!("study/{course}"), &study_claims::study(deck), (deck, false));
            let _held = match held {
                Ok(held) => held,
                Err(why) => return Studied::Waits(why),
            };
            return ended(body(Works { agent: None, until: ends_with(&stop), spent: Arc::new(|_| true) }));
        }
        let brief = format!("Study {}", if kotlin::is_blank(title) { course } else { title });
        let profile = study_claims::profile(deck, course);
        // Its claims are its task's own, let go of with it.
        let _known = self.known(deck, false);
        let run = move |by: &CrewRun| body(works(by));
        match self.0.crews.study_task((course, &profile), study_claims::study(deck), &brief, run, &stop) {
            asked::Studied::Ran => Studied::Ran,
            asked::Studied::Refused(why) => Studied::Waits(why),
            asked::Studied::Failed(why) => Studied::Failed(why),
            asked::Studied::Stopped => Studied::Stopped,
        }
    }
}

#[cfg(test)]
#[path = "learning_tests.rs"]
mod tests;
