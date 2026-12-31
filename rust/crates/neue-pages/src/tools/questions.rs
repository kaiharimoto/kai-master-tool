//! What Ai is unsure of, held for the person ([`crate::tray`]): the question filed, and what they answered read.

use neue_core::ai::question_tools::{HELD, HOLD};
use neue_core::ai::questions::asking::{Ask, Held};
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{Asker, Point};
use neue_core::ai::tool_spec;
use neue_core::json::Object;
use neue_core::kotlin;

use super::decks::DECK_IS_GONE;
use super::{Answer, Caller, Desk, Group, Reply, SWARM, edits, is_gone, units};
use crate::tray;

/// Said where the run is about no saved deck: nothing of a deck is ever held as if it were about none.
const NO_DECK: &str =
    "Nothing was held: you are at work on no saved deck, so there is none to hold it for. Ask in your answer instead.";

/// The two tools of the tray.
pub(super) struct Questions;

impl Group for Questions {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let did = match name {
            HOLD => hold(desk, i),
            HELD => held(desk, i),
            _ => return None,
        };
        Some(did.unwrap_or_else(Answer::fail).into())
    }
}

/// The deck a reading is of: the one it names, a study's, the one the conversation is about, or the open one.
fn about(desk: &Desk<'_>, i: &Object) -> Option<String> {
    let named = tool_spec::string(i, "deck_id").map(kotlin::trim).filter(|d| !d.is_empty() && *d != "open");
    let study = || desk.caller.study.as_ref().map(|s| s.deck.clone()).filter(|d| !d.is_empty());
    let pinned = || desk.talk.session.as_ref().filter(|s| s.pins_guide()).and_then(|s| s.deck_id.clone());
    named.map(str::to_string).or_else(study).or_else(pinned).or_else(|| desk.app.builder.deck_id.clone())
}

/// Who asks, as the app knows it and never as a model says it.
pub(super) fn asker(desk: &Desk<'_>) -> Asker {
    let of = |who: &str, run: &str, task: &str| Asker { who: who.into(), run: run.into(), task: task.into() };
    let Caller { agent, study, operator, .. } = desk.caller;
    match (agent, study) {
        _ if operator.is_some() => of("claude", "", ""),
        (Some(agent), _) if agent.crew.starts_with(SWARM) => of("swarm", &agent.crew, &agent.task),
        (Some(agent), _) => of("crew", &agent.crew, &agent.task),
        (None, Some(study)) => of("study", &study.course, study.unit.as_deref().unwrap_or_default()),
        (None, None) => of("ai", desk.talk.session.as_ref().map_or("", |s| &s.id), ""),
    }
}

fn hold(desk: &mut Desk<'_>, i: &Object) -> Result<Answer, String> {
    // Put there by the policy, from the run and never from the model.
    let of = tool_spec::string(i, "deck_id").map(kotlin::trim).unwrap_or_default().to_string();
    if of.is_empty() {
        return Err(NO_DECK.into());
    }
    if is_gone(desk.app, &of) {
        return Err(DECK_IS_GONE.into());
    }
    let said = |key: &str| tool_spec::string(i, key).unwrap_or_default().to_string();
    // Whoever read outside the app may be repeating what stood there: its evidence says so.
    let outside = !desk.caller.outside.is_empty();
    let points = |key: &str| {
        let point = |text| Point { text, from: String::new(), outside, at: 0 };
        tool_spec::strings(i, key).into_iter().map(point).collect()
    };
    let ops = tool_spec::objects(i, "ops");
    let does = if ops.is_empty() { None } else { Some(edits::change(desk.app, &of, &ops)?) };
    let ask = Ask {
        claim: said("claim"),
        why: said("why"),
        pro: points("for"),
        con: points("against"),
        changes: said("changes"),
        does,
        by: asker(desk),
        outside: desk.caller.outside.clone(),
        unlike: said("unlike"),
    };
    let (was, held) = tray::hold(desk.app, &of, &ask)?;
    let words = telling::held(&was, &held);
    let claim = units(kotlin::trim(&ask.claim), 90);
    Ok(match held {
        Held::New(..) => Answer::ok(words, format!("Asks you, when you are there: {claim}")),
        Held::Waits(..) => Answer::ok(words, format!("Waits for you already: {claim}")),
        Held::Answered(..) => Answer::ok(words, format!("You have answered that: {claim}")),
        Held::Alike(_) => Answer { summary: "Reads like a question asked before".into(), ..Answer::fail(words) },
        Held::Refused(_) => Answer::fail(words),
    })
}

fn held(desk: &mut Desk<'_>, i: &Object) -> Result<Answer, String> {
    let Some(of) = about(desk, i) else { return Err("No saved deck is open: name one by its deck_id.".into()) };
    let tray = tray::of(desk.app, &of)?;
    let waits = tray.open().len();
    let words = telling::known(&tray).unwrap_or_else(|| "Nothing was asked about this deck yet.".into());
    Ok(Answer::ok(words, format!("Read the questions: {} waiting", telling::count(waits))))
}
