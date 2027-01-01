//! The panel's conversation joined to the tools (`AiHost` and `AiState`, which are one object to each other in Kotlin): what the
//! tools read of it before they are heard, and what they tell it after.

use neue_core::ai::asked::Said;

use super::apart;
use super::run::{Answer, Asked};
use super::state::{AiState, Ask, SETTLES};
use crate::shell::{App, Field};
use crate::tools::Host;
use crate::world::Worlds;

/// The tools' calls answered with the conversation as it stands now, and the panel told what they did. Whether any of it is
/// drawn.
pub fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if app.held::<Host>().is_none() {
        return false;
    }
    // What the run told so far is read first: a number a tool writes is proved by the results that came before it.
    let heard = super::hands::hear(app);
    if app.held::<AiState>().is_some() {
        gives(app);
        apart::hear(app);
    }
    let page = app.page();
    let did = crate::tools::hear(app);
    if app.held::<AiState>().is_some() {
        apart::tells(app);
    }
    // One asked with no conversation yet opens the panel, which makes its own, and stands in it from the next tick on.
    if app.held::<AiState>().is_some() {
        return takes(app, page != app.page()) || did || heard;
    }
    did || heard
}

/// The conversation as the tools read it.
pub(super) fn gives(app: &mut App) {
    let over = app.with(|host: &mut Host, app| {
        let Some(ai) = app.held::<AiState>() else { return false };
        let talk = &mut host.talk;
        if ai.told_at != host.seen_at {
            host.seen_at = ai.told_at;
            talk.session = ai.session().cloned();
        }
        let running = ai.running();
        // Only what the panel's own run gave is taken back with it.
        let over = std::mem::replace(&mut host.ran, running) && !running;
        if over {
            talk.run_connection = None;
            talk.own_loop = false;
            (talk.working, talk.tool) = (None, None);
        }
        if talk.todos != ai.todos {
            talk.todos.clone_from(&ai.todos);
        }
        let served = ai.served.as_ref().map(|(on, _, model)| (on.clone(), model.clone()));
        if talk.served != served {
            talk.served = served;
        }
        over && !host.is_aside()
    });
    // Nobody works in Ai World now: its "Ai is here" comes off, and what it opened is put away.
    if over && app.held::<Worlds>().is_some() {
        app.with(|worlds: &mut Worlds, _| worlds.leave());
    }
}

/// What the tools told of it. Whether a question came or went.
pub(super) fn takes(app: &mut App, turned: bool) -> bool {
    let (told, asking) = app.with(|host: &mut Host, _| {
        let talk = &mut host.talk;
        let told = (
            talk.working.clone(),
            std::mem::take(&mut talk.activity),
            talk.todos.clone(),
            talk.compact.take(),
            talk.renamed.take(),
            talk.guide_filled.take(),
        );
        (told, host.asking().map(|(id, asked)| (id, asked.clone())))
    });
    let (working, activity, todos, compact, renamed, filled) = told;
    let time = app.time;
    app.with(|ai: &mut AiState, _| {
        if turned {
            // A tool that turns to a page is not talking to somebody in the setup.
            ai.wizard_open = false;
        }
        if ai.running() {
            ai.live.working = working.or(ai.live.working.take());
            ai.live.activity.extend(activity);
        }
        ai.todos = todos;
        if let Some(focus) = compact {
            ai.compacts_after(focus);
        }
        ai.renamed = renamed.or(ai.renamed.take());
        if let Some(words) = filled {
            // Told now, and again as the lesson ends, whose conversation is then no longer on screen.
            if let Some(lesson) = &mut ai.lesson {
                (lesson.filled, lesson.unkept) = (Some(words.clone()), true);
            }
            ai.notice = Some(words);
        }
        let on = ai.asks.as_ref().filter(|ask| ask.of_tool).map(|ask| ask.id);
        match asking {
            Some((id, what)) if on != Some(id) => {
                // Answered, the one before it is gone by now: this one stood there still.
                let settles = on.map(|_| time + SETTLES);
                ai.close_question();
                ai.asks = Some(Ask {
                    id,
                    what,
                    of_tool: true,
                    picked: Vec::new(),
                    own: Field::default(),
                    settles,
                    whole: false,
                });
                true
            }
            // Nobody waits for it any more: what was typed for it goes to the box.
            None if on.is_some() => {
                ai.close_question();
                true
            }
            _ => ai.asks.as_mut().is_some_and(|ask| ask.settles.take_if(|until| *until <= time).is_some()),
        }
    })
}

/// When what is asked takes an answer, where it does not yet, or another minute of the model's silence is over.
pub(super) fn wakes(app: &App) -> Option<i64> {
    let ai = app.held::<AiState>()?;
    ai.asks.as_ref().and_then(|ask| ask.settles).into_iter().chain(ai.silent_until()).min()
}

/// The person's answer to what a tool or the run waits on.
pub(super) fn answers(app: &mut App, answer: Answer) {
    if crate::GUESTS_ALONE {
        return;
    }
    let Some(ask) = app.with(|ai: &mut AiState, _| ai.answered(&answer)) else { return };
    let said = match answer {
        Answer::Confirmed(yes) => Said::Confirmed(yes),
        Answer::Said(words) => Said::Words(words),
    };
    app.with(|host: &mut Host, app| host.say(app, ask, said));
    // The next of those waiting, if one is.
    takes(app, false);
}

/// Whether what waits is a question, which is answered in words.
pub(super) fn is_question(what: &Asked) -> bool {
    matches!(what, Asked::Question { .. })
}
