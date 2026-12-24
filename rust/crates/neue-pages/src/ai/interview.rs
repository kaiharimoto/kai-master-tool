//! Shootout's interview (`AiShootout.kt`'s `startRubricInterview`): a conversation of its own about the matchup on the page, Ai
//! asking how the person judges and writing the rubric as it goes. As with any lesson, what it wrote is put before the person
//! when it is over, to keep or to undo.

use neue_core::ai::chat::MODE_RUBRIC;

use super::review;
use super::state::AiState;
use crate::shell::App;
use crate::shootout::Shootouts;

/// The conversation on screen, when it is an interview that writes a rubric, by its id.
fn under_way(app: &App) -> Option<&str> {
    let session = app.held::<AiState>()?.session()?;
    (session.mode == MODE_RUBRIC).then_some(session.id.as_str())
}

/// The interview about the matchup on Shootout begun, by the person's press.
pub fn start(app: &mut App) {
    let on = app.with(|s: &mut Shootouts, app| {
        let on = under_way(app);
        s.rubric_target(app, on)
    });
    let Some(target) = on else {
        app.note("Choose a saved deck on Shootout first: the rubric is kept with its trials");
        return;
    };
    if app.settings().ai.connection().is_none() {
        super::setup::open(app, false);
        return;
    }
    // What a lesson still open taught is put before the person first; this one is compared from here.
    review::over(app);
    app.update_settings(|s| s.ai.panel_open = true);
    let against = target.opponent_name.as_ref();
    let against = against.map_or_else(|| "on its own".to_string(), |name| format!("against \u{201c}{name}\u{201d}"));
    let words = format!(
        "Let's write how I judge \u{201c}{}\u{201d} {against} in Shootout. Ask me one question at a time, and write the rubric \
         as we go.",
        target.deck_name
    );
    let deck = (target.deck.clone(), target.deck_name.clone());
    // Its rubric is among what the review compares before a word of it is written.
    app.with(|s: &mut Shootouts, _| s.interviewing = Some((String::new(), target)));
    review::lesson(app, |ai, app| {
        let id = ai.opens_with(app, MODE_RUBRIC, Some(deck), &words)?;
        app.with(|s: &mut Shootouts, _| {
            if let Some((of, _)) = &mut s.interviewing {
                of.clone_from(&id);
            }
        });
        Some(id)
    });
}
