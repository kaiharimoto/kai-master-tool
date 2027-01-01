//! Shootout (`AiShootoutTools`): the matchup on its page in words, its results, what a change to the deck does to them, and the
//! rubric Ai judges by. A hand is judged and a deck read only in a request of Shootout's own.

use std::sync::mpsc::TryRecvError;
use std::task::Poll;

use neue_core::ai::chat::MODE_RUBRIC;
use neue_core::ai::evidence::evidence::{self, Verdict};
use neue_core::ai::memory::ai_memory::MemoryWrite;
use neue_core::ai::tool_spec;
use neue_core::ai::web::one_line;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::shootout::teach::rubric;

use super::{Answer, Desk, Group, Reply, files, units};
use crate::library::now;
use crate::shell::{App, Held};
use crate::shootout::{Shootouts, Told};

/// The tools of the Shootout page.
pub(super) struct ShootoutTools;

const NO_DECK: &str = "Shootout has no deck chosen: open the page (navigate shootout) on a saved deck.";

impl Group for ShootoutTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let word = |key: &str| tool_spec::string(i, key).map(String::from);
        Some(match name {
            "shootout_state" => told(desk.app, "Looked at the Shootout", Shootouts::describe),
            "shootout_results" => told(desk.app, "Read the Shootout's results", Shootouts::describe_results),
            "shootout_whatif" => {
                let (from, to) = (word("from"), word("to"));
                told(desk.app, "Asked Shootout what a change does", |s| s.what_if(from, to))
            }
            "shootout_judge" => {
                Answer::fail("shootout_judge is answered only when Shootout asks you to judge a hand.").into()
            }
            "shootout_priors" => Answer::fail(format!(
                "shootout_priors is answered only when Shootout asks you to read the deck (Ask {} to read the deck, on its page).",
                desk.name()
            ))
            .into(),
            "shootout_rubric" => rubric_of(desk, i).into(),
            _ => return None,
        })
    }
}

/// The matchup whose rubric Claude at the desk was last told of: its file, and how it is called.
#[derive(Default)]
struct Shown(Option<(String, String)>);

impl Held for Shown {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// The rubric read or written. To Claude at the desk, who works beside the person, it is said whose it is; and where they turned the page to another
/// matchup since Claude last heard of one, it is not written before Claude has heard of that.
fn rubric_of(desk: &mut Desk<'_>, i: &Object) -> Result<Answer, String> {
    let on = desk.app.with(|s: &mut Shootouts, _| s.rubric_target(None));
    let Some(on) = on.filter(|_| desk.caller.operator.is_some()) else { return write(desk, i) };
    let opponent =
        on.opponent_name.as_deref().map(|name| format!(" against {}", one_line::quoted(name, one_line::MAX)));
    let called = format!("{}{}", one_line::quoted(&on.deck_name, one_line::MAX), opponent.unwrap_or_default());
    let now = (on.path(), called.clone());
    let was = desk.app.with(|shown: &mut Shown, _| shown.0.replace(now.clone()));
    if let Some((_, was)) = was.filter(|was| was.0 != now.0 && tool_spec::string(i, "action") != Some("read")) {
        return Ok(Answer::fail(format!(
            "Not done: Shootout is on {called} now, and you last saw the rubric of {was}. Make the call again if it is meant for the one there now."
        )));
    }
    let mut answer = write(desk, i)?;
    if !answer.is_error {
        answer.content.push_str(&format!("\nThe rubric: {called}."));
    }
    Ok(answer)
}

/// What the page says once it has been worked out.
fn told(app: &mut App, did: &'static str, ask: impl FnOnce(&mut Shootouts) -> Option<Told>) -> Reply {
    let Some(told) = app.with(|s: &mut Shootouts, _| ask(s)) else { return Answer::fail(NO_DECK).into() };
    Reply::Waits(Box::new(move |_| {
        Poll::Ready(match told.try_recv() {
            Err(TryRecvError::Empty) => return Poll::Pending,
            Err(TryRecvError::Disconnected) => Answer::fail(NO_DECK).into(),
            Ok(Err(thrown)) => Reply::Threw(thrown),
            Ok(Ok(Ok(words))) => Answer::ok(words, did).into(),
            Ok(Ok(Err(why))) => Answer::fail(why).into(),
        })
    }))
}

fn write(desk: &mut Desk<'_>, i: &Object) -> Result<Answer, String> {
    let string = |key: &str| tool_spec::string(i, key);
    let talk = desk.talk.session.as_ref().filter(|s| s.mode == MODE_RUBRIC).map(|s| s.id.as_str());
    let on = desk.app.with(|s: &mut Shootouts, _| s.rubric_target(talk));
    let Some(on) = on else {
        return Ok(Answer::fail("Shootout has no saved deck chosen, so there is no rubric to write."));
    };
    let (path, title, opponent) = (on.path(), on.deck_name, on.opponent_name);
    let (action, text, old) = (string("action"), string("text"), string("old_text"));
    // One that is there and does not read is not an empty one, and nothing is made of it (B430).
    let kept = files::beside(desk.app, &path);
    if kept.is_none() && desk.app.folder.as_ref().is_some_and(|root| !root.is_none(&path)) {
        return Ok(Answer::fail(super::unread(&path)));
    }
    let doc = rubric::read(kept.as_deref(), &title, opponent.as_deref());
    if action == Some("read") {
        let said = doc.render();
        let said = if kotlin::is_blank(&said) { "(empty)".to_string() } else { said };
        return Ok(Answer::ok(said, "Read the Shootout rubric"));
    }
    // Numbers carry their proof: one nobody computed or said is refused.
    if let Some(text) = text.filter(|_| matches!(action, Some("add" | "replace")))
        && let Verdict::Refused(why) =
            evidence::judge(text, &evidence::sources(desk.proof()), "", now(), &[], &|_| false)
    {
        return Ok(Answer::fail(why));
    }
    let write = match (action, old, text) {
        (Some("add"), _, Some(text)) => rubric::add(&doc, text),
        (Some("add"), ..) => return Ok(Answer::fail("add needs text.")),
        (Some("replace"), Some(old), Some(text)) => rubric::replace(&doc, old, text),
        (Some("replace"), None, _) => return Ok(Answer::fail("replace needs old_text.")),
        (Some("replace"), ..) => return Ok(Answer::fail("replace needs text.")),
        (Some("remove"), Some(old), _) | (Some("remove"), None, Some(old)) => rubric::remove(&doc, old),
        (Some("remove"), ..) => return Ok(Answer::fail("remove needs old_text.")),
        _ => return Ok(Answer::fail("Actions: read, add, replace, remove.")),
    };
    match write {
        MemoryWrite::Refused(why) => Ok(Answer::fail(why)),
        MemoryWrite::Done(doc, message) => {
            desk.app.with(|s: &mut Shootouts, app| s.keep_rubric(app, &path, &doc.render()))?;
            let did = match action {
                Some("add") => format!("Wrote to the rubric: {}", units(text.unwrap_or_default(), 100)),
                Some("replace") => "Sharpened a rule of the rubric".to_string(),
                _ => "Took a rule out of the rubric".to_string(),
            };
            Ok(Answer::ok(message, did))
        }
    }
}
