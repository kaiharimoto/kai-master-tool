//! What a tool that runs a model of its own asks for: a helper that reads, an advisor, a video watched. The tools stand in the
//! pages, which may not reach the network, and whoever can reach a model is handed to them as [`Models`].

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::agent_loop::ToolRunner;
use super::chat::Usage;
use super::code::admission::Admission;
use super::code::code_critic::Verdict;
use super::code::code_package::CodePackage;
use super::tool_spec::ToolSpec;
use crate::json::Object;
use crate::stored::generated::{AiConnection, AiPrefs};

/// The end of a helper's work, from any thread: whoever asked for it no longer waits.
#[derive(Clone, Default)]
pub struct Ending(Arc<Mutex<Ended>>);

#[derive(Default)]
struct Ended {
    over: bool,
    ends: Vec<Box<dyn FnOnce() + Send>>,
}

impl std::fmt::Debug for Ending {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ending").field("over", &self.over()).finish_non_exhaustive()
    }
}

impl Ending {
    fn held(&self) -> MutexGuard<'_, Ended> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// It is over.
    pub fn end(&self) {
        let ends = {
            let mut held = self.held();
            held.over = true;
            std::mem::take(&mut held.ends)
        };
        for end in ends {
            end();
        }
    }

    /// Whether it is.
    #[must_use]
    pub fn over(&self) -> bool {
        self.held().over
    }

    /// `end` is called when it is over, and at once when it was already.
    pub fn also(&self, end: Box<dyn FnOnce() + Send>) {
        let mut held = self.held();
        if held.over {
            drop(held);
            end();
        } else {
            held.ends.push(end);
        }
    }
}

/// Who asks for a helper, and what it works with: the conversation's, as it stood when it was asked for.
#[derive(Debug, Clone)]
pub struct Asker {
    /// The conversation, for the traces.
    pub session: String,
    /// The connection its run began on, else the one in use.
    pub connection: Option<AiConnection>,
    /// The settings.
    pub prefs: AiPrefs,
    /// What the assistant is called.
    pub name: String,
    /// `SOUL.md`.
    pub soul: String,
    /// The tools there are here: a helper is offered fewer.
    pub tools: Vec<ToolSpec>,
    /// The deck that is open, when it is a kept one.
    pub deck: Option<String>,
    /// The conversation whose crew asks, where one may, and who of it: what the model costs is that crew's (B1632).
    pub crew: Option<(String, String)>,
}

/// What came of asking for a video to be watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Watched {
    /// There is no key to watch it with.
    NeedsKey,
    /// Why it was not watched, in words that hold no key.
    Failed(String),
    /// It was.
    Seen {
        /// The model that watched it.
        model: String,
        /// The video's title and its channel, as its page says.
        about: Option<(String, Option<String>)>,
        /// What it saw and heard.
        text: String,
    },
}

/// A question outside any conversation, which a model answers through one tool alone: nothing of a conversation reaches it.
#[derive(Debug, Clone)]
pub struct Question {
    /// What it is, and of what, for the traces.
    pub traced: (&'static str, &'static str),
    /// What the model is told it is.
    pub system: String,
    /// The question itself.
    pub words: String,
    /// The tool it answers with.
    pub tool: ToolSpec,
    /// How many times it may try.
    pub steps: usize,
    /// Whether it is a small one, asked with low effort where the person chose none and the provider has one.
    pub light: bool,
    /// What is said when it ended with no answer and no failure.
    pub silent: &'static str,
}

/// Words asked for by themselves: no tool, nothing of a conversation, and one request.
#[derive(Debug, Clone)]
pub struct Plain {
    /// What it is, and of what, for the traces.
    pub traced: (&'static str, &'static str),
    /// What the model is told it is.
    pub system: String,
    /// What it is handed.
    pub words: String,
}

/// An answer read as it is given, beside the model that gave it: kept, or what is wrong with it, which the model is told to
/// try again by.
pub type Takes = Box<dyn FnMut(&Object, &str) -> Result<(), String> + Send>;

/// Whoever can reach a model. Each waits for its answer on the thread it is called on, and gives none once `ending` is over.
pub trait Models: Send + Sync {
    /// A big reading job done by a helper with a fresh mind and the tools that look, in `steps` at the most.
    ///
    /// # Errors
    ///
    /// Why there is no report, in words.
    fn delegate(
        &self,
        by: &Asker,
        job: (&str, usize),
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<Result<String, String>>;

    /// An advisor's opinion on a question, given refs read whole and nothing of the conversation; `asked` is how many this answer
    /// has had, counted here.
    ///
    /// # Errors
    ///
    /// Why there is none, in words.
    fn consult(
        &self,
        by: &Asker,
        question: (&str, &[String]),
        asked: &mut i32,
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<Result<String, String>>;

    /// A package of code that passed its gates, read by a critic who may only veto it. Whatever keeps it from being read is a
    /// veto, said in words.
    fn critic(&self, by: &Asker, package: (&CodePackage, &Admission), ending: &Ending) -> Option<Verdict>;

    /// A question put by itself, over as soon as an answer of its was kept by `takes`.
    ///
    /// # Errors
    ///
    /// Why none was, in words.
    fn question(&self, by: &Asker, asks: &Question, takes: Takes, ending: &Ending) -> Option<Result<(), String>>;

    /// Words written once to `asks`, whole.
    ///
    /// # Errors
    ///
    /// Why there are none, in words: one cut short is no answer.
    fn writes(&self, by: &Asker, asks: &Plain, ending: &Ending) -> Option<Result<String, String>> {
        let (_, _, _) = (by, asks, ending);
        Some(Err("Nothing here can write one.".to_string()))
    }

    /// A conversation that is over read back for what to remember of it (`reflect`), put to the model as `asks`, a system and its
    /// words, with the memory tools alone, which `runner` runs: what it spent, and whether it came to its end or failed, in words. What
    /// was kept until then stays.
    fn reflect(
        &self,
        by: &Asker,
        asks: (&str, &str),
        runner: &mut dyn ToolRunner,
        ending: &Ending,
    ) -> Option<(Usage, Result<(), String>)> {
        let (_, _, _, _) = (by, asks, runner, ending);
        Some((Usage::default(), Err("Nothing here can read one back.".to_string())))
    }

    /// The video called `id` watched, with a word on what to look for.
    fn watch(&self, by: &Asker, id: &str, focus: Option<&str>, ending: &Ending) -> Option<Watched>;
}
