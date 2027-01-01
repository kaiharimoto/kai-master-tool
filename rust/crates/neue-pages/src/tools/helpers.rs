//! What runs a model of its own (`AiHelpers.kt`, `AiVideo.kt`): `delegate`, `consult` and `watch_video`. The pages reach no
//! network, so whoever can reach a model hands it over ([`Models`]) and joins this group to the host ([`super::Host::join`]).
//!
//! Each works on a thread of its own. The tools a helper uses are asked of the window like any run's, in the name of whoever
//! asked for it; a call withdrawn ends its helper, and the tool the helper waits for with it.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::task::Poll;

use neue_core::ai::better::skill_versions::{self, Change};
use neue_core::ai::crew::agent_role::AgentRole;
use neue_core::ai::crew::crew_log;
use neue_core::ai::helping::{Asker, Ending, Models, Watched};
use neue_core::ai::memory::persona;
use neue_core::ai::tool_spec;
use neue_core::ai::video::you_tube;
use neue_core::ai::web::untrusted;
use neue_core::json::Object;
use neue_core::kotlin;

pub(crate) use super::code::restale;
use super::crews::Waits;
use super::{Answer, Caller, Calls, Desk, Group, Reply, Runner, code, files, must, units};
use crate::ai::skill_files;
use crate::shell::App;
use crate::work::{Came, Work};

/// `MAX_REPORT`: the most of what a video said that is kept.
const MOST_SEEN: usize = 16_000;

/// `NEEDS_KEY`.
const NEEDS_KEY: &str = "Watching a video needs a Gemini API key: Gemini is the model that can watch a YouTube video, frames and \
    sound. A box for the key is now shown in the chat under your answer, with a link to make a free one at aistudio.google.com/apikey \
    (a Google account, no card, a minute); once it is saved, watch the video again. It is also in quick settings under Videos. The \
    conversation stays on its own model. Tell the person this in a line or two.";

/// The tools that run a model.
pub struct Helpers {
    models: Arc<dyn Models>,
    calls: Calls,
}

impl std::fmt::Debug for Helpers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Helpers").finish_non_exhaustive()
    }
}

/// Ends what a model was asked as whoever asked lets go of it.
pub(crate) struct Ends(pub Ending);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.end();
    }
}

impl Group for Helpers {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let reply = match name {
            "delegate" => self.delegate(desk, i),
            "consult" => self.consult(desk, i),
            "watch_video" => self.watch(desk, i),
            _ => return None,
        };
        Some(reply.unwrap_or_else(Reply::Threw))
    }
}

/// `"… ${text.take(60)}${if (text.length > 60) "…" else ""}"`.
fn begins(text: &str) -> String {
    format!("{}{}", units(text, 60), if kotlin::length(text) > 60 { "\u{2026}" } else { "" })
}

/// A package of `deck`'s was taken back by a review, or may have left use since: the numbers it proved are stale from now on.
pub fn package_undone(app: &mut crate::shell::App, deck: &str) {
    if let Err(why) = restale(app, deck) {
        app.failed(format!("The numbers of a package no longer in use could not be marked as stale: {why}"));
    }
}

impl Helpers {
    /// Those `models` answers, their own tools asked by `calls` ([`super::Host::calls`]).
    pub fn new(models: Arc<dyn Models>, calls: Calls) -> Self {
        Helpers { models, calls }
    }

    /// `does` on a thread of its own, and what it came to said by `says`. What it never came to is said as a failure: a helper
    /// that died gave no report.
    pub(super) fn away<T: Send + 'static>(
        &self,
        desk: &mut Desk<'_>,
        name: &str,
        does: impl FnOnce(&dyn Models, &Asker, &mut Runner, &Ending) -> Option<T> + Send + 'static,
        mut says: impl FnMut(&mut crate::shell::App, T) -> Reply + 'static,
    ) -> Result<Reply, String> {
        let mut came = self.work(desk, name, does)?;
        Ok(Reply::Waits(Box::new(move |app| {
            came(app).map(|came| match came {
                Ok(came) => says(app, came),
                Err(why) => Reply::Threw(why),
            })
        })))
    }

    /// `does` on a thread of its own, and what it came to, or why it came to nothing.
    pub(super) fn work<T: Send + 'static>(
        &self,
        desk: &mut Desk<'_>,
        name: &str,
        does: impl FnOnce(&dyn Models, &Asker, &mut Runner, &Ending) -> Option<T> + Send + 'static,
    ) -> Result<Waits<Result<T, String>>, String> {
        let by = asker(desk)?;
        let ending = Ending::default();
        let ends = Ends(ending.clone());
        // What Claude at the desk asked for is its one call: what a helper asks goes the way any reading does.
        let (agent, study, until) = (desk.caller.agent.clone(), desk.caller.study.clone(), ending.clone());
        let mut runner = Runner {
            calls: self.calls.clone(),
            caller: Arc::new(move || Caller { agent: agent.clone(), study: study.clone(), ..Caller::default() }),
            until: Box::new(move |end| {
                until.also(end);
                Box::new(())
            }),
        };
        let models = Arc::clone(&self.models);
        let work = Work::begin(name, desk.app.waker.clone(), move |_, tell| {
            if let Some(came) = does(&*models, &by, &mut runner, &ending) {
                tell.say(came);
            }
        })?;
        Ok(Box::new(move |_| {
            let _ = &ends;
            match work.next() {
                None => Poll::Pending,
                Some(Came::Found(came)) => Poll::Ready(Ok(came)),
                Some(Came::Died(why)) => Poll::Ready(Err(why)),
                Some(Came::Over) => Poll::Ready(Err("it was stopped".into())),
            }
        }))
    }

    /// `agentRole(library, role)`: the role an agent package of a deck's `library` is, its gates and the critic run here first where this
    /// device has not admitted it, or why it is not to be had.
    ///
    /// # Errors
    ///
    /// Why it could not be begun.
    pub fn agent_role(
        &self,
        desk: &mut Desk<'_>,
        library: &str,
        asked: &str,
    ) -> Result<Waits<Result<AgentRole, String>>, String> {
        let own = desk.caller.agent.as_ref().and_then(|agent| agent.connection.clone());
        let on = own.or_else(|| desk.talk.run_connection.clone()).or_else(|| desk.prefs().connection().cloned());
        let by = crew_of(desk);
        let read = code::agent_role(desk.app, library, asked, (on, by))?;
        let mut came = self.work(desk, "an agent of Ai's code", move |_, _, _, ending| Some(read(ending)))?;
        Ok(Box::new(move |app| came(app).map(|came| came?)))
    }

    fn delegate(&self, desk: &mut Desk<'_>, i: &Object) -> Result<Reply, String> {
        let task = must(i, "task")?.to_string();
        let steps = tool_spec::int(i, "steps").unwrap_or(12).clamp(2, 30);
        let summary = format!("A helper read it through: {}", begins(&task));
        let steps = usize::try_from(steps).unwrap_or(2);
        self.away(
            desk,
            "a helper of Ai's",
            move |models, by, runner, ending| models.delegate(by, (&task, steps), runner, ending),
            move |_, came| said(came, &summary),
        )
    }

    fn consult(&self, desk: &mut Desk<'_>, i: &Object) -> Result<Reply, String> {
        let question = must(i, "question")?.to_string();
        let refs = tool_spec::strings(i, "refs");
        let summary = format!("Asked an advisor: {}", begins(&question));
        let mut asked = desk.talk.consults;
        // One with no question in it asks nobody.
        desk.talk.consults += i32::from(!kotlin::is_blank(&question));
        self.away(
            desk,
            "an advisor of Ai's",
            move |models, by, runner, ending| models.consult(by, (&question, &refs), &mut asked, runner, ending),
            move |_, came| said(came, &summary),
        )
    }

    fn watch(&self, desk: &mut Desk<'_>, i: &Object) -> Result<Reply, String> {
        let url = must(i, "url")?.to_string();
        let focus = tool_spec::string(i, "focus").map(str::to_string);
        let Some(id) = you_tube::id(&url) else {
            let why =
                format!("That is not a YouTube address: \u{201c}{url}\u{201d}. Only YouTube videos can be watched.");
            return Ok(Answer::fail(why).into());
        };
        let page = you_tube::watch(&id);
        let box_stands = Arc::clone(&desk.talk.video_key_asked);
        self.away(
            desk,
            "a video watched for Ai",
            move |models, by, _, ending| models.watch(by, &id, focus.as_deref(), ending),
            move |_, came| match came {
                Watched::NeedsKey => {
                    // The box for the key stands in the chat under the answer, so it is pasted where it was asked for.
                    box_stands.store(true, Ordering::Release);
                    Answer::fail(NEEDS_KEY).into()
                }
                Watched::Failed(why) => Answer::fail(why).into(),
                Watched::Seen { model, about, text } => seen(&page, &model, about, &text).into(),
            },
        )
    }
}

/// The report, or why there is none.
fn said(came: Result<String, String>, summary: &str) -> Reply {
    match came {
        Ok(report) => Answer::ok(report, summary).into(),
        Err(why) => Answer::fail(why).into(),
    }
}

/// The title, the channel and everything said or shown in a video are its maker's: outside text.
fn seen(page: &str, model: &str, about: Option<(String, Option<String>)>, text: &str) -> Answer {
    let (title, channel) = about.map_or((None, None), |(title, channel)| (Some(title), channel));
    let quoted = title.map(|title| format!("\u{201c}{title}\u{201d}"));
    let by = channel.map(|channel| format!(" by {channel}")).unwrap_or_default();
    let said = format!("Video: {}{by}\n\n{}", quoted.as_deref().unwrap_or(page), units(text, MOST_SEEN));
    let head = format!(
        "{page}, watched by Gemini ({model}): what it saw on screen and heard. The player's view, not the rules.\n"
    );
    let summary = format!("Watched {}", quoted.as_deref().unwrap_or("the video"));
    Answer::ok(head + &untrusted::wrap(&format!("YouTube video {page}"), &said), summary)
}

/// Whose crew asks now, where there is one: an agent, or the conversation's own run as the root of its.
pub(super) fn crew_of(desk: &Desk<'_>) -> Option<(String, String)> {
    let agent = desk.caller.agent.as_ref().map(|agent| (agent.crew.clone(), agent.task.clone()));
    agent.or_else(|| desk.talk.session.as_ref().map(|s| (s.id.clone(), crew_log::ROOT.to_string())))
}

/// The conversation as a helper is told of it.
fn asker(desk: &mut Desk<'_>) -> Result<Asker, String> {
    let name = desk.name();
    let soul = soul(desk, &name)?;
    let prefs = desk.prefs().clone();
    Ok(Asker {
        session: desk.talk.session.as_ref().map(|s| s.id.clone()).unwrap_or_default(),
        connection: desk.talk.run_connection.clone().or_else(|| prefs.connection().cloned()),
        tools: super::offered(desk.app, desk.talk).into_iter().cloned().collect(),
        deck: desk.caller.about.as_ref().map(|(id, _)| id.clone()).or_else(|| desk.app.builder.deck_id.clone()),
        crew: crew_of(desk),
        prefs,
        name,
        soul,
    })
}

/// `files.soul(name)`: who the assistant is; written the first time it is read, and never over one that could not be.
fn soul(desk: &mut Desk<'_>, name: &str) -> Result<String, String> {
    let Some(stored) = files::read(desk.app, persona::FILE) else {
        let fresh = persona::default(name);
        if !files::is_unread(desk.app, persona::FILE) {
            files::write(desk.app, persona::FILE, &fresh)?;
        }
        return Ok(fresh);
    };
    // 1.0.43 to 1.0.45 wrote the British spelling.
    if !stored.contains("uelling") {
        return Ok(stored);
    }
    let mended = stored.replace("duelling", "dueling").replace("Duelling", "Dueling");
    files::write(desk.app, persona::FILE, &mended)?;
    Ok(mended)
}

/// A crew's write to a skill was undone: that is written down beside the text it took out (`text` is what stands now).
pub fn skill_undone(app: &mut App, path: &str, was: Option<&str>, text: Option<&str>) {
    let Some((root, name)) = app.folder.clone().zip(skill_files::named(path)) else { return };
    let change = Change { at: crate::library::now(), how: skill_versions::BACK, text, ..Change::default() };
    if let Err(why) = skill_files::changed(&root, name, was, &change) {
        app.failed(format!(
            "The skill {name} was put back, and that could not be written down beside its earlier texts: {why}"
        ));
    }
}
